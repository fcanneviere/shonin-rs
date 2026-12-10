//! Transforme une question en demande précise, sans IA. Même lecture que `comprehension.py` de la maquette.
//!
//! Règle de sûreté : chaque mot doit être compris (période, nom présent en base, ou mot du lexique).
//! Les autres mots sont rendus dans `inconnus`, et l'assistant ne donne alors aucun chiffre sans confirmation.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use chrono::{Datelike, Duration, NaiveDate};
use fancy_regex::Captures;

use crate::texte::{au_debut, cherche, entier, espaces, groupe, normaliser, ratio, remplace, remplace_compte, rx, trouve};

pub const MOIS: [&str; 12] =
    ["janvier", "fevrier", "mars", "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre", "decembre"];
pub const NOMBRES: [(&str, i64); 14] = [("un", 1), ("une", 1), ("deux", 2), ("trois", 3), ("quatre", 4), ("cinq", 5), ("six", 6),
    ("sept", 7), ("huit", 8), ("neuf", 9), ("dix", 10), ("douze", 12), ("quinze", 15), ("vingt", 20)];

static M: LazyLock<String> = LazyLock::new(|| MOIS.join("|"));
static N: LazyLock<String> = LazyLock::new(|| {
    let mut n = vec![r"\d{1,3}"];
    n.extend(NOMBRES.iter().map(|(m, _)| *m));
    n.join("|")
});

fn jours_unite(unite: &str) -> i64 {
    match unite {
        "jour" => 1,
        "semaine" => 7,
        "mois" => 30,
        _ => 365, // an, annee
    }
}

// --- Lexique ---------------------------------------------------------------

pub const SUJETS: [(&str, &str); 6] = [
    ("famille", r"familles?|gammes?|categories?|rayons?"),
    ("ville", r"villes?|secteurs?|zones?|regions?|geographiques?"),
    ("client", r"clients?|clientes?|clientele|acheteurs?|comptes?"),
    ("produit", r"produits?|articles?|references?"),
    ("groupement", r"groupements?|centrales?|cooperatives?"),
    ("commercial", r"commercia(?:l|ux)|commerciales?|vendeurs?|vendeuses?|representants?"),
];

pub const ACTIONS: &[(&str, &str)] = &[
    ("baisse", r"baiss\w*|recul\w*|diminu\w*|perte|perdre|perds|decroch\w*|chut\w*|regress\w*|reduit|reduisent|ralenti\w*"),
    ("hausse", r"hauss\w*|progress\w*|croissance|augment\w*|developpent"),
    ("inactif", r"inacti\w*|dormants?|dorment|disparue?s?|perdue?s?|relanc\w*|r?appeler|recontacter"),
    ("proposer", r"propos\w*|sugger\w*|suggestions?|opportunites?|idees?|recommand\w*|vendre|manqu\w*"),
    ("evolution", r"courbes?|tendances?|mensuel\w*|saison\w*|evolu\w*|historique"),
    ("classement", r"top|meilleure?s?|gros|grosses?|classements?|classer?|importante?s?|principa\w*|palmares|phares?"),
    ("quantite", r"quantites?|unites?|volumes?|pieces?"),
    ("commandes", r"paniers?"),
    ("portefeuille", r"portefeuilles?|carnets?"),
    ("a_livrer", r"alivrer"),
    ("livraison", r"livr(?:er?|ee?s?|es|aisons?)"),
    ("suivi", r"suivis?"),
    ("remise", r"remises?|rabais"),
    ("remise_forte", r"remiseforte"),
    ("marge", r"marges?|rentab\w*"),
    ("plancher", r"plancher"),
    ("impaye", r"impaye\w*|encours|creances?"),
    ("bilan_operation", r"bilanoperation"),
    ("fiche", r"fiches?|adresses?|telephones?|mails?|emails?|contacts?|coordonnees"),
    ("potentiel", r"potentiels?"),
    ("catalogue", r"catalogues?|argument\w*|caracteristiques?|allergenes?|conditionnements?|compositions?|ingredients?|labels?|descriptifs?|atouts?"),
    ("presenter", r"presenteproduit"),
    ("prospect", r"prospects?|pipeline"),
    ("segment", r"segment(?:e|er|ez|ation)s?|rfm"),
    ("retention", r"retention|cohortes?|attrition|churn"),
    ("couverture", r"couverture"),
    ("visite", r"visites?|visiter|rdv"),
    ("histo_visite", r"histovisite"),
    ("non_visite", r"nonvisite"),
    ("objectif", r"objectifs?|quotas?"),
    ("ciblage", r"ciblage"),
    ("global", r"globa\w*|globaux"),
    ("risque", r"risqu\w*|inquiet\w*|surveiller|alertes?|fragiles?|menaces?"),
    ("analyse", r"analys\w*|analis\w*|bilans?|syntheses?|resumer?|diagnosti\w*"),
    ("expliquer", r"expli\w*|pourquoi|raisons?|causes?|origines?|comprendre"),
    ("comparer", r"compar\w*|ecarts?|differences?|versus|vs|contre"),
    ("total", r"ca|chiffres?|affaires?|montants?|total|totaux|combien|resultats?|factur\w*|depens\w*|avance|retard|mieux|ventes?|vendus?|vendues?|achats?|activite"),
];

/// Motif d'une action du lexique.
pub fn action(nom: &str) -> &'static str {
    ACTIONS.iter().find(|(n, _)| *n == nom).map(|(_, m)| *m).unwrap_or_default()
}

fn lexique() -> impl Iterator<Item = &'static str> {
    SUJETS.iter().map(|(_, m)| *m).chain(ACTIONS.iter().map(|(_, m)| *m))
}

static SUJET: LazyLock<String> = LazyLock::new(|| SUJETS.iter().map(|(_, m)| *m).collect::<Vec<_>>().join("|"));

/// Mots sans effet sur le calcul. Ne jamais y mettre un mot qui change le sens (« sauf », « hors », « pourquoi »).
pub static NEUTRES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "a ai ait au aux avec avez avons c ce ces cet cette chaque chez d dans de des dois doit donc du elle elles en
entre est et ete etre eu fait fais faire faites faut il ils j je l la le les leur leurs lui m ma me mes moi mon nos notre
nous on ont ou par parmi part parts peux peut plait poids pour pourrais qu quand que quel quelle quelles quels qui quoi s sa
se ses si son sont stp svp sur t ta te tes ton tu un une va vais vont vos votre vous y ht euro euros achete achetent achetes
acheter commande commandent commandes commander commandee prend prennent vend vendent vends voir montre montrer donne donner
affiche afficher liste lister dis dire sais savoir rapporte rapportent pese pesent marche marchent tourne tournent bien
repartition repartir plus moins ne n pas rien jamais encore petit petits petite petites pire pires faible faibles mauvais
premier premiers premiere premieres bon bons bonne nombre moyen moyenne detail suis habitude alors aussi deja
actuellement maintenant selon comment lourd pris vu train vitesse realise realiser base donnees
pouvez pourriez pourrait aide aider aidez regarde regarder indique indiquer cherche chercher trouve trouver connaitre
calcule calculer donnez montrez dites rapidement vite exactement precisement simplement vraiment ok oui ensuite puis
priorite prioritaire prioritaires concernant signaux different differents differente differentes distinct distincts placer
identifie identifier identifiez selectionne selectionner sors sortir extrais extraire fournis serait seraient pourraient faudrait devrait devrais
veux voudrais aimerais souhaite besoin detaille detailler presente presenter
bonjour bonsoir salut merci beaucoup"
        .split_whitespace()
        .collect()
});
pub const POLITESSE: [&str; 9] = ["bonjour", "bonsoir", "salut", "merci", "beaucoup", "a", "vous", "bien", "et"];

