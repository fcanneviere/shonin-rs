//! Choix de l'outil, contrôle de la fiche du modèle, suite de la conversation. Comme `assistant.py` de la maquette.

use std::collections::BTreeSet;
use std::time::Instant;

use base::{Base, Filtre};
use calculs::outils::{Outil, outil};
use calculs::{Options, Resultat, analyses, suivi};
use chrono::NaiveDate;
use serde_json::{Map, Value, json};

use crate::comprehension::{AXES, Demande, NEUTRES, NOMBRES, Noms, POLITESSE, Precisions, actions, comprendre, sujets, trouver_periode};
use crate::texte::{normaliser, remplace, trouve};

/// Options d'un outil, comme la maquette les écrit : `limite`, `jours`, `explicite`, `dimension`, `periodes`…
pub type Opts = Map<String, Value>;

/// Classement selon ce que la question demande de lister.
pub fn classement(sujet: &str) -> &'static str {
    match sujet {
        "client" => "meilleurs_clients",
        "produit" => "meilleurs_produits",
        "famille" => "repartition_familles",
        "ville" => "repartition_villes",
        "groupement" => "repartition_groupements",
        _ => "repartition_commerciaux",
    }
}
const LISTES_DE_CLIENTS: [&str; 5] = ["meilleurs_clients", "clients_en_baisse", "clients_en_hausse", "clients_inactifs", "nombre"];

pub const AIDE: &str = "Je réponds aux questions sur vos ventes. Par exemple : « Quel est mon CA ce trimestre ? », \
                        « Quels clients sont en baisse ? », « Top 5 des produits en mars ».";

/// Clé de `precisions` : le client que désigne « son », « il »… Ne peut pas être un mot de la question.
pub const RENVOI: &str = "|renvoi";

#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    /// Le modèle ne répond pas, et les règles ne proposent rien.
    #[error("assistant indisponible : {0}")]
    Indisponible(String),
    #[error(transparent)]
    Calcul(#[from] calculs::Erreur),
}

impl From<base::Erreur> for Erreur {
    fn from(e: base::Erreur) -> Self {
        Erreur::Calcul(e.into())
    }
}

type R<T> = Result<T, Erreur>;

/// Une analyse proposée, lancée telle quelle d'un clic : libellé, outil, filtre, options.
pub type Proposition = (String, String, Filtre, Opts);

#[derive(Debug, Clone, Default)]
pub struct Reponse {
    pub texte: String,
    pub resultat: Option<Resultat>,
    pub outil: Option<String>,
    pub filtre: Option<Filtre>,
    pub options: Opts,
    pub question: String,
    /// Outil, période et filtres réellement utilisés : la ligne « Calcul ».
    pub source: String,
    /// La question est reprise avec la précision choisie.
    pub choix: Vec<(String, Precisions)>,
    pub propositions: Vec<Proposition>,
    /// Question interprétée par le modèle : à confirmer.
    pub traduite: bool,
    /// Pour le journal : règles, précision, modèle, refus, aide, confirmé, choisi, choix manuel, indisponible.
    pub chemin: String,
    /// Fiche rendue par le modèle, telle quelle.
    pub fiche: Option<Value>,
    /// Secondes passées à attendre le modèle.
    pub duree: Option<f64>,
    /// Pour un calcul lancé d'un clic : la question qui l'a amené.
    pub demande: String,
}

impl Reponse {
    fn texte(texte: impl Into<String>, question: &str, chemin: &str) -> Self {
        Reponse { texte: texte.into(), question: question.into(), chemin: chemin.into(), ..Default::default() }
    }
}

/// Le traducteur : la fiche du modèle pour une question, ou la raison de son échec.
pub type Traduire<'a> = dyn FnMut(&str) -> Result<Value, String> + 'a;

fn colonne(base: &Base, sql: &str) -> R<Vec<String>> {
    Ok(base.requete(sql, &[])?.lignes.into_iter().filter_map(|mut l| l.remove(0).as_str().map(String::from)).collect())
}

/// Valeurs présentes en base, avec les prospects (qui n'ont qu'une fiche) et les produits du catalogue pas encore vendus.
pub fn noms_connus(base: &Base) -> R<Noms> {
    let mut noms = Noms::new();
    noms.insert("client".into(), colonne(base, "SELECT client FROM lignes UNION SELECT nom FROM clients ORDER BY 1")?);
    noms.insert("ville".into(), colonne(base, "SELECT DISTINCT ville FROM lignes ORDER BY 1")?);
    let mut familles: BTreeSet<String> = colonne(base, "SELECT DISTINCT famille FROM lignes")?.into_iter().collect();
    familles.extend(colonne(base, "SELECT famille FROM catalogue WHERE famille IS NOT NULL")?);
    noms.insert("famille".into(), familles.into_iter().collect());
    noms.insert("produit".into(), colonne(base, "SELECT produit FROM lignes UNION SELECT produit FROM catalogue ORDER BY 1")?);
    let en_dernier = |l: Vec<String>, dernier: &str| -> Vec<String> {
        let mut l: BTreeSet<String> = l.into_iter().collect();
        let present = l.remove(dernier);
        let mut v: Vec<String> = l.into_iter().collect();
        if present {
            v.push(dernier.into());
        }
        v
    };
    let i = analyses::INDEPENDANTS;
    noms.insert("groupement".into(), en_dernier(colonne(base, &format!(
        "SELECT DISTINCT groupement FROM commandes UNION SELECT coalesce(nullif(groupement, ''), '{i}') AS groupement FROM clients"))?, i));
    let n = analyses::NON_ATTRIBUE;
    noms.insert("commercial".into(), en_dernier(colonne(base, &format!(
        "SELECT coalesce(nullif(commercial, ''), '{n}') AS commercial FROM clients UNION SELECT DISTINCT commercial FROM commandes"))?, n));
    noms.insert("operation".into(), suivi::liste_operations(base)?.into_iter().map(|o| o.libelle).collect());
    Ok(noms)
}

/// Ce que dit la question l'emporte sur les filtres de l'écran.
pub fn appliquer(filtre: &Filtre, d: &Demande) -> Filtre {
    let mut f = filtre.clone();
    if let Some((debut, fin)) = d.periodes.first() {
        (f.debut, f.fin) = (*debut, *fin);
    }
    for axe in AXES {
        let noms = d.axe(axe);
        if !noms.is_empty() {
            let mut uniques: Vec<String> = vec![];
            for n in noms {
                if !uniques.contains(n) {
                    uniques.push(n.clone());
                }
            }
            f = analyses::avec_axe(&f, axe, uniques);
        }
    }
    f
}