static CONNU: LazyLock<String> = LazyLock::new(|| lexique().collect::<Vec<_>>().join("|"));

/// Formes du lexique, pour corriger une faute de frappe : chaque mot d'un motif, sans « \w* » ni « ? », et sans « s » final.
static LEXIQUE: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut formes = BTreeSet::new();
    for motif in lexique() {
        let propre = motif.replace(r"\w*", "").replace('?', "");
        for m in propre.split('|') {
            formes.insert(m.to_string());
            formes.insert(m.strip_suffix('s').unwrap_or(m).to_string());
        }
    }
    formes.remove("");
    formes.into_iter().collect()
});

/// Informations absentes de la base, ou calculs que l'application ne fait pas.
const IMPOSSIBLE: &str = r"\b(benefices?|profits?|previsions?|prevoir|prevois|prochaine?s?|futur\w*|prix|paiements?|paie(?:nt)?|paye(?:nt|r)?|commissions?|concurren\w*|par (?:jour|semaine|heure)s?|week ends?|(?:du|les|chaque) (?:lundi|mardi|mercredi|jeudi|vendredi|samedi|dimanche)s?|hors|sauf|excepte|excluant|exclure|a part (?:les?|la|l|des|mes|ceux|celles)|mis a part|en dehors d(?:es?|u)?|a l (?:exception|exclusion))\b";

/// « … que l'an dernier » : demande une comparaison sur un an, pas une période.
const SUR_UN_AN: &str = r"\b(?:(?:par rapport|comparee?s?) a|que|qu|a|vs|contre|sur) (?:l )?(?:an|annee) (?:derniere?|passee?|precedente?)\b|\bqu avant\b|\bsur un an\b";

/// Un choix proposé quand un mot est ambigu : libellé, puis l'axe et les noms qu'il désigne.
pub type Possible = (String, (String, Vec<String>));

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Demande {
    pub periodes: Vec<(NaiveDate, NaiveDate)>,
    pub client: Vec<String>,
    pub ville: Vec<String>,
    pub famille: Vec<String>,
    pub produit: Vec<String>,
    pub groupement: Vec<String>,
    pub commercial: Vec<String>,
    /// Nom d'une opération commerciale enregistrée.
    pub operation: Vec<String>,
    pub ambigu: Option<(String, Vec<Possible>)>,
    pub limite: Option<i64>,
    pub jours: Option<i64>,
    pub sur_un_an: bool,
    /// Question sans la période ni les noms reconnus.
    pub reste: String,
    pub inconnus: Vec<String>,
    pub impossible: Option<String>,
    /// « ses remises », « il baisse » : « sûr » si le mot désigne un client déjà cité, « doute » s'il peut viser autre chose.
    pub renvoi: String,
    /// Le renvoi est « leurs », « ils »…
    pub pluriel: bool,
}

pub const AXES: [&str; 6] = ["client", "ville", "famille", "produit", "groupement", "commercial"];

impl Demande {
    pub fn cible(&self) -> bool {
        !self.periodes.is_empty() || AXES.iter().any(|a| !self.axe(a).is_empty())
    }

    pub fn axe(&self, nom: &str) -> &Vec<String> {
        match nom {
            "client" => &self.client,
            "ville" => &self.ville,
            "famille" => &self.famille,
            "produit" => &self.produit,
            "groupement" => &self.groupement,
            "commercial" => &self.commercial,
            _ => &self.operation,
        }
    }

    pub fn axe_mut(&mut self, nom: &str) -> &mut Vec<String> {
        match nom {
            "client" => &mut self.client,
            "ville" => &mut self.ville,
            "famille" => &mut self.famille,
            "produit" => &mut self.produit,
            "groupement" => &mut self.groupement,
            "commercial" => &mut self.commercial,
            _ => &mut self.operation,
        }
    }
}

/// Valeurs présentes en base, par axe (« client », « produit »… et « operation »).
pub type Noms = HashMap<String, Vec<String>>;
/// Choix de l'utilisateur quand un mot était ambigu : mot → (axe, noms choisis). Dans l'ordre des choix.
pub type Precisions = Vec<(String, (String, Vec<String>))>;

pub fn connu(mot: &str) -> bool {
    NEUTRES.contains(mot) || entier(&CONNU, mot)
}

// --- Périodes --------------------------------------------------------------

fn nombre(texte: &str) -> i64 {
    texte.parse().unwrap_or_else(|_| NOMBRES.iter().find(|(m, _)| *m == texte).map(|(_, n)| *n).unwrap_or(0))
}

fn date(annee: i64, mois: i64, jour: i64) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(i32::try_from(annee).ok()?, u32::try_from(mois).ok()?, u32::try_from(jour).ok()?)
}

/// Du premier jour du mois à la fin du n-ième mois (mois peut sortir de 1..12).
pub fn mois_de(annee: i64, mois: i64, nombre: i64) -> (NaiveDate, NaiveDate) {
    let premier = |index: i64| date(index.div_euclid(12), index.rem_euclid(12) + 1, 1).unwrap();
    let index = annee * 12 + mois - 1;
    (premier(index), premier(index + nombre) - Duration::days(1))
}

fn rang_mois(texte: &str) -> i64 {
    MOIS.iter().position(|m| *m == texte).map_or_else(|| texte.parse().unwrap_or(0), |i| i as i64 + 1)
}

/// Remplace l'année d'une date ; `None` pour un 29 février sans équivalent.
fn avec_annee(d: NaiveDate, annee: i64) -> Option<NaiveDate> {
    d.with_year(i32::try_from(annee).ok()?)
}