fn elements_cites(d: &Demande) -> Option<Value> {
    let noms = [("clients", &d.client), ("villes", &d.ville), ("familles", &d.famille), ("produits", &d.produit),
                ("groupements", &d.groupement), ("commerciaux", &d.commercial)];
    let cites: Map<String, Value> = noms.iter().filter(|(_, n)| !n.is_empty()).map(|(c, n)| (c.to_string(), json!(n))).collect();
    (!cites.is_empty()).then_some(Value::Object(cites))
}

/// Les options de la maquette, lues par les calculs. `aujourdhui` n'est pas une option : c'est le jour du calendrier.
pub fn options_calcul(o: &Opts, aujourdhui: NaiveDate) -> R<Options> {
    let mut options = Options::depuis_json(&Value::Object(o.clone()))?;
    options.aujourdhui = Some(aujourdhui);
    Ok(options)
}

/// Ce qui est vraiment calculé. Affiché sous chaque réponse et sur les boutons de confirmation.
pub fn decrire(nom: &str, filtre: &Filtre, o: &Opts) -> String {
    let options = Options::depuis_json(&Value::Object(o.clone())).unwrap_or_default();
    calculs::decrire(outil(nom).expect("outil connu"), filtre, &options)
}

fn periodes_json(p: &[(NaiveDate, NaiveDate)]) -> Value {
    Value::Array(p.iter().map(|(a, b)| json!([a.format("%Y-%m-%d").to_string(), b.format("%Y-%m-%d").to_string()])).collect())
}

/// Lance un outil, comme `assistant.lancer` de la maquette.
pub fn lancer(base: &Base, nom: &str, filtre: &Filtre, options: &Opts, question: &str, aujourdhui: NaiveDate) -> R<Reponse> {
    let o = outil(nom).ok_or_else(|| calculs::Erreur::Inconnu(nom.into()))?;
    let mut options = options.clone();
    let periodes = options_calcul(&options, aujourdhui)?.periodes;
    if !periodes.is_empty() {
        let (p, entiere) = analyses::a_periode_egale(base, &periodes)?;
        options.insert("periodes".into(), periodes_json(&p));
        if let Some(e) = entiere {
            options.insert("entiere".into(), periodes_json(&[e])[0].clone());
        }
    }
    let f = calculs::filtre_utile(o, filtre);
    let resultat = analyses::calculer(base, nom, &f, &options_calcul(&options, aujourdhui)?)?;
    let source = decrire(nom, &f, &options);
    Ok(Reponse {
        texte: resultat.texte.clone(), resultat: Some(resultat), outil: Some(nom.into()), filtre: Some(f), options,
        question: question.into(), source, ..Default::default()
    })
}

/// Options lues dans la question : nombre de résultats, durée, période citée.
fn options_de(d: &Demande) -> Opts {
    let mut o = Opts::new();
    if let Some(l) = d.limite.filter(|l| *l != 0) {
        o.insert("limite".into(), json!(l));
    }
    if let Some(j) = d.jours.filter(|j| *j != 0) {
        o.insert("jours".into(), json!(j));
    }
    if !d.periodes.is_empty() {
        o.insert("explicite".into(), json!(true));
    }
    o
}

fn avec(o: &Opts, ajouts: &[(&str, Value)]) -> Opts {
    let mut o = o.clone();
    for (k, v) in ajouts {
        o.insert(k.to_string(), v.clone());
    }
    o
}

fn seul(o: &str, opts: Opts) -> Vec<(String, Opts)> {
    vec![(o.to_string(), opts)]
}

/// Les actions trouvées sont toutes parmi celles-ci.
fn seulement(a: &BTreeSet<&str>, permis: &[&str]) -> bool {
    a.iter().all(|x| permis.contains(x))
}

fn jours_seuls(d: &Demande) -> Opts {
    let mut o = Opts::new();
    if let Some(j) = d.jours.filter(|j| *j != 0) {
        o.insert("jours".into(), json!(j));
    }
    o
}

/// Portefeuille, livraisons, remises et détail des commandes. Tout autre mot d'analyse fait douter.
fn outils_commandes(d: &Demande, s: &[&str], a: &BTreeSet<&str>, options: &Opts) -> Vec<(String, Opts)> {
    if s.len() > 1 {
        return vec![];
    }
    let axe = match s.first() {
        Some(x) => avec(options, &[("dimension", json!(x))]),
        None => options.clone(),
    };
    if a.contains("remise") {
        let o = if a.contains("ordre_moins") { avec(&axe, &[("ordre", json!("moins"))]) } else { axe };
        return if seulement(a, &["remise", "total", "classement", "ordre_moins"]) { seul("remises", o) } else { vec![] };
    }
    if a.contains("a_livrer") {
        let permis = seulement(a, &["a_livrer", "portefeuille", "suivi", "total", "commandes"]);
        return if permis { seul("suivi_commandes", avec(options, &[("etat", json!(analyses::ETATS[0]))])) } else { vec![] };
    }
    if a.contains("portefeuille") {
        if trouve(r"\bportefeuilles? (?:de |des )?client", &d.reste) {
            return vec![]; // « portefeuille clients » : la clientèle, pas les commandes
        }
        if s == ["client"] && trouve(r"\b(?:ne|n)\b", &d.reste) {
            return vec![]; // « quels clients n'ont pas été facturés » : sans facture, ou avec une commande en attente ?
        }
        if a.contains("livraison") {
            let permis = seulement(a, &["portefeuille", "livraison", "suivi", "total", "commandes"]);
            return if permis { seul("suivi_commandes", avec(options, &[("etat", json!(analyses::ETATS[1]))])) } else { vec![] };
        }
        return if seulement(a, &["portefeuille", "total", "commandes", "classement", "quantite"]) { seul("portefeuille", axe) } else { vec![] };
    }
    if a.contains("suivi") && (s.is_empty() || s == ["produit"]) {
        return if seulement(a, &["suivi", "livraison", "total"]) { seul("suivi_commandes", options.clone()) } else { vec![] };
    }
    vec![] // « combien ai-je livré en mars ? » : les montants ne sont pas calculés à la date de livraison
}

/// Raison de ne pas lancer l'outil sur la demande, ou rien s'il sait tenir compte de tout ce qui est cité.
/// `requis` : vérifier aussi ce qui doit être cité. Les règles s'en passent : l'outil demande alors lui-même le client ou le produit.
/// `en_ce_moment` : la période que donne « en ce moment ». Un outil qui lit la situation du jour l'accepte.
pub fn hors_contrat(nom: &str, d: &Demande, requis: bool, en_ce_moment: Option<(NaiveDate, NaiveDate)>) -> Option<String> {
    let o: &Outil = outil(nom)?;
    let articles = !d.produit.is_empty() || !d.famille.is_empty();
    if requis {
        if o.client == "un" && d.client.len() != 1 {
            return Some("Je ne vois pas de quel client il s'agit.".into());
        }
        if o.articles == "produit" && d.produit.is_empty() {
            return Some("Je ne vois pas de quel produit il s'agit.".into());
        }
        if o.articles == "requis" && !articles {
            return Some("Je ne vois pas quel produit ou quelle famille proposer.".into());
        }
    }
    let periode_refusee = !o.periode && !d.periodes.is_empty()
        && !(o.en_ce_moment && en_ce_moment.is_some_and(|p| d.periodes == [p]));
    // Un refus sans raison écrite ne compte pas, comme dans la maquette.
    if (o.client == "aucun" && !d.client.is_empty()) || periode_refusee || (!o.ville && !d.ville.is_empty()) {
        return Some(o.refus.to_string()).filter(|r| !r.is_empty());
    }
    if o.articles == "aucun" && articles {
        return Some(if o.refus.is_empty() { calculs::outils::SANS_ARTICLE } else { o.refus }.to_string());
    }
    if !o.equipe && (!d.groupement.is_empty() || !d.commercial.is_empty()) {
        return Some("Cette analyse ne se fait pas par groupement ni par commercial.".into());
    }
    None
}

/// Outils justifiés par les mots de la question. Liste vide : rien ne permet de trancher.
pub fn outils_possibles(d: &Demande) -> Vec<(String, Opts)> {
    let possibles = outils_possibles_bruts(d);
    // « Qui de Claire ou d'Inès vend le plus ? » : ce sont les éléments cités qu'on départage, pas les clients.
    if possibles.iter().any(|(o, _)| o == "meilleurs_clients") && !trouve(r"\bclient", &d.reste)
        && ["ville", "groupement", "commercial"].iter().any(|c| d.axe(c).len() > 1)
    {
        return vec![];
    }
    // Un outil qui ne sait pas tenir compte d'un élément cité n'est pas lancé. Ce qui manque, l'outil le demande lui-même.
    if possibles.iter().any(|(o, _)| hors_contrat(o, d, false, None).is_some()) {
        return vec![];
    }
    // Un groupement ou un commercial demandé comme axe : seuls les outils qui savent en tenir compte.
    if sujets(d).iter().any(|s| matches!(*s, "groupement" | "commercial")) {
        if possibles.iter().any(|(o, _)| !outil(o).is_some_and(|x| x.equipe)) {
            return vec![];
        }
        if possibles.iter().any(|(o, opt)| {
            matches!(opt.get("dimension").and_then(Value::as_str), Some("groupement" | "commercial"))
                && matches!(o.as_str(), "analyse_ventes" | "portefeuille" | "suivi_commandes")
        }) {
            return vec![];
        }
    }
    possibles
}

/// Marges, ventes sous le prix plancher, impayés et bilan des opérations.
fn argent(d: &Demande, s: &[&str], a: &BTreeSet<&str>, options: &Opts) -> Vec<(String, Opts)> {
    let sujet = s.first().copied();
    let hors = |permis: &[&str]| s.iter().any(|x| !permis.contains(x));
    if a.contains("bilan_operation") {
        // « La promo comté a-t-elle marché ? » : l'opération enregistrée, ses dates et ses articles.
        if !d.client.is_empty() || !d.ville.is_empty() || !d.periodes.is_empty() || !d.groupement.is_empty() || !d.commercial.is_empty()
            || s.len() > 1 || hors(&["produit", "famille"]) || !seulement(a, &["bilan_operation", "total", "analyse", "classement", "hausse"])
        {
            return vec![];
        }
        return seul("bilan_operations", Opts::new());
    }
    if a.contains("impaye") {
        if !d.produit.is_empty() || !d.famille.is_empty() || !d.periodes.is_empty() || hors(&["client"])
            || !seulement(a, &["impaye", "total", "classement", "risque", "fiche", "global"])
        {
            return vec![];
        }
        let mut o = Opts::new();
        if let Some(l) = d.limite.filter(|l| *l != 0) {
            o.insert("limite".into(), json!(l));
        }
        return seul("impayes", o);
    }
    if a.contains("plancher") {
        if d.periodes.len() > 1 || hors(&["client", "produit"])
            || !seulement(a, &["plancher", "total", "classement", "remise", "marge", "quantite"])
        {
            return vec![];
        }
        return seul("ventes_sous_plancher", options.clone());
    }
    if a.contains("marge") {
        // « Quelle est ma marge ? », « les clients les moins rentables », « marge par famille ».
        if d.periodes.len() > 1 || s.len() > 1 || !seulement(a, &["marge", "total", "classement", "ordre_moins", "analyse", "global"]) {
            return vec![];
        }
        let mut o = options.clone();
        if let Some(x) = sujet {
            o.insert("dimension".into(), json!(x));
        }
        o.insert("ordre".into(), json!(if a.contains("ordre_moins") { "moins" } else { "plus" }));
        return seul("marges", o);
    }
    vec![]
}