/// `q` est normalisée. Renvoie la première période reconnue et la question sans les mots utilisés.
/// `ref_` : la dernière date de la base. `aujourdhui` : le jour du calendrier, pour « hier ».
pub fn trouver_periode(q: &str, ref_: NaiveDate, aujourdhui: NaiveDate) -> (Option<(NaiveDate, NaiveDate)>, String) {
    let (ra, rm, rj) = (ref_.year() as i64, ref_.month() as i64, ref_.day() as i64);
    let trimestre = (rm - 1) / 3;
    let lundi = ref_ - Duration::days(ref_.weekday().num_days_from_monday() as i64);
    let annee_de = |texte: Option<&str>, mois: i64| texte.map_or(ra - (mois > rm) as i64, |t| t.parse().unwrap_or(0));
    let jour_de = |j: &str, mois: &str, annee: Option<&str>| -> Option<NaiveDate> {
        let n = rang_mois(mois);
        let j: i64 = j.parse().ok()?;
        if let Some(a) = annee {
            return date(a.parse().ok()?, n, j);
        }
        let d = date(ra, n, j)?;
        if d <= ref_ { Some(d) } else { avec_annee(d, ra - 1) }
    };
    type Regle<'a> = (String, Box<dyn Fn(&Captures) -> Option<(NaiveDate, NaiveDate)> + 'a>);
    let g = |c: &Captures, i: usize| groupe(c, i).map(str::to_string);
    let annee = r"(?: (20\d\d))?";
    let m = M.as_str();
    let n = N.as_str();
    let jour = format!(r"(\d{{1,2}})(?:er)? ({m}|\d{{1,2}}){annee}");
    let vrai_jour = move |recul: i64| {
        let d = aujourdhui - Duration::days(recul);
        Some((d, d))
    };
    let regles: Vec<Regle> = vec![
        (format!(r"\b(?:du |entre le |le )?(\d{{1,2}})(?:er)?(?: ({m}|\d{{1,2}}){annee})? (?:au|et le) {jour}\b"), Box::new(|c| {
            let fin = jour_de(&g(c, 4)?, &g(c, 5)?, groupe(c, 6))?;
            let mois = g(c, 2).or(g(c, 5))?;
            let an = g(c, 3).unwrap_or_else(|| fin.year().to_string());
            let debut = jour_de(&g(c, 1)?, &mois, Some(&an))?;
            Some((if debut <= fin { debut } else { avec_annee(debut, debut.year() as i64 - 1)? }, fin))
        })),
        (format!(r"\b(?:la )?semaine du {jour}\b"), Box::new(|c| {
            let d = jour_de(&g(c, 1)?, &g(c, 2)?, groupe(c, 3))?;
            let d = d - Duration::days(d.weekday().num_days_from_monday() as i64);
            Some((d, d + Duration::days(6)))
        })),
        (format!(r"\b(?:le |du )?(\d{{1,2}})(?:er)? ({m}){annee}\b"), Box::new(|c| {
            let d = jour_de(&g(c, 1)?, &g(c, 2)?, groupe(c, 3))?;
            Some((d, d))
        })),
        (r"\b(?:le |du )?(\d{1,2}) (\d{1,2}) (20\d\d)\b".into(), Box::new(|c| {
            let d = jour_de(&g(c, 1)?, &g(c, 2)?, groupe(c, 3))?;
            Some((d, d))
        })),
        (r"\bavant hier\b".into(), Box::new(move |_| vrai_jour(2))),
        (r"\bhier\b".into(), Box::new(move |_| vrai_jour(1))),
        (r"\baujourd hui\b".into(), Box::new(move |_| vrai_jour(0))),
        (format!(r"\b(?:de |d |du )?({m}){annee} (?:a|au|jusqu a|jusqu en|jusqu au) ({m}){annee}\b"), Box::new(|c| intervalle(c, &annee_de))),
        (format!(r"\bentre ({m}){annee} et ({m}){annee}\b"), Box::new(|c| intervalle(c, &annee_de))),
        (format!(r"\bdepuis (?:le mois de |le debut de )?({m}){annee}\b"), Box::new(|c| {
            let n = rang_mois(&g(c, 1)?);
            Some((mois_de(annee_de(groupe(c, 2), n), n, 1).0, ref_))
        })),
        (format!(r"\b(?:en |de |d |du mois de |au mois de )?({m}){annee}\b"), Box::new(|c| {
            let n = rang_mois(&g(c, 1)?);
            Some(mois_de(annee_de(groupe(c, 2), n), n, 1))
        })),
        (r"\b(?:t|trimestre )([1-4])(?: (?:de )?(20\d\d))?\b".into(), Box::new(|c| trimestre_nomme(c, ra, trimestre))),
        (r"\b([1-4])(?:er|e|eme|nd)? trimestre(?: (?:de )?(20\d\d))?\b".into(), Box::new(|c| trimestre_nomme(c, ra, trimestre))),
        (r"\b(?:s|semestre )([12])(?: (?:de )?(20\d\d))?\b".into(), Box::new(|c| semestre_nomme(c, ra, rm))),
        (r"\b([12])(?:er|e|eme|nd)? semestre(?: (?:de )?(20\d\d))?\b".into(), Box::new(|c| semestre_nomme(c, ra, rm))),
        (format!(r"\b(?:sur |dans |pendant )?(?:les |ces )?({n}) derniere?s? (mois|jours|semaines|ans|annees)\b"),
         Box::new(|c| derniers(c, ref_))),
        (format!(r"\b(?:depuis|sur) ({n}) (mois|jours?|semaines?|ans?)\b"), Box::new(|c| derniers(c, ref_))),
        (r"\b(?:le )?mois (?:dernier|passe|precedent)\b".into(), Box::new(|_| Some(mois_de(ra, rm - 1, 1)))),
        (r"\b(?:le )?trimestre (?:dernier|passe|precedent)\b".into(), Box::new(|_| Some(mois_de(ra, trimestre * 3 - 2, 3)))),
        (r"\b(?:la )?semaine (?:derniere|passee|precedente)\b".into(),
         Box::new(|_| Some((lundi - Duration::days(7), lundi - Duration::days(1))))),
        (r"\b(?:ce|du|le) mois(?: ci| en cours)?\b(?! par)".into(), Box::new(|_| Some((date(ra, rm, 1)?, ref_)))),
        (r"\b(?:ce|du|le) trimestre(?: ci| en cours)?\b".into(), Box::new(|_| Some((mois_de(ra, trimestre * 3 + 1, 1).0, ref_)))),
        (r"\bcette semaine\b".into(), Box::new(|_| Some((lundi, ref_)))),
        (r"\b(?:cette annee|(?:de )?l annee(?: en cours)?(?! \w*(?:dern|pass|prec))|annee en cours|depuis le debut de l annee|depuis le 1er janvier)\b".into(),
         Box::new(|_| Some((date(ra, 1, 1)?, ref_)))),
        (r"\b(?:de |en |sur )?(?:l )?(?:an|annee) (?:derniere?|passee?|precedente?)\b".into(),
         Box::new(|_| Some((date(ra - 1, 1, 1)?, date(ra - 1, 12, 31)?)))),
        (r"\b(?:en |de |sur |depuis )?(20\d\d)\b".into(), Box::new(|c| {
            let a: i64 = g(c, 1)?.parse().ok()?;
            let fin = if g(c, 0)?.starts_with("depuis") { ref_ } else { date(a, 12, 31)? };
            Some((date(a, 1, 1)?, fin))
        })),
    ];
    let _ = rj;
    for (motif, calcul) in &regles {
        if let Some(c) = cherche(motif, q) {
            // 31 février : les mots restent dans la question, donc incompris.
            let Some((debut, mut fin)) = calcul(&c) else { return (None, q.to_string()) };
            if debut <= ref_ {
                fin = fin.min(ref_);
            }
            let tout = c.get(0).unwrap();
            return (Some((debut, fin)), format!("{} {}", &q[..tout.start()], &q[tout.end()..]));
        }
    }
    (None, q.to_string())
}

fn intervalle(c: &Captures, annee_de: &dyn Fn(Option<&str>, i64) -> i64) -> Option<(NaiveDate, NaiveDate)> {
    let (m1, m2) = (rang_mois(groupe(c, 1)?), rang_mois(groupe(c, 3)?));
    let a2 = annee_de(groupe(c, 4), m2);
    let a1 = groupe(c, 2).map_or(a2 - (m1 > m2) as i64, |a| a.parse().unwrap_or(0));
    Some((mois_de(a1, m1, 1).0, mois_de(a2, m2, 1).1))
}

fn trimestre_nomme(c: &Captures, ra: i64, trimestre: i64) -> Option<(NaiveDate, NaiveDate)> {
    let n: i64 = groupe(c, 1)?.parse().ok()?;
    let a = groupe(c, 2).map_or(ra - (n - 1 > trimestre) as i64, |a| a.parse().unwrap_or(0));
    Some(mois_de(a, n * 3 - 2, 3))
}

fn semestre_nomme(c: &Captures, ra: i64, rm: i64) -> Option<(NaiveDate, NaiveDate)> {
    let n: i64 = groupe(c, 1)?.parse().ok()?;
    let a = groupe(c, 2).map_or(ra - (n == 2 && rm < 7) as i64, |a| a.parse().unwrap_or(0));
    Some(mois_de(a, n * 6 - 5, 6))
}

fn derniers(c: &Captures, ref_: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let (n, unite) = (nombre(groupe(c, 1)?), groupe(c, 2)?);
    if unite.starts_with("mois") || unite.starts_with("an") {
        let (premier, dernier) = mois_de(ref_.year() as i64, ref_.month() as i64 - n * if unite == "mois" { 1 } else { 12 }, 1);
        let jour = premier.with_day(ref_.day().min(dernier.day()))?;
        return Some((jour + Duration::days(1), ref_));
    }
    Some((ref_ - Duration::days(n * if unite.starts_with("semaine") { 7 } else { 1 } - 1), ref_))
}