fn outils_possibles_bruts(d: &Demande) -> Vec<(String, Opts)> {
    let s = sujets(d);
    let mut a = actions(d);
    let sujet = s.first().copied();
    let un_client = d.client.len() == 1;
    let options = options_de(d);
    let hors = |permis: &[&str]| s.iter().any(|x| !permis.contains(x));
    let a_un = |noms: &[&str], a: &BTreeSet<&str>| noms.iter().any(|n| a.contains(n));

    if a_un(&["marge", "plancher", "impaye", "bilan_operation"], &a) {
        return argent(d, &s, &a, &options);
    }
    let vise = !d.produit.is_empty() || !d.famille.is_empty();
    if a_un(&["catalogue", "presenter"], &a) || (a.contains("fiche") && !d.produit.is_empty() && d.client.is_empty()) {
        // « Présente-moi le comté », « argumentaire du beurre » : la fiche d'un produit, sans période ni client.
        if !d.client.is_empty() || !d.ville.is_empty() || !d.periodes.is_empty() || d.produit.is_empty()
            || !seulement(&a, &["catalogue", "presenter", "fiche"]) || !(s.is_empty() || s == ["produit"])
        {
            return vec![];
        }
        return seul("fiche_produit", Opts::new());
    }
    if a.contains("prospect") {
        // « Quels prospects relancer ? », « où en sont mes prospects ? »
        if !d.client.is_empty() || !d.produit.is_empty() || !d.famille.is_empty() || !d.periodes.is_empty()
            || !seulement(&a, &["prospect", "inactif", "total", "classement", "potentiel", "visite"]) || hors(&["client", "ville"])
        {
            return vec![];
        }
        return seul("prospects", jours_seuls(d));
    }
    let suivis = ["segment", "retention", "couverture"];
    if a_un(&suivis, &a) {
        // « Segmente mes clients », « rétention de mes clients », « couverture de mes gros clients » : sans période ni client.
        if !d.client.is_empty() || !d.periodes.is_empty() || suivis.iter().filter(|x| a.contains(*x)).count() > 1 || hors(&["client", "ville"]) {
            return vec![];
        }
        if a.contains("segment") {
            return if !(vise || !seulement(&a, &["segment", "total", "classement", "analyse"])) { seul("segments_clients", Opts::new()) } else { vec![] };
        }
        if a.contains("retention") {
            return if seulement(&a, &["retention", "total", "analyse", "evolution"]) { seul("cohortes", Opts::new()) } else { vec![] };
        }
        let permis = !(vise || !seulement(&a, &["couverture", "visite", "histo_visite", "classement", "total", "analyse"]));
        return if permis { seul("couverture_visites", jours_seuls(d)) } else { vec![] };
    }
    if a.contains("ciblage") || (a.contains("proposer") && vise && s.contains(&"client") && !un_client) {
        if !d.periodes.is_empty() || un_client || !seulement(&a, &["ciblage", "proposer", "classement", "total", "analyse"])
            || hors(&["client", "produit"])
        {
            return vec![];
        }
        return seul("cibler_clients", options);
    }
    if a.contains("objectif") {
        if d.periodes.len() > 1 || s.len() > 1 || !seulement(&a, &["objectif", "global", "total", "analyse", "visite", "quantite"]) {
            return vec![];
        }
        let mut precis = Opts::new();
        if let Some(sur) = elements_cites(d) {
            precis.insert("sur".into(), sur);
        }
        if a.contains("global") {
            precis.insert("portee".into(), json!([]));
        } else if let Some(x) = sujet {
            let portee: &[&str] = match x {
                "client" => &["types", "clients"],
                "famille" => &["familles"],
                "produit" => &["produits"],
                "ville" => &["villes"],
                "groupement" => &["groupements"],
                _ => &["commerciaux"],
            };
            precis.insert("portee".into(), json!(portee));
        }
        if a.contains("visite") || a.contains("quantite") {
            precis.insert("mesure".into(), json!(if a.contains("visite") { "visites" } else { "quantite" }));
        }
        let mut o = options;
        o.extend(precis);
        return seul("suivi_objectifs", o);
    }
    if a.contains("histo_visite") || a.contains("non_visite") {
        if !d.famille.is_empty() || !d.produit.is_empty() || d.periodes.len() > 1 || !(s.is_empty() || s == ["client"]) {
            return vec![];
        }
        if a.contains("non_visite") {
            return if a.len() == 1 && d.periodes.is_empty() { seul("clients_a_visiter", options) } else { vec![] };
        }
        return if seulement(&a, &["histo_visite", "total", "classement"]) { seul("historique_visites", options) } else { vec![] };
    }
    if a.contains("visite") || a.contains("risque") {
        if !d.periodes.is_empty() || s.len() > 1 || !seulement(&a, &["visite", "risque", "analyse", "classement"])
            || !(s.is_empty() || s == ["client"])
        {
            return vec![];
        }
        if a.contains("visite") && un_client {
            return seul("preparer_visite", Opts::new());
        }
        // « Qui dois-je visiter ? » : ceux qui risquent de partir.
        return if a.contains("risque") || !s.is_empty() { seul("clients_a_risque", options) } else { vec![] };
    }
    if a.contains("remise_forte") {
        // « Pourquoi ses remises sont trop fortes ? » : aucun calcul ne le dit.
        if d.periodes.len() > 1 || hors(&["client", "produit"]) || !seulement(&a, &["remise_forte", "remise", "total", "classement", "analyse"]) {
            return vec![];
        }
        return seul("remises_a_revoir", options);
    }
    if a.contains("expliquer") || a.contains("analyse") {
        let autres: BTreeSet<&str> = a.iter().filter(|x| !matches!(**x, "expliquer" | "analyse" | "total")).copied().collect();
        let mouvement: Vec<&str> = autres.iter().filter(|x| matches!(**x, "baisse" | "hausse")).copied().collect();
        if autres.iter().all(|x| matches!(*x, "baisse" | "hausse" | "evolution")) && s.len() < 2
            && (a.contains("expliquer") || !(sujet.is_some() && !autres.is_empty()))
        {
            if d.periodes.len() > 2 {
                return vec![];
            }
            let mut o = options;
            if let Some(x) = sujet {
                o.insert("dimension".into(), json!(x));
            }
            if mouvement.len() == 1 {
                o.insert("sens".into(), json!(mouvement[0]));
            }
            if d.periodes.len() == 2 {
                o.insert("periodes".into(), periodes_json(&d.periodes));
            }
            return seul("analyse_ventes", o);
        }
        if a.contains("expliquer") {
            return vec![]; // « pourquoi cette remise ? » : aucun calcul ne l'explique
        }
        a.remove("analyse"); // « analyse de mes remises » : l'outil des remises répond
    }
    if d.periodes.len() > 1 {
        let simple = d.periodes.len() == 2 && s.is_empty() && seulement(&a, &["comparer", "total", "evolution"]);
        return if simple { seul("comparer", Opts::from_iter([("periodes".to_string(), periodes_json(&d.periodes))])) } else { vec![] };
    }
    if a.contains("fiche") || a.contains("potentiel") {
        if !d.periodes.is_empty() || !d.famille.is_empty() || !d.produit.is_empty() || !seulement(&a, &["fiche", "potentiel", "total", "classement"])
            || !(s.is_empty() || s == ["client"])
        {
            return vec![];
        }
        if un_client {
            return seul("fiche_client", Opts::new());
        }
        return if !a.contains("fiche") { seul("potentiel_clients", options) } else { vec![] };
    }
    if a_un(&["portefeuille", "a_livrer", "livraison", "suivi", "remise"], &a) {
        return outils_commandes(d, &s, &a, &options);
    }
    let plusieurs = AXES.iter().any(|c| d.axe(c).len() > 1);
    if a.contains("comparer") {
        if plusieurs {
            return seul("comparer", options);
        }
        if let (Some(x), 1) = (sujet, s.len()) {
            return seul(classement(x), options);
        }
        return if d.sur_un_an { seul("chiffre_affaires", options) } else { vec![] };
    }
    if a.contains("proposer") {
        return seul("produits_a_proposer", options);
    }
    if sujet.is_some() && d.reste.contains("panier") {
        return vec![]; // le panier moyen n'est pas calculé par client ou par produit
    }
    if a.contains("inactif") {
        // « qui n'achète pas de beurre » vise aussi ceux qui n'en ont jamais pris : aucun outil ne le calcule.
        if sujet == Some("client") && vise && !(d.jours.is_some_and(|j| j != 0) || !d.periodes.is_empty() || trouve(r"\bplus\b", &d.reste)) {
            return vec![];
        }
        if sujet == Some("produit") && un_client && trouve(r"\b(?:ne|n)\b.*\bplus\b", &d.reste) {
            return seul("clients_inactifs", avec(&options, &[("dimension", json!("produit"))])); // achetés avant, plus maintenant
        }
        if sujet == Some("produit") && (un_client || s.contains(&"client")) {
            return seul("produits_a_proposer", options);
        }
        if un_client {
            return seul("chiffre_affaires", options); // donne la date de dernière commande
        }
        return if s.len() < 2 { seul("clients_inactifs", avec(&options, &[("dimension", json!(sujet.unwrap_or("client")))])) } else { vec![] };
    }
    if s.len() > 1 {
        return vec![]; // « produits par client » : deux axes, c'est le tableau croisé
    }

    let mouvements: Vec<&str> = ["baisse", "hausse"].into_iter().filter(|m| a.contains(m)).collect();
    if !mouvements.is_empty() || a.contains("evolution") {
        let mut possibles: Vec<(String, Opts)> = match sujet {
            Some(x) => mouvements.iter().map(|m| (format!("clients_en_{m}"), avec(&options, &[("dimension", json!(x))]))).collect(),
            None => vec![],
        };
        if a.contains("evolution") || sujet.is_none() {
            possibles.push(("evolution_mensuelle".into(), options));
        }
        return possibles;
    }
    let mesure = if a.contains("quantite") { "Quantité" } else if a.contains("commandes") { "Commandes" } else { "CA" };
    if a.contains("nombre") {
        return seul("nombre", avec(&options, &[("dimension", sujet.map_or(Value::Null, |x| json!(x)))]));
    }
    if let Some(x) = sujet {
        let ordre = if a.contains("ordre_moins") { "moins" } else { "plus" };
        return seul(classement(x), avec(&options, &[("mesure", json!(mesure)), ("ordre", json!(ordre))]));
    }
    if plusieurs && !d.sur_un_an && trouve(r"\b(?:mieux|plus|moins)\b", &d.reste) {
        return seul("comparer", options); // « Nantes ou Rennes, où je vends le mieux ? » : pas leur total
    }
    if a.contains("ordre_moins") || a.contains("classement") {
        return vec![]; // « le top 5 » : de quoi ?
    }
    if mesure != "CA" {
        return seul(if mesure == "Quantité" { "quantites" } else { "commandes" }, options);
    }
    if a.contains("total") { seul("chiffre_affaires", options) } else { vec![] }
}

/// « Le patron de Bellevue », « des packs d'eau » : ces mots ne sont pas des noms à chercher en base.
const PAS_UN_NOM: [&str; 22] = ["pack", "packs", "sac", "sacs", "carton", "cartons", "bouteille", "bouteilles", "bidon", "bidons", "patron",
    "patronne", "chef", "cheffe", "gerant", "gerante", "directeur", "directrice", "responsable", "acheteur", "acheteuse", "colis"];

/// Le modèle range parfois dans `condition` une période, une durée ou un nombre de résultats que Rust a déjà lus.
fn deja_compris(condition: &str, d: &Demande, ref_: NaiveDate, aujourdhui: NaiveDate) -> bool {
    let mut q = normaliser(condition);
    loop {
        let (periode, reste) = trouver_periode(&q, ref_, aujourdhui);
        match periode {
            Some(p) if d.periodes.contains(&p) => q = reste,
            _ => break,
        }
    }
    if d.jours.is_some_and(|j| j != 0) {
        q = remplace(r"\b(?:plus de |au moins |environ )?\w+ (?:jour|semaine|mois|an|annee)s?\b", " ", &q);
    }
    let mut permis: BTreeSet<String> =
        ["depuis", "en", "sur", "de", "d", "le", "la", "du", "au", "a", "et", "face", "contre"].iter().map(|x| x.to_string()).collect();
    if let Some(l) = d.limite.filter(|l| *l != 0) {
        permis.insert(l.to_string());
        permis.extend(NOMBRES.iter().filter(|(_, n)| *n == l).map(|(m, _)| m.to_string()));
    }
    q.split_whitespace().all(|m| permis.contains(m))
}

/// Analyses dont le sens contient déjà un « sans » (« livré sans facture ») : le mot qui le confirme, resté dans la question.
fn sans_voulu(analyse: &str) -> Option<&'static str> {
    match analyse {
        "commandes_livrees_non_facturees" => Some(r"\bfactur"),
        "commandes_a_livrer" => Some(r"\blivr"),
        _ => None,
    }
}