// --- Noms présents en base -------------------------------------------------

pub fn singulier(texte: &str) -> String {
    texte
        .split_whitespace()
        .map(|m| if m.chars().count() > 3 && (m.ends_with('s') || m.ends_with('x')) { &m[..m.len() - 1] } else { m })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn mots(nom: &str) -> Vec<String> {
    singulier(&normaliser(nom)).split_whitespace().map(String::from).collect()
}

/// Cherche les noms complets dans la question, sans tenir compte des accents ni du pluriel.
pub fn trouver_exacts(q: &str, noms: &[String]) -> (Vec<String>, String) {
    let mut trouves: Vec<(usize, String)> = vec![];
    let mut mots_q: Vec<String> = q.split_whitespace().map(String::from).collect();
    let mut tries: Vec<&String> = noms.iter().collect();
    tries.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
    for nom in tries {
        let cle = mots(nom);
        if cle.concat().chars().count() < 3 || cle.len() > mots_q.len() {
            continue;
        }
        for i in 0..=(mots_q.len() - cle.len()) {
            if mots_q[i..i + cle.len()].iter().map(|m| singulier(m)).eq(cle.iter().cloned()) {
                trouves.push((i, nom.clone()));
                for m in &mut mots_q[i..i + cle.len()] {
                    *m = "|".into(); // garde les positions
                }
                break;
            }
        }
    }
    trouves.sort_by_key(|(i, _)| *i);
    (trouves.into_iter().map(|(_, n)| n).collect(), mots_q.join(" "))
}

pub fn ressemble(a: &str, b: &str) -> bool {
    let (la, lb) = (a.chars().count(), b.chars().count());
    a == b || (la.min(lb) >= 5 && la.abs_diff(lb) <= 1 && ratio(a, b) >= 0.85)
}

/// Clients cités en partie ou avec une faute : [(mots de la question utilisés, clients possibles), …].
pub fn trouver_clients(inconnus: &[String], clients: &[String]) -> Vec<(BTreeSet<String>, Vec<String>)> {
    let mots_clients: Vec<(&String, BTreeSet<String>)> = clients
        .iter()
        .map(|c| (c, normaliser(c).split_whitespace().filter(|m| m.chars().count() > 2 && !NEUTRES.contains(m)).map(String::from).collect()))
        .collect();
    let mut frequence: HashMap<&str, usize> = HashMap::new();
    for (_, mots) in &mots_clients {
        for m in mots {
            *frequence.entry(m.as_str()).or_default() += 1;
        }
    }
    // Un mot porté par beaucoup de clients (« restaurant ») identifie mal.
    let poids = |mot: &str| (1.0 + clients.len() as f64 / frequence[mot] as f64).ln();
    // Groupes, dans l'ordre où ils apparaissent : mots rares utilisés → client → (note, mots de la question).
    let mut groupes: Vec<(BTreeSet<String>, Vec<(String, f64, BTreeSet<String>)>)> = vec![];
    for (client, mots) in &mots_clients {
        let paires: Vec<(&String, &String)> =
            inconnus.iter().flat_map(|x| mots.iter().filter(|m| ressemble(x, m)).map(move |m| (x, m))).collect();
        let rares: BTreeSet<String> = paires.iter().filter(|(_, m)| frequence[m.as_str()] <= 3).map(|(x, _)| (*x).clone()).collect();
        if rares.is_empty() {
            continue;
        }
        let vus: BTreeSet<&str> = paires.iter().map(|(_, m)| m.as_str()).collect();
        let note = vus.iter().map(|m| poids(m)).sum::<f64>() / mots.iter().map(|m| poids(m)).sum::<f64>();
        if note >= 0.35 {
            let utilises = paires.iter().map(|(x, _)| (*x).clone()).collect();
            match groupes.iter_mut().find(|(r, _)| *r == rares) {
                Some((_, l)) => {
                    if let Some(e) = l.iter_mut().find(|(c, _, _)| c == *client) {
                        *e = ((*client).clone(), note, utilises);
                    } else {
                        l.push(((*client).clone(), note, utilises));
                    }
                }
                None => groupes.push((rares, vec![((*client).clone(), note, utilises)])),
            }
        }
    }
    let meilleure = |l: &[(String, f64, BTreeSet<String>)]| l.iter().map(|(_, n, _)| *n).fold(f64::NEG_INFINITY, f64::max);
    groupes.sort_by(|a, b| meilleure(&b.1).partial_cmp(&meilleure(&a.1)).unwrap_or(std::cmp::Ordering::Equal));
    let mut resultat = vec![];
    let mut pris: BTreeSet<String> = BTreeSet::new();
    for (rares, notes) in groupes {
        if !rares.is_disjoint(&pris) {
            continue;
        }
        let haut = meilleure(&notes);
        let retenus: Vec<&(String, f64, BTreeSet<String>)> = notes.iter().filter(|(_, n, _)| *n >= haut - 0.1).collect();
        let utilises: BTreeSet<String> = retenus.iter().flat_map(|(_, _, x)| x.iter().cloned()).collect();
        pris.extend(utilises.iter().cloned());
        let mut noms: Vec<String> = retenus.iter().map(|(c, _, _)| c.clone()).collect();
        noms.sort();
        resultat.push((utilises, noms));
    }
    resultat
}

fn ajouter(liste: &mut Vec<String>, noms: impl IntoIterator<Item = String>) {
    liste.extend(noms);
}

/// Noms incomplets : « Martin », « les boulangeries », « la farine ». Renvoie les mots toujours incompris.
fn reconnaitre_partiels(d: &mut Demande, mut inconnus: Vec<String>, noms: &Noms, precisions: &Precisions) -> Vec<String> {
    let vide = vec![];
    let liste = |axe: &str| noms.get(axe).unwrap_or(&vide);
    for (mot, (dimension, choisis)) in precisions {
        if mot.split_whitespace().all(|m| inconnus.iter().any(|x| x == m)) {
            ajouter(d.axe_mut(dimension), choisis.iter().cloned());
            let parts: Vec<&str> = mot.split_whitespace().collect();
            inconnus.retain(|x| !parts.contains(&x.as_str()));
        }
    }
    // « Les clients de Claire » : prénom ou nom d'un seul commercial, porté par aucun client.
    let mots_clients: HashSet<String> = liste("client").iter().flat_map(|c| mots(c)).collect();
    for mot in inconnus.clone() {
        let s = singulier(&mot);
        let vises: Vec<&String> = liste("commercial").iter().filter(|c| mots(c).contains(&s)).collect();
        if mot.chars().count() > 2 && vises.len() == 1 && !mots_clients.contains(&s) && !d.commercial.contains(vises[0]) {
            d.commercial.push(vises[0].clone());
            if let Some(i) = inconnus.iter().position(|x| *x == mot) {
                inconnus.remove(i);
            }
        }
    }
    for (utilises, possibles) in trouver_clients(&inconnus, liste("client")) {
        if possibles.len() == 1 {
            d.client.push(possibles[0].clone());
        } else if d.ambigu.is_none() {
            let mot = utilises.iter().cloned().collect::<Vec<_>>().join(" ");
            d.ambigu = Some((mot, possibles.iter().take(6).map(|c| (c.clone(), ("client".to_string(), vec![c.clone()]))).collect()));
        }
        inconnus.retain(|x| !utilises.contains(x));
    }

    // Un mot commun à des produits, ou à plusieurs clients, désigne tout le groupe.
    // « café en grains » : « grains » ne désigne qu'un produit, donc « café » aussi, pas les cafés clients.
    let sens = |mot: &str| -> (BTreeSet<String>, Vec<String>) {
        let s = singulier(mot);
        let par_client: Vec<String> = liste("client").iter().filter(|n| mots(n).contains(&s)).cloned().collect();
        let par_produit = liste("produit").iter().filter(|n| mots(n).contains(&s)).cloned().collect();
        (par_produit, if par_client.len() >= 2 { par_client } else { vec![] })
    };
    let mut seuls_produits: BTreeSet<String> = BTreeSet::new();
    for m in &inconnus {
        let (p, c) = sens(m);
        if !p.is_empty() && c.is_empty() {
            seuls_produits.extend(p);
        }
    }
    let mut utilises: Vec<String> = vec![];
    let mut produits: Option<BTreeSet<String>> = None;
    for mot in &inconnus {
        if mot.chars().count() < 3 || mot.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let (par_produit, mut par_client) = sens(mot);
        if !par_produit.is_disjoint(&seuls_produits) {
            par_client = vec![];
        }
        if !par_produit.is_empty() && !par_client.is_empty() {
            if d.ambigu.is_none() {
                d.ambigu = Some((mot.clone(), vec![
                    (format!("Les produits « {mot} »"), ("produit".into(), par_produit.iter().cloned().collect())),
                    (format!("Les clients « {mot} »"), ("client".into(), par_client)),
                ]));
            }
        } else if !par_client.is_empty() {
            d.client.extend(par_client);
        } else if !par_produit.is_empty() && produits.as_ref().is_none_or(|p| !p.is_disjoint(&par_produit)) {
            produits = Some(match produits {
                None => par_produit,
                Some(p) => p.intersection(&par_produit).cloned().collect(),
            });
        } else {
            continue;
        }
        utilises.push(mot.clone());
    }
    if let Some(p) = produits.filter(|p| !p.is_empty()) {
        d.produit.extend(p);
    }
    inconnus.into_iter().filter(|x| !utilises.contains(x)).collect()
}

// --- Renvoi à un client déjà cité ------------------------------------------

const RENVOI: &str = r"\b(?:son|sa|ses|lui|leurs?|ils?|elles?)\b";
const ACHETER: &str = r"(?:achet\w*|prend|prennent|pris|command\w*|depens\w*)";
const ACHETE_T_IL: &str = r"\b(?:achete|achetent|prend|prennent|(?<!ma )(?<!la )commande|commandent|depense|depensent)(?: t)?$";
// « Il me reste », « y a-t-il », « s'il te plaît », « comment se fait-il » : « il » ne désigne personne.
const IMPERSONNEL_APRES: &str = r"(?:n )?(?:y a\b|faut|faudra|fallait|serait\b|s agit|pleut|(?:me |m |nous )?(?:reste|manque)|(?:te|vous) plait|(?:est )?(?:possible|temps|interessant|utile|preferable|judicieux)\b)";
const IMPERSONNEL_AVANT: &str = r"\b(?:y a t|faut|faudrait|faudra t|(?:reste|manque)(?: t)?|(?:temps|se) fait|pleut)$";

/// `q` : question normalisée, où les noms complets sont remplacés par « | ».
fn trouver_renvoi(q: &str, d: &mut Demande, ref_: NaiveDate, aujourdhui: NaiveDate) {
    if !d.client.is_empty() || d.ambigu.as_ref().is_some_and(|(_, l)| l.iter().all(|x| x.1.0 == "client")) {
        return; // le client est dans la question
    }
    let cites: HashSet<String> = d
        .ville
        .iter()
        .chain(&d.famille)
        .chain(&d.produit)
        .chain(&d.commercial)
        .flat_map(|n| mots(n))
        .filter(|m| m.chars().count() > 2)
        .collect();
    let il_achete = format!(r"(?:(?:ne|n|en|y|m|me|nous|a|ont) )*{ACHETER}\b");
    for m in rx(RENVOI).find_iter(q).filter_map(Result::ok) {
        let (avant, apres) = (q[..m.start()].trim(), q[m.end()..].trim());
        let mot = m.as_str();
        let qui = au_debut(r"(?:et )?(?:a |de |avec |chez )?qui\b", avant) && !entier(r"(?:et )?qui (?:est|sont)", avant);
        if qui || trouve(r"\b(?:clients?|clientes?|clientele|acheteurs?|comptes?(?! rendu))\b", avant) {
            continue; // « quels clients ont réduit leurs achats »
        }
        let nom_avant = avant.contains('|') || singulier(avant).split_whitespace().any(|x| cites.contains(x));
        let mut sur = !nom_avant;
        if matches!(mot, "il" | "ils" | "elle" | "elles") {
            if au_debut(IMPERSONNEL_APRES, apres) || trouve(IMPERSONNEL_AVANT, avant) {
                continue;
            }
            let achete = au_debut(&il_achete, apres) || trouve(ACHETE_T_IL, avant);
            if achete || trouve(r"(?<!\bce )\bqu$|\b(?:chez|pour|avec)$", avant) {
                sur = true;
            } else if !nom_avant {
                let sans_periode = trouver_periode(&remplace(r"\best ce\b", " ", avant), ref_, aujourdhui).1;
                if trouve(r"\b(?:mon|ma|mes|notre|nos|le|la|les|l|ce|cet|cette|ces)\b", &sans_periode) {
                    continue; // « mon CA progresse-t-il ? »
                }
            }
        } else if mot == "lui" {
            sur = true;
        }
        if sur || d.renvoi.is_empty() {
            d.renvoi = if sur { "sûr" } else { "doute" }.into();
            d.pluriel = matches!(mot, "leur" | "leurs" | "ils" | "elles");
        }
        if sur {
            return;
        }
    }
}

// --- Question entière ------------------------------------------------------

const PAS: &str = r"(?:non|(?:pas|jamais)(?: encore)?(?: ete)?)";
const RESTE: &str = r"(?:(?:reste|restent)(?: t il)? )?(?:a|en attente de)";
const TROP_FORTE: &str = r"trop (?:fortes?|elevees?|importantes?|grosses?|genereuses?|hautes?|larges?)|excessi\w*|anorma\w*|injustifi\w*|hors norme|a revoir|au dessus (?:de la (?:norme|moyenne|normale)|des autres)";

const A_VENIR: &str = r"\b(?:(?:apres )?demain(?: matin| midi| soir| apres midi)?|aujourd hui|tout a l heure|bientot|cet apres midi|ce (?:matin|soir|midi)|(?:la |cette )?semaine(?: prochaine| qui vient)|cette semaine|(?:ce |le )?(?:lundi|mardi|mercredi|jeudi|vendredi|samedi)(?: prochain)?(?: matin| apres midi)?|prochaine?s?)\b|\ba \d{1,2} ?h(?:eures?)?(?: ?\d\d)?\b";

/// « Je vois Moreau demain », « prépare mon rendez-vous chez Moreau » : le moment de la visite ne change pas le calcul.
fn visite(q: &str) -> String {
    let mut q = remplace(r"\brendez vous\b", "rdv", q);
    q = remplace(r"\b(?:pas|jamais)(?: encore)?(?: ete)? (?:vue?s?(?! command)|visitee?s?|visites?|rencontree?s?)\b|\bsans (?:visites?|rdv)\b", " nonvisite ", &q);
    if !q.contains("objectif") {
        q = remplace(r"\bcomptes? rendus?(?: (?:de|des|du|d))?(?: (?:la|ma|mes|sa|ses|les))?(?: dernieres?)?(?: (?:visites?|rdv))?\b", " histovisite ", &q);
        q = remplace(r"\b(?:historiques? (?:de |des )?(?:mes |ses |les )?|combien de |nombre de |dernieres? |derniers? )(?:visites?|rdv)\b", " histovisite ", &q);
        q = remplace(r"\b(?:quand|derniere fois|qui)(?: est ce)?(?: que| qu)? (?:ai je|j ai|avons nous|on a) (?:vue?s?|visitee?s?|visites?|rencontree?s?)\b",
                     " histovisite ", &q);
        if !trouve(A_VENIR, &q) && !trouve(r"\bprepar", &q) {
            q = remplace(r"\b(?:mes|les) (?:visites|rdv)\b", " histovisite ", &q);
        }
    }
    q = remplace(r"\b(?:je|j) (?:vais (?:voir|chez|visiter)|passe (?:voir|chez)|dois (?:voir|aller voir|aller chez|passer voir|passer chez)|ai rdv|rencontre)\b",
                 " visite ", &q);
    if trouve(A_VENIR, &q) {
        q = remplace(r"\bje (?:vois|visite|suis chez)\b", " visite ", &q);
    }
    if trouve(r"\b(?:visites?|visiter|rdv)\b", &q) {
        q = remplace(r"\bprepar\w*\b", " ", &remplace(A_VENIR, " ", &q));
    }
    espaces(&q)
}

const OPERATION: &str = r"\b(?:promos?|promotions?|operations?(?: commerciales?| speciales?)?|offres?(?: speciales?)?|campagnes?|destockages?)\b";
const OFFRIR: &str = r"\b(?:propos\w*|vendre|cibl\w*|interess\w*|contacter|appeler|demarcher|prospecter|placer|offrir|presenter)\b";
const A_QUI: &str = r"\b(?:qui|clients?|clientele)\b";

/// « On fait une promotion sur l'huile d'olive, à qui la proposer ? » : chercher des clients pour un article.
/// « Promotion » seule reste hors de portée : la base ne dit pas quelles ventes ont été faites en promotion.
fn ciblage(q: &str) -> String {
    let operation = trouve(OPERATION, q) && trouve(OFFRIR, q) && trouve(A_QUI, q);
    let cible = trouve(r"\bcibler\b|\binteresse[es]*\b par\b|\binteresser\b", q) && trouve(A_QUI, q);
    if !(operation || cible) || trouve(r"\bachete[es]* en promo", q) {
        return q.to_string();
    }
    let mut q = if operation { remplace(OPERATION, " ciblage ", q) } else { remplace(r"\bcibler\b|\binteresse[es]*\b|\binteresser\b", " ciblage ", q) };
    // Taux et dates de l'opération : sans effet sur le choix des clients.
    q = remplace(r"\bciblage\s+(?:de |a )?(?:moins )?\d{1,2}(?= (?:sur|pour)\b)", " ciblage ", &espaces(&q));
    q = remplace(&format!(r"\b(?:en|pour|debut|fin|au mois de|le mois de) (?:{})\b|\ble mois prochain\b", *M), " ", &remplace(A_VENIR, " ", &q));
    q = remplace(r"\b(?:interessante?s?|interesse[es]*|interesser(?:ait|aient)?|pertinente?s?|judicieux|susceptibles?|lance\w*|lancer|organise\w*|allons|allez|contacter|appeler|demarcher|prospecter|placer|offrir|cibler|prevue?s?)\b", " ", &q);
    espaces(&q)
}

// « Présente-moi le comté », « c'est quoi le comté », « comment vendre le comté » : la fiche du produit, s'il est seul cité.
// Sinon ces mots ne changent rien (voir `actions`) : « présente-moi mon CA » reste le CA.
const PRESENTER: &str = r"^(?:et )?(?:(?:tu |vous )?(?:peux|pouvez|pourrais|pourriez) )?(?:me |nous )?(?:present\w*|parle\w*|decri\w*)(?: moi| nous)?(?: un peu)?\b|\bc est quoi\b|\bqu est ce que c est(?: que)?\b|\bcomment (?:le |la |les |l )?(?:vendre|presenter|placer|defendre|argumenter|vanter)\b(?! (?:plus|davantage|mieux|a|au|aux|chez)\b)|\bpourquoi (?:un client (?:devrait|doit) )?(?:acheter|choisir|prendre|commander)\b(?! (?:moins|plus)\b)";
// Tournures qui visent toujours la fiche : « fiche produit », « avantages du… », « prix du… » (le prix tarif du catalogue).
const FICHE_PRODUIT: &str = r"\bfiches? (?:produits?|articles?|techniques?)\b|\barguments? de vente\b|\b(?:avantages?|points? forts?|interets?) (?:du|de la|de l|des|d)\b|\b(?:origine|provenance) (?:du|de la|de l|des|d)\b(?! (?:baisse|hausse|ecart|chute|recul|probleme)s?\b)|\bd ou (?:vient|viennent|provient|proviennent) (?:le|la|les|l|ce|cet|cette|ces)\b(?! (?:baisse|hausse|ecart|chute|recul|probleme|difference|ca|chiffre|vente|progression|perte)s?\b)|\b(?:quel est |c est quoi )?(?:le |son )?(?:prix|tarif)s?(?: tarif| catalogue| de base)?(?: ht)? (?:du|de la|de l|des|d)\b";

fn catalogue(q: &str) -> String {
    espaces(&remplace(PRESENTER, " presenteproduit ", &remplace(FICHE_PRODUIT, " catalogue ", q)))
}

// Bilan d'une opération passée : « la promo comté a-t-elle marché ? », « combien ont rapporté les promotions ? ».
const OPERATION_PASSEE: &str = r"\b(?:promos?|promotions?|operations?|offres? speciales?|campagnes?|destockages?|quinzaines?|lancements?)\b";
pub const BILAN: &str = r"\b(?:bilans?|resultats?|rapporte\w*|marche|marchee?s?|fonctionne\w*|efficac\w*|effets?|reussi\w*|donne|valu|paye)\b";

/// Ramène le bilan d'une opération enregistrée à un mot du lexique. Le nom d'une opération ne compte qu'avec un mot de bilan.
fn bilan_operation(q: &str, d: &Demande) -> String {
    if !(trouve(OPERATION_PASSEE, q) || !d.operation.is_empty()) || !trouve(BILAN, q) {
        return q.to_string();
    }
    let mut q = remplace(BILAN, " ", &remplace(OPERATION_PASSEE, " bilanoperation ", q));
    if !q.contains("bilanoperation") {
        q += " bilanoperation";
    }
    espaces(&q)
}

/// Impayés, prix plancher, concurrents d'un client : ramenés à un mot du lexique avant le contrôle de ce qui est impossible.
fn argent(q: &str) -> String {
    let mut q = remplace(r"\b(?:me|nous) doi(?:t|vent)(?: encore)?(?: de l argent)?\b|\bretards? de (?:paiement|reglement)s?\b|\bfactures? (?:non (?:payee|reglee)s?|impayees?|en retard|echues?|pas (?:payee|reglee)s?)\b|\b(?:ne |n )?(?:paie|paient|paye|payent|regle|reglent)(?: pas| mal| en retard)\b|\bmauvais payeurs?\b", " impaye ", q);
    q = remplace(r"\bprix (?:mini(?:mum|mal|maux)?|minimums?)\b", "plancher", &q); // « en dessous du prix mini »
    q = remplace(r"\b(?:(?:au |en )?dessous (?:du |de )|sous (?:le |les )?)?(?:prix )?planchers?\b", " plancher ", &q);
    // « Les concurrents de Moreau » : notés dans sa fiche. Leurs prix ou leurs ventes ne sont nulle part.
    if !trouve(r"\b(?:combien|prix|tarifs?|catalogue|vend\w*|chiffres?|ca|remises?|moins cher|plus cher)\b", &q) {
        q = remplace(r"\b(?:fournisseurs? )?concurren\w*", " fiche ", &q);
    }
    espaces(&q)
}

const EN_CE_MOMENT: &str = r"\b(?:en ce moment|ces derniers temps|recemment|dernierement)\b";

/// « En ce moment » : les 3 derniers mois. Sans effet si la question a sa période, ou porte sur la situation du jour.
fn en_ce_moment(q: &str, ref_: NaiveDate, aujourdhui: NaiveDate) -> String {
    if !trouve(EN_CE_MOMENT, q) {
        return q.to_string();
    }
    let sans = remplace(EN_CE_MOMENT, " ", q);
    let du_jour = ["inactif", "portefeuille", "a_livrer", "fiche", "potentiel", "visite", "risque", "proposer"]
        .iter()
        .map(|x| action(x))
        .collect::<Vec<_>>()
        .join("|");
    if trouver_periode(&espaces(&sans), ref_, aujourdhui).0.is_some() || trouve(&format!(r"\b(?:ne|n|pas|rien|{du_jour})\b"), &sans) {
        return espaces(&sans);
    }
    espaces(&rx(EN_CE_MOMENT).replacen(q, 1, " sur les 3 derniers mois "))
}

/// Ramène les tournures sur l'avancement des commandes à un mot du lexique.
fn etats_de_commande(q: &str, d: &mut Demande) -> String {
    let mut q = remplace(&format!(r"\b(?:{RESTE} (?:livrer|livraison)|{PAS} livree?s?)\b"), " alivrer ", q);
    q = remplace(&format!(r"\b(?:{RESTE} (?:facturer|facturation)|{PAS} facturee?s?)\b"), " portefeuille ", &q);
    q = remplace(r"\bcommandes? en (?:cours|attente)\b", " portefeuille ", &q);
    // « Remises trop fortes », « trop de remises » : comparées à celles des clients comparables. « Les plus fortes remises » reste un classement.
    q = remplace(&format!(r"\b(?:remises?|rabais|ristournes?)(?: accordees?)?(?: (?:sont|est|qui sont|semblent|paraissent))? (?:{TROP_FORTE})\b|\btrop de (?:remises?|rabais|ristournes?|cadeaux|gestes? commerciaux)\b"),
                 " remiseforte ", &q);
    q = remplace(r"\b(?:(?:taux|niveaux?|pourcentages?) de )?(remises?)(?: accordees?)?\b", " ${1} ", &q);
    if trouve(r"\bderniere commande\b", &q) {
        d.limite = Some(1);
    }
    q = remplace(r"\bdernieres? commandes?\b|\bdetails? (?:de |des |du )?(?:la |sa |ses |mes |les )?commandes?\b|\bou en (?:est|sont) (?:la |les |ma |mes |sa |ses )?commandes?\b",
                 " suivi ", &q);
    espaces(&q)
}

/// Lit la question. `ref_` : dernière date de la base ; `aujourdhui` : jour du calendrier.
/// `noms` : valeurs présentes en base. `precisions` : {mot ambigu: (dimension, noms choisis)}.
pub fn comprendre(question: &str, ref_: NaiveDate, aujourdhui: NaiveDate, noms: &Noms, precisions: &Precisions) -> Demande {
    let vide = vec![];
    let liste = |axe: &str| noms.get(axe).unwrap_or(&vide);
    let mut q = normaliser(question);
    for (mot, chiffre) in [("premier", 1), ("deuxieme", 2), ("second", 2), ("troisieme", 3), ("quatrieme", 4)] {
        q = remplace(&format!(r"\b{mot} (trimestre|semestre)\b"), &format!("{chiffre} ${{1}}"), &q);
    }
    q = remplace(r"\b(cet|l|en|d) ete\b(?! \w+e)", "${1} estival", &q); // la saison, pas le verbe être
    q = remplace(r"\b(?:ce|cette) (?:meme )?cliente?\b", "lui", &q);
    let mut d = Demande::default();
    (d.client, q) = trouver_exacts(&q, liste("client"));
    let (operation, avec_operation) = trouver_exacts(&q, liste("operation"));
    if !operation.is_empty() && trouve(BILAN, &avec_operation) {
        (d.operation, q) = (operation, avec_operation);
    }
    (d.produit, q) = trouver_exacts(&q, liste("produit"));
    (d.commercial, q) = trouver_exacts(&q, liste("commercial"));
    (d.groupement, q) = trouver_exacts(&q, liste("groupement"));
    let entiere = q.clone();
    q = remplace(r"\b(?:operations?|actions?) commerciales?\b", " operation ", &q);
    q = remplace(r"\b(remises?|rabais|ristournes?) commerciales?\b", "${1}", &q);
    q = remplace(r"\bgestes? commercia(?:l|ux)\b", "remise", &q);
    q = remplace(r"\bfutur(?:e|s|es)? client(?:e|s|es)?\b", "prospects", &q); // pas une prévision
    q = argent(&bilan_operation(&catalogue(&ciblage(&visite(&q))), &d));
    if let Some(c) = cherche(IMPOSSIBLE, &q) {
        d.impossible = groupe(&c, 0).map(String::from);
        return d;
    }

    let (sans, n) = remplace_compte(SUR_UN_AN, " ", &q);
    q = sans;
    d.sur_un_an = n > 0;
    q = etats_de_commande(&q, &mut d);
    q = remplace(r"\brisqu\w* (?:de |d )(?:me |nous )?(?:partir|arreter|quitter|perdre)\b|\b(?:risqu\w* (?:de |d )(?:etre )?perdus?)\b", " risque ", &q);
    if trouve(r"\b(?:objectifs?|quotas?)\b", &q) {
        q = remplace(r"\b(?:atteindre|atteinte?s?|(?:me |m )?(?:reste|manque)(?: t il)?|realis\w*|avancements?|rempli\w*|tenir|tenue?s?|en cours|ou en (?:est|sont|suis je))\b", " ", &q);
        q = remplace(r"\b(?:typologies?|types?)(?: de| d)?(?: clients?)?\b", " client ", &q);
        q = espaces(&q);
    }
    q = remplace(r"\b(?:le )?(plus|moins) (?:souvent|frequemment)\b", "${1} de commandes", &q);
    if trouve(r"\bmoyen(?:ne)?\b", &q) && !q.contains("remise") {
        q = remplace(r"\bcommande\b", "panier", &q); // « en moyenne, une commande c'est combien ? »
    }
    q = remplace(r"\bquoi de neuf a (?=vendre|proposer)", "quoi ", &q);
    q = en_ce_moment(&q, ref_, aujourdhui);
    q = remplace(r"\bd ou (?:ca |cela )?(?:vient|viennent|provient|proviennent)\b|\bcomment (?:ca )?se fait(?: il)?\b|\ba quoi (?:est|sont) due?s?\b|\bqu est ce qui explique\b",
                 " explique ", &q);
    q = remplace(r"\b(?:fais|fait|faire|faites)(?: moi| nous)? (?:un|le) point\b", " analyse ", &q);
    q = remplace(r"\bnumeros? de telephone\b", "telephone", &remplace(r"\be mails?\b", "mail", &q));
    q = remplace(r"\b(?:forts?|gros|hauts?) (potentiels?)\b", "${1}", &q);
    q = remplace(r"\btaux de (couverture|retention|attrition|churn)\b", "${1}", &q);
    let absence = trouve(&format!(r"\b(?:ne|n|sans|pas|rien|alivrer|portefeuille|nonvisite|{})\b", action("inactif")), &q);
    if absence {
        if let Some(c) = cherche(&format!(r"\bdepuis (?:plus de |au moins |environ )?({}) (jour|semaine|mois|an|annee)s?\b", *N), &q) {
            d.jours = Some(nombre(groupe(&c, 1).unwrap()) * jours_unite(groupe(&c, 2).unwrap()));
            let tout = c.get(0).unwrap();
            q = format!("{} {}", &q[..tout.start()], &q[tout.end()..]);
        }
    }
    if trouve(&format!(r"\b(?:{})\b", action("comparer")), &q) {
        q = remplace(r"\bentre\b", " ", &q); // « écart entre mars et avril » : deux périodes, pas un intervalle
    }
    q = remplace(r"\bmois (?:par|apres) mois\b|\bau fil des mois\b|\b(?:par|chaque|quels?|meilleurs?|pires?) mois\b", " mensuel ", &q);
    q = remplace(r"\bsans (commandes?|achats?|ventes?)\b", " inactif ", &q);
    while d.periodes.len() < 3 {
        let (periode, reste) = trouver_periode(&q, ref_, aujourdhui);
        q = reste;
        let Some(p) = periode else { break };
        d.periodes.push(p);
    }
    (d.famille, q) = trouver_exacts(&q, liste("famille"));
    (d.ville, q) = trouver_exacts(&q, liste("ville"));

    let classement = action("classement");
    let m = cherche(&format!(r"\btop ({})\b", *N), &q).or_else(|| {
        cherche(&format!(r"\b({}) (?=(?:plus|moins|premiere?s?|pires?|noms?|{classement}|{}|suivi)\b)", *N, *SUJET), &q)
    });
    if let Some(c) = m {
        let g = c.get(1).unwrap();
        if !matches!(g.as_str(), "un" | "une") && nombre(g.as_str()) > 0 {
            d.limite = Some(nombre(g.as_str()));
            q = format!("{} {}", &q[..g.start()], &q[g.end()..]);
        }
    }

    let mots_q: Vec<String> = q.replace('|', " ").split_whitespace().map(String::from).collect();
    let mut inconnus = reconnaitre_partiels(&mut d, mots_q.iter().filter(|x| !connu(x)).cloned().collect(), noms, precisions);
    // Faute de frappe sur un mot du lexique (« chifre », « clinet ») : on corrige.
    let corriges: HashMap<String, String> = inconnus
        .iter()
        .filter_map(|x| LEXIQUE.iter().find(|m| ressemble(x, m)).map(|m| (x.clone(), m.clone())))
        .collect();
    if !trouve(r"\b(?:paniers?|commandes?|remises?)\b", &q) {
        // seules moyennes calculées : panier et remise
        inconnus.extend(mots_q.iter().filter(|x| matches!(x.as_str(), "moyen" | "moyenne")).cloned());
    }
    let mut vus = HashSet::new();
    d.inconnus = inconnus
        .into_iter()
        .filter(|x| vus.insert(x.clone()) && !corriges.contains_key(x))
        .map(|x| if x == "estival" { "été".into() } else { x })
        .collect();
    d.reste = mots_q
        .iter()
        .map(|x| corriges.get(x).cloned().unwrap_or_else(|| x.clone()))
        .filter(|y| connu(y))
        .collect::<Vec<_>>()
        .join(" ");
    // « combien de beurre » : une quantité, pas un montant.
    if let Some(c) = cherche(r"\bcombien (?:de|d) (\S+)", &q) {
        if (!d.produit.is_empty() || !d.famille.is_empty()) && !connu(groupe(&c, 1).unwrap()) {
            d.reste += " quantite";
        }
    }
    trouver_renvoi(&entiere, &mut d, ref_, aujourdhui);
    d
}

/// Ce que la question demande de lister, dans l'ordre de citation.
pub fn sujets(d: &Demande) -> Vec<&'static str> {
    let mut trouves: Vec<(&'static str, i64)> = SUJETS
        .iter()
        .filter_map(|(s, motif)| cherche(&format!(r"\b(?:{motif})\b"), &d.reste).map(|c| (*s, c.get(0).unwrap().start() as i64)))
        .collect();
    let defaut = |t: &mut Vec<(&'static str, i64)>, s: &'static str| {
        if !t.iter().any(|(x, _)| *x == s) {
            t.push((s, -1));
        }
    };
    let r = &d.reste;
    if au_debut(r"(?:et )?(?:a |de |avec |chez )?qui\b", r) {
        defaut(&mut trouves, "client");
    } else if au_debut(r"ou (?:est|je|se|sont)\b", r) {
        defaut(&mut trouves, "ville");
    } else if au_debut(r"(?:que|qu|quoi)\b.*\b(?:commande|achete|achetent|prend|prennent|vend|marche|tourne)\b", r)
        || trouve(r"\b(?:commande|commandent|achete|achetent|prend|prennent) quoi\b", r)
    {
        defaut(&mut trouves, "produit");
    }
    // Tri stable par position : à égalité, l'ordre du lexique, comme `sorted(trouves, key=trouves.get)`.
    trouves.sort_by_key(|(_, p)| *p);
    let mut ordre: Vec<&'static str> = trouves.into_iter().map(|(s, _)| s).collect();
    if ordre.len() >= 2 && ordre[0] == "famille" && ordre[1] == "produit" {
        ordre.remove(1); // « famille de produits »
    }
    ordre
}

pub fn actions(d: &Demande) -> BTreeSet<&'static str> {
    let r = &d.reste;
    let mut a: BTreeSet<&'static str> = ACTIONS
        .iter()
        .filter(|(n, m)| !n.is_empty() && !m.is_empty() && trouve(&format!(r"\b(?:{m})\b"), r))
        .map(|(n, _)| *n)
        .collect();
    if a.contains("presenter") && !(a.len() == 1 && !d.produit.is_empty() && d.client.is_empty()) {
        a.remove("presenter"); // « présente-moi mon CA » : le verbe ne change rien
    }
    let attentes: BTreeSet<&str> = ["portefeuille", "a_livrer", "non_visite"].into();
    if (d.jours.is_some_and(|j| j != 0) && a.is_disjoint(&attentes))
        || trouve(r"\b(?:ne|n)\b.*\b(?:plus|pas|rien|jamais)\b|\b(?:pas|rien|jamais) (?:commande|achete)\b", r)
    {
        a.insert("inactif");
    }
    if a.contains("inactif") || a.contains("proposer") {
        return a;
    }
    if au_debut(r"(?:que|qu|quoi)\b(?!.*\b(?:plus|moins)\b).*\b(?:a|ont)(?: t (?:il|elle|ils|elles))? commandee?s?\b", r)
        || trouve(r"\bquand\b.*\b(?:commande|livr|factur)", r)
    {
        a.insert("suivi");
    }
    if trouve(&format!(r"\b(?:combien|nombre) (?:de |d )(?:{})\b", *SUJET), r) {
        a.insert("nombre");
    }
    if trouve(r"\b(?:combien|nombre|plus|moins) de commandes?\b", r) {
        a.insert("commandes");
    }
    if trouve(r"\b(?:le|la|les) moins\b|\bpires?\b|\bmoins bon|\bmauvais\b|\bpetite?s?\b|\bfaibles?\b", r) {
        a.insert("ordre_moins");
    } else if trouve(r"\bmoins\b", r) {
        a.insert("baisse");
    } else if trouve(r"\b(?:le|la|les|de) plus\b|\bplus (?:gros|important)|\bpremiere?s?\b", r) {
        a.insert("classement");
    } else if d.sur_un_an && trouve(r"\bplus\b", r) {
        a.insert("hausse");
    }
    a
}