fn champ<'a>(fiche: &'a Value, cle: &str) -> Result<&'a Value, String> {
    fiche.get(cle).ok_or_else(|| format!("fiche sans « {cle} » : {fiche}"))
}

fn texte_de<'a>(fiche: &'a Value, cle: &str) -> Result<&'a str, String> {
    champ(fiche, cle)?.as_str().ok_or_else(|| format!("« {cle} » n'est pas un texte : {fiche}"))
}

/// Contrôle la fiche du modèle. Renvoie (outil, options), ou la raison de ne pas calculer.
/// Noms, périodes et nombres viennent toujours de `comprendre`, jamais du modèle.
/// `Err` : la fiche est mal formée (le modèle n'a pas répondu correctement).
fn demande_traduite(d: &Demande, fiche: &Value, ref_: NaiveDate, aujourdhui: NaiveDate) -> Result<Result<(String, Opts), String>, String> {
    let mut analyse = texte_de(fiche, "analyse")?.to_string();
    let condition = texte_de(fiche, "condition")?;
    let noms: Vec<&str> = champ(fiche, "noms")?.as_array().ok_or("« noms » n'est pas une liste")?.iter().filter_map(Value::as_str).collect();
    let par = texte_de(fiche, "par")?;
    let ordre = texte_de(fiche, "ordre")?;
    if analyse == "aucune" {
        return Ok(Err("Je n'ai pas d'analyse qui réponde à cette question.".into()));
    }
    if !deja_compris(condition, d, ref_, aujourdhui) {
        return Ok(Err(format!("Je ne sais pas appliquer cette condition : « {} ».", condition.trim())));
    }
    let inconnus: BTreeSet<String> = d.inconnus.iter().map(|x| normaliser(x)).filter(|x| !PAS_UN_NOM.contains(&x.as_str())).collect();
    for nom in &noms {
        let n = normaliser(nom);
        let perdus: Vec<&str> =
            n.split_whitespace().filter(|m| inconnus.contains(*m) && !NEUTRES.contains(m) && m.chars().count() > 2).collect();
        if !perdus.is_empty() {
            return Ok(Err(format!("Je ne trouve pas « {} » dans vos données.", perdus.join(" "))));
        }
    }
    let nombres: Vec<&String> = inconnus.iter().filter(|m| m.chars().any(|c| c.is_ascii_digit())).collect();
    if !nombres.is_empty() {
        return Ok(Err(format!("Je ne sais pas quoi faire de « {} ».", nombres.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(", "))));
    }
    let saisons = ["ete", "hiver", "printemps", "automne", "noel", "paques", "ramadan", "rentree", "vacances"];
    let moment: Vec<&String> = inconnus.iter().filter(|m| saisons.contains(&m.as_str())).collect();
    if !moment.is_empty() {
        let liste = moment.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(", ");
        return Ok(Err(format!("Je ne sais pas à quelles dates correspond « {liste} » : citez les mois.")));
    }
    // « livré sans facture » : le « sans » est l'analyse elle-même. Accepté seulement si rien n'est cité, qu'il pourrait exclure.
    let voulu = sans_voulu(&analyse).is_some_and(|m| trouve(m, &d.reste)) && AXES.iter().all(|c| d.axe(c).is_empty());
    if inconnus.contains("sans") && !voulu {
        return Ok(Err("Je ne sais pas appliquer une exclusion (« sans »).".into()));
    }
    if actions(d).contains("livraison") && matches!(analyse.as_str(), "chiffre_affaires" | "quantites" | "commandes" | "evolution_mensuelle") {
        return Ok(Err("Je ne calcule pas de total à la date de livraison.".into()));
    }

    let mut options = options_de(d);
    let plusieurs = AXES.iter().any(|c| d.axe(c).len() > 1);
    if !par.is_empty() && d.axe(par).is_empty() && d.periodes.len() < 2 && (analyse == "chiffre_affaires" || (analyse == "comparer" && !plusieurs)) {
        analyse = classement(par).into(); // « le CA par ville », « lequel de mes secteurs… »
    }
    let etat = match analyse.as_str() {
        "commandes_a_livrer" => Some(analyses::ETATS[0]),
        "commandes_livrees_non_facturees" => Some(analyses::ETATS[1]),
        _ => None,
    };
    if let Some(e) = etat {
        analyse = "suivi_commandes".into();
        options.insert("etat".into(), json!(e));
    }
    if d.periodes.len() > 1 {
        if d.periodes.len() == 2 && matches!(analyse.as_str(), "comparer" | "analyse_ventes" | "chiffre_affaires") {
            let nom = if analyse == "analyse_ventes" { "analyse_ventes" } else { "comparer" };
            return Ok(Ok((nom.into(), Opts::from_iter([("periodes".to_string(), periodes_json(&d.periodes))]))));
        }
        return Ok(Err("Je ne sais pas croiser ces périodes.".into()));
    }
    if analyse == "comparer" && !plusieurs {
        return Ok(Err("Je ne vois pas les deux éléments à comparer.".into()));
    }
    if outil(&analyse).is_none() {
        return Err(format!("analyse inconnue : {analyse}"));
    }
    let en_ce_moment = trouver_periode("sur les 3 derniers mois", ref_, aujourdhui).0;
    if let Some(raison) = hors_contrat(&analyse, d, true, en_ce_moment) {
        return Ok(Err(raison));
    }
    if matches!(par, "groupement" | "commercial") && !outil(&analyse).is_some_and(|o| o.equipe) {
        return Ok(Err("Cette analyse ne se fait pas par groupement ni par commercial.".into()));
    }
    match analyse.as_str() {
        "fiche_produit" => return Ok(Ok((analyse, Opts::new()))),
        "prospects" => return Ok(Ok((analyse, jours_seuls(d)))),
        "segments_clients" | "cohortes" => return Ok(Ok((analyse, Opts::new()))),
        "couverture_visites" => return Ok(Ok((analyse, jours_seuls(d)))),
        _ => {}
    }
    if matches!(par, "groupement" | "commercial") && analyse == "analyse_ventes" {
        return Ok(Err("L'analyse des ventes ne se détaille pas par groupement ni par commercial.".into()));
    }
    if analyse == "suivi_objectifs" {
        if let Some(sur) = elements_cites(d) {
            options.insert("sur".into(), sur);
        }
    }
    // « Les surgelés baissent ? » : une liste d'une seule famille ne dit rien, l'analyse si.
    if matches!(analyse.as_str(), "clients_en_baisse" | "clients_en_hausse") && !par.is_empty() && d.axe(par).len() == 1 {
        let sens = analyse.trim_start_matches("clients_en_").to_string();
        return Ok(Ok(("analyse_ventes".into(), avec(&options, &[("sens", json!(sens))]))));
    }
    if !par.is_empty() && matches!(analyse.as_str(), "clients_en_baisse" | "clients_en_hausse" | "clients_inactifs" | "portefeuille" | "remises"
                                   | "marges" | "nombre" | "analyse_ventes") {
        options.insert("dimension".into(), json!(par));
    }
    let classements = ["meilleurs_clients", "meilleurs_produits", "repartition_familles", "repartition_villes", "repartition_groupements",
                       "repartition_commerciaux", "remises", "marges"];
    if !ordre.is_empty() && classements.contains(&analyse.as_str()) {
        options.insert("ordre".into(), json!("moins"));
    }
    Ok(Ok((analyse, options)))
}

/// L'opération citée par son nom, ou la seule qui porte sur les articles cités. Plusieurs : l'utilisateur choisit.
enum ChoixOperation {
    Options(Opts),
    Question(Reponse),
}

fn choisir_operation(base: &Base, d: &Demande, cible: &Filtre, question: &str) -> R<Option<ChoixOperation>> {
    let visees = if d.operation.is_empty() {
        suivi::operations_visees(base, cible)?
    } else {
        suivi::liste_operations(base)?.into_iter().filter(|o| d.operation.contains(&o.libelle)).collect()
    };
    if visees.is_empty() {
        return Ok(None); // l'outil dit qu'aucune opération n'est enregistrée
    }
    let options = |o: &suivi::Operation| Opts::from_iter([("operation".to_string(), json!(o.id)), ("nom_operation".to_string(), json!(o.libelle))]);
    if visees.len() == 1 {
        return Ok(Some(ChoixOperation::Options(options(&visees[0]))));
    }
    let propositions = visees
        .iter()
        .take(8)
        .map(|o| {
            let libelle = format!("{} ({})", decrire("bilan_operations", cible, &options(o)), analyses::periode_courte(o.debut, o.fin));
            (libelle, "bilan_operations".to_string(), cible.clone(), options(o))
        })
        .collect();
    Ok(Some(ChoixOperation::Question(Reponse {
        texte: "Plusieurs opérations sont enregistrées. Laquelle ?".into(), question: question.into(), propositions, ..Default::default()
    })))
}

/// Pose une précision : remplace celle du même mot, ou l'ajoute à la fin.
pub fn poser(precisions: &mut Precisions, mot: &str, valeur: (String, Vec<String>)) {
    match precisions.iter_mut().find(|(m, _)| m == mot) {
        Some(p) => p.1 = valeur,
        None => precisions.push((mot.to_string(), valeur)),
    }
}

fn avec_precision(precisions: &Precisions, mot: &str, valeur: (String, Vec<String>)) -> Precisions {
    let mut p = precisions.clone();
    poser(&mut p, mot, valeur);
    p
}

/// « Et ses remises ? » : reprend le client de la réponse précédente. Renvoie une question s'il y a un doute.
fn resoudre_renvoi(d: &mut Demande, question: &str, filtre: &Filtre, precedente: Option<&Reponse>, immediate: bool,
                   precisions: &mut Precisions, connus: &[String]) -> Option<Reponse> {
    if let Some((_, (_, clients))) = precisions.iter().find(|(m, _)| m == RENVOI) {
        d.client = clients.clone();
        return None;
    }
    let mut clients: Vec<String> = precedente.and_then(|p| p.filtre.as_ref()).map(|f| f.client.clone()).unwrap_or_default();
    if clients.is_empty() {
        clients = filtre.client.clone();
    }
    if d.renvoi == "sûr" && immediate && !clients.is_empty() && (clients.len() == 1 || d.pluriel) {
        d.client = clients.clone();
        poser(precisions, RENVOI, ("client".into(), clients)); // gardé si un autre mot de la question demande un choix
        return None;
    }
    if d.renvoi == "doute" && clients.is_empty() {
        return None; // aucun client en vue : le mot désigne ce que cite la question
    }
    if clients.is_empty() {
        if let Some(t) = precedente.and_then(|p| p.resultat.as_ref()).and_then(|r| r.tableau.as_ref()).filter(|t| t.a("Client")) {
            for c in t.valeurs("Client").filter_map(Value::as_str) {
                if connus.iter().any(|n| n == c) && !clients.iter().any(|x| x == c) {
                    clients.push(c.to_string());
                }
            }
        }
    }
    let mut choix: Vec<(String, Precisions)> =
        clients.iter().take(6).map(|c| (c.clone(), avec_precision(precisions, RENVOI, ("client".into(), vec![c.clone()])))).collect();
    if d.renvoi == "doute" {
        choix.push(("Tous les clients".into(), avec_precision(precisions, RENVOI, ("client".into(), vec![]))));
    }
    let suite = if choix.is_empty() { " Citez son nom dans la question." } else { " Choisissez, ou citez son nom dans la question." };
    Some(Reponse { texte: format!("De quel client parlez-vous ?{suite}"), question: question.into(), choix, ..Default::default() })
}

/// Où l'assistant regarde : la base, le jour du calendrier, et l'écran (filtre et réponse précédente).
pub struct Contexte<'a> {
    pub base: &'a Base,
    /// Jour du calendrier : « hier », visites et objectifs. Les ventes, elles, s'arrêtent à la dernière date de la base.
    pub aujourdhui: NaiveDate,
    pub filtre: &'a Filtre,
    pub precedente: Option<&'a Reponse>,
    /// `precedente` est le dernier message. Sinon, une question restée sans réponse a pu citer un autre client.
    pub immediate: bool,
}

/// Répond à une question. `precisions` : choix de l'utilisateur quand un nom était ambigu.
/// `traduire` : le modèle, appelé seulement si les règles doutent.
pub fn repondre(c: &Contexte, question: &str, precisions: &Precisions, traduire: &mut Traduire) -> R<Reponse> {
    let mut precisions = precisions.clone();
    let noms = noms_connus(c.base)?;
    let ref_ = c.base.bornes()?.1;
    let mut d = comprendre(question, ref_, c.aujourdhui, &noms, &precisions);
    if let Some(mot) = &d.impossible {
        return Ok(Reponse::texte(format!(
            "Je ne peux pas répondre : « {mot} » demande une information ou un calcul que je n'ai pas. \
             Votre base contient, pour chaque ligne de commande : le client, la ville, le produit, la famille, la quantité, \
             la remise, le montant HT et les dates de commande, de livraison et de facture. S'y ajoutent les fiches des clients \
             et leurs concurrents, le catalogue avec les coûts et les prix plancher, les factures non réglées, les visites, \
             les opérations commerciales et les objectifs."), question, "refus"));
    }
    if d.periodes.iter().any(|(debut, _)| *debut > c.aujourdhui.max(ref_)) {
        return Ok(Reponse::texte("Cette période est à venir. Je ne fais pas de prévision.", question, "refus"));
    }
    if !d.renvoi.is_empty() {
        if let Some(r) = resoudre_renvoi(&mut d, question, c.filtre, c.precedente, c.immediate, &mut precisions, &noms["client"]) {
            return Ok(Reponse { chemin: "précision".into(), ..r });
        }
    }
    if let Some((mot, possibles)) = &d.ambigu {
        let choix = possibles.iter().map(|(libelle, valeur)| (libelle.clone(), avec_precision(&precisions, mot, valeur.clone()))).collect();
        return Ok(Reponse { choix, ..Reponse::texte(format!("« {mot} » peut désigner plusieurs choses. Laquelle ?"), question, "précision") });
    }
    if d.inconnus.is_empty() && !d.cible() && d.reste.split_whitespace().all(|m| POLITESSE.contains(&m)) {
        return Ok(Reponse::texte(AIDE, question, "aide"));
    }

    // Seulement un nom ou une période : suite de la question précédente, sinon chiffre d'affaires.
    let interroge = d.reste.split_whitespace().any(|m| matches!(m, "quoi" | "comment" | "quand" | "que" | "qu" | "qui"));
    if d.cible() && d.inconnus.is_empty() && !interroge && d.periodes.len() < 2 && sujets(&d).is_empty() && actions(&d).is_empty() {
        let (mut nom, mut options) = ("chiffre_affaires".to_string(), Opts::new());
        if let Some(p) = c.precedente.filter(|p| p.outil.as_deref().is_some_and(|o| o != "comparer")) {
            let o = p.outil.clone().unwrap_or_default();
            if d.client.is_empty() || !(LISTES_DE_CLIENTS.contains(&o.as_str()) || o == "fiche_produit" || o == "prospects") {
                options = p.options.iter().filter(|(k, _)| !matches!(k.as_str(), "periodes" | "entiere")).map(|(k, v)| (k.clone(), v.clone())).collect();
                if o == "suivi_objectifs" {
                    options.retain(|k, _| !matches!(k.as_str(), "sur" | "portee"));
                    if let Some(sur) = elements_cites(&d) {
                        options.insert("sur".into(), sur);
                    }
                }
                nom = o;
            }
        }
        if !d.periodes.is_empty() {
            options.insert("explicite".into(), json!(true));
        }
        let base_filtre = c.precedente.and_then(|p| p.filtre.as_ref()).unwrap_or(c.filtre);
        let r = lancer(c.base, &nom, &appliquer(base_filtre, &d), &options, question, c.aujourdhui)?;
        return Ok(Reponse { chemin: "règles".into(), ..r });
    }

    let cible = appliquer(c.filtre, &d);
    let mut possibles = outils_possibles(&d);
    if possibles.len() == 1 && possibles[0].0 == "bilan_operations" && d.inconnus.is_empty() {
        match choisir_operation(c.base, &d, &cible, question)? {
            Some(ChoixOperation::Question(r)) => return Ok(Reponse { chemin: "précision".into(), ..r }),
            Some(ChoixOperation::Options(o)) => possibles = vec![("bilan_operations".into(), o)],
            None => {}
        }
    }
    let propositions: Vec<Proposition> =
        possibles.iter().map(|(o, opt)| (decrire(o, &cible, opt), o.clone(), cible.clone(), opt.clone())).collect();
    if !possibles.is_empty() && d.inconnus.is_empty() {
        if possibles.len() == 1 {
            let r = lancer(c.base, &possibles[0].0, &cible, &possibles[0].1, question, c.aujourdhui)?;
            return Ok(Reponse { chemin: "règles".into(), ..r });
        }
        return Ok(Reponse { propositions, ..Reponse::texte("Plusieurs analyses répondent à cette question. Laquelle voulez-vous ?", question, "précision") });
    }

    // Les règles doutent : le modèle traduit la question, Rust contrôle sa traduction, l'utilisateur confirme.
    let mots = d.inconnus.iter().map(|m| format!("« {m} »")).collect::<Vec<_>>().join(", ");
    let depart = Instant::now();
    let mut chemin = "modèle";
    let mut fiche = None;
    let lue = match traduire(question).and_then(|f| {
        let lue = demande_traduite(&d, &f, ref_, c.aujourdhui);
        fiche = Some(f);
        lue
    }) {
        Ok(l) => l,
        Err(e) => {
            if possibles.is_empty() {
                return Err(Erreur::Indisponible(e));
            }
            chemin = "indisponible";
            Err(format!("Je n'ai pas compris {mots}."))
        }
    };
    let duree = Some((depart.elapsed().as_secs_f64() * 100.0).round() / 100.0);
    let journal = Reponse { question: question.into(), chemin: chemin.into(), fiche, duree, ..Default::default() };
    match lue {
        Ok((nom, options)) => {
            let calcul = decrire(&nom, &cible, &options);
            Ok(Reponse {
                texte: format!("J'ai compris : **{calcul}**.\n\nC'est bien ça ? Sinon, reformulez votre question."), source: calcul,
                traduite: true, propositions: vec![("Oui, lancer ce calcul".into(), nom, cible, options)], ..journal
            })
        }
        Err(raison) => {
            let texte = format!("{raison} Je ne donne donc pas de chiffre.");
            if possibles.is_empty() || d.inconnus.iter().any(|m| m == "sans") {
                return Ok(Reponse { texte, ..journal });
            }
            Ok(Reponse { texte: format!("{texte} Voulez-vous cette analyse, **sans tenir compte de {mots}** ?"), propositions, ..journal })
        }
    }
}
