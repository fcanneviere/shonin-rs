//! Compétences du commercial (`competences.py` de la maquette) : segments, risque, préparation, ciblage, remises à revoir.

use std::collections::{BTreeMap, BTreeSet};

use base::tableau::{nombre, reel, somme_exacte};
use base::{Base, Filtre, Tableau, ToSql, euros, il_y_a_un_an, jour, nb, pourcent, taux};
use chrono::{Duration, NaiveDate};
use serde_json::Value;

use crate::analyses::{aucune_vente, encours, infos_client, liste_clients, livraisons_connues, produits_a_proposer, date_de, douze_mois, periode, sans_markdown, texte_de};
use crate::{Options, R, Resultat};

/// Jours depuis la dernière commande : récent, moyen, ancien au-delà.
pub const RECENCE: (i64, i64) = (30, 90);
/// Jours depuis la première commande, au plus, pour un nouveau client.
pub const NOUVEAU: i64 = 90;

/// Segments, dans l'ordre d'affichage : qui ils sont, et ce qu'il faut faire.
pub const SEGMENTS: [(&str, &str, &str); 7] = [
    ("Piliers", "parmi les plus gros, et commandent encore", "les garder : visite régulière, écoute, pas de remise sans contrepartie"),
    ("À reconquérir", "gros ou moyens, sans commande depuis plus de 3 mois", "les visiter en priorité et demander ce qui a changé"),
    ("Réguliers", "commandent souvent sans être les plus gros", "proposer une gamme en plus"),
    ("Nouveaux", "première commande depuis moins de 90 jours", "vérifier que tout s'est bien passé et installer un rythme"),
    ("Occasionnels", "commandent peu souvent, pour de petits montants", "les grouper sur une tournée, ou les appeler"),
    ("À surveiller", "petits clients sans commande depuis plus de 3 mois", "un appel suffit"),
    ("Perdus", "aucune commande depuis un an", "relancer seulement si le potentiel le justifie"),
];

/// Un client classé : récence, fréquence et montant.
#[derive(Debug, Clone)]
pub struct Segment {
    pub client: String,
    pub premiere: NaiveDate,
    pub derniere: NaiveDate,
    pub commandes: i64,
    pub ca: f64,
    pub silence: i64,
    pub r: i64,
    pub f: Option<i64>,
    pub m: Option<i64>,
    pub segment: &'static str,
}

/// Rang en part (méthode « average » de pandas) : rang moyen des ex aequo, divisé par le nombre de valeurs.
fn rangs_en_part(valeurs: &[f64]) -> Vec<f64> {
    let n = valeurs.len() as f64;
    valeurs.iter().map(|v| {
        let plus_petits = valeurs.iter().filter(|x| *x < v).count() as f64;
        let egaux = valeurs.iter().filter(|x| *x == v).count() as f64;
        (plus_petits + (egaux + 1.0) / 2.0) / n
    }).collect()
}

/// Note de 1 à 3 : le tiers le plus bas, le tiers du milieu, le tiers le plus haut.
fn note(part: f64) -> i64 {
    1 + (part > 1.0 / 3.0) as i64 + (part > 2.0 / 3.0) as i64
}

/// Récence, fréquence et montant (RFM) de chaque client qui a commandé, et son segment.
///
/// Récence : jours depuis la dernière commande, facturée ou non. Fréquence : commandes passées sur 12 mois.
/// Montant : CA facturé sur 12 mois. Les filtres de client, de ville et de groupement s'appliquent ;
/// ceux de produit et de période, non : un segment vaut pour tout le client.
pub fn segments(base: &Base, f: &Filtre) -> R<Vec<Segment>> {
    let (an, fin) = (douze_mois(base)?, base.bornes()?.1);
    let sans_articles = Filtre { famille: vec![], produit: vec![], ..f.clone() };
    let (ou, v) = sans_articles.sql(false);
    let mut valeurs: Vec<Box<dyn ToSql>> = vec![Box::new(an.debut), Box::new(an.fin)];
    valeurs.extend(v);
    let t = base.requete(&format!(
        "SELECT client, min(date_vente), max(date_vente), count(DISTINCT commande) FILTER (date_vente BETWEEN ? AND ?)
         FROM commandes WHERE {ou} AND montant > 0 GROUP BY 1"), &valeurs)?;
    let mut valeurs = sans_articles.sql(false).1;
    valeurs.push(Box::new(an.debut));
    valeurs.push(Box::new(an.fin));
    let ca: BTreeMap<String, f64> = base.requete(&format!(
        "SELECT client, sum(montant)::DOUBLE FROM ventes WHERE {ou} AND date_vente BETWEEN ? AND ? GROUP BY 1"), &valeurs)?
        .lignes.iter().map(|l| (l[0].as_str().unwrap_or("").to_string(), l[1].as_f64().unwrap_or(0.0))).collect();
    let date = |v: &Value| NaiveDate::parse_from_str(v.as_str().unwrap_or(""), "%Y-%m-%d").unwrap_or(fin);
    let mut d: Vec<Segment> = t.lignes.iter().map(|l| {
        let client = l[0].as_str().unwrap_or("").to_string();
        let derniere = date(&l[2]);
        let silence = (fin - derniere).num_days();
        Segment {
            ca: ca.get(&client).copied().unwrap_or(0.0),
            client, premiere: date(&l[1]), derniere, commandes: l[3].as_i64().unwrap_or(0), silence,
            r: if silence <= RECENCE.0 { 3 } else if silence <= RECENCE.1 { 2 } else { 1 },
            f: None, m: None, segment: "",
        }
    }).collect();
    let actifs: Vec<usize> = (0..d.len()).filter(|&i| d[i].silence <= 365).collect();
    let parts_f = rangs_en_part(&actifs.iter().map(|&i| d[i].commandes as f64).collect::<Vec<_>>());
    let parts_m = rangs_en_part(&actifs.iter().map(|&i| d[i].ca).collect::<Vec<_>>());
    for (k, &i) in actifs.iter().enumerate() {
        d[i].f = Some(note(parts_f[k]));
        d[i].m = Some(note(parts_m[k]));
    }
    for s in &mut d {
        s.segment = if s.silence > 365 {
            "Perdus"
        } else if (fin - s.premiere).num_days() < NOUVEAU {
            "Nouveaux"
        } else if s.m == Some(3) && s.r >= 2 {
            "Piliers"
        } else if s.m.is_some_and(|m| m >= 2) && s.r == 1 {
            "À reconquérir"
        } else if s.f.is_some_and(|f| f >= 2) && s.r >= 2 {
            "Réguliers"
        } else if s.r == 1 {
            "À surveiller"
        } else {
            "Occasionnels"
        };
    }
    let rang = |s: &str| SEGMENTS.iter().position(|x| x.0 == s).unwrap_or(0);
    d.sort_by(|a, b| rang(a.segment).cmp(&rang(b.segment)).then(b.ca.total_cmp(&a.ca)).then(a.client.cmp(&b.client)));
    Ok(d)
}

pub fn segments_clients(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let titre = format!("Segments de clients{}", f.perimetre());
    let d = segments(base, f)?;
    if d.is_empty() {
        return Ok(Resultat::texte(titre, "Aucune commande pour ces clients."));
    }
    let fin = base.bornes()?.1;
    let total = somme_exacte(d.iter().map(|s| s.ca));
    let mut lignes = Vec::new();
    for (nom, qui, quoi) in SEGMENTS {
        let membres: Vec<&Segment> = d.iter().filter(|s| s.segment == nom).collect();
        if membres.is_empty() {
            continue;
        }
        let ca = somme_exacte(membres.iter().map(|s| s.ca));
        let part = if total > 0.0 && nom != "Perdus" { format!(", {} du CA", taux(ca / total * 100.0)) } else { String::new() };
        lignes.push(format!("- **{nom}** ({}{part}) : {qui}. À faire : {quoi}.", membres.len()));
    }
    let mut blocs = vec![
        format!("**{}** classés au {}, selon la date de leur dernière commande, leur nombre de commandes et leur CA sur 12 mois.",
                nb(d.len() as i64, "client"), jour(fin)),
        lignes.join("\n"),
    ];
    let urgents: Vec<String> = d.iter().filter(|s| s.segment == "À reconquérir").take(5)
        .map(|s| format!("{} ({} sur 12 mois, rien depuis {} jours)", sans_markdown(&s.client), euros(s.ca), s.silence)).collect();
    if !urgents.is_empty() {
        blocs.push(format!("**À visiter d'abord** : {}", urgents.join(", ")));
    }
    blocs.push(format!("Récence : commande depuis moins de {} jours, de {} jours, ou plus. Fréquence et CA : chaque client est \
                        comparé aux autres clients actifs, par tiers.", RECENCE.0, RECENCE.1));
    let mut t = Tableau::new(&["Client", "Segment", "À faire", "Dernière commande", "Jours sans commande", "Commandes sur 12 mois",
                               "CA 12 mois", "Note récence", "Note fréquence", "Note montant"]);
    let a_faire = |s: &str| SEGMENTS.iter().find(|x| x.0 == s).map_or("", |x| x.2);
    t.lignes = d.iter().map(|s| vec![
        Value::String(s.client.clone()), Value::String(s.segment.into()), Value::String(a_faire(s.segment).into()),
        base::tableau::date(s.derniere), s.silence.into(), s.commandes.into(), nombre(s.ca), s.r.into(),
        s.f.map_or(Value::Null, Value::from), s.m.map_or(Value::Null, Value::from),
    ]).collect();
    t.garder(o.limite.filter(|n| *n > 0));
    Ok(Resultat::avec(titre, blocs.join("\n\n"), t, &[]))
}

// --- Rythmes d'achat et signaux de risque ------------------------------------------------

/// En dessous, pas de rythme habituel fiable pour un client.
pub const COMMANDES_MIN: i64 = 4;
/// Idem pour un produit chez un client.
pub const ACHATS_MIN: i64 = 3;
/// Silence d'au moins 2 fois le rythme habituel.
pub const RUPTURE: f64 = 2.0;
pub const RUPTURE_FORTE: f64 = 3.0;
/// % de commandes en moins sur 90 jours, par rapport aux mêmes jours un an plus tôt.
pub const BAISSE: f64 = 30.0;
pub const SILENCE_PRODUIT: f64 = 60.0;
pub const NIVEAUX: [&str; 3] = ["Élevé", "Moyen", "Faible"];
/// Points de remise au-dessus des clients comparables, au moins, pour signaler une remise.
pub const ECART_REMISE: f64 = 3.0;
/// Autres clients du même type qui achètent le produit, au moins, pour comparer.
pub const COMPARABLES_MIN: i64 = 3;

/// Rythme d'achat d'un client, ou d'un produit chez un client, sur l'année qui précède sa dernière commande.
#[derive(Debug, Clone)]
pub struct Rythme {
    pub client: String,
    pub produit: Option<String>,
    pub derniere: NaiveDate,
    pub silence: i64,
    pub rythme: Option<f64>,
    pub pause_max: Option<f64>,
    pub achats: i64,
    pub annuel: f64,
    pub recent: f64,
    pub ancien: f64,
    pub achats_anciens: i64,
    /// Quantité médiane par commande.
    pub quantite: Option<f64>,
}

/// Compte les commandes passées, facturées ou non. Les dates de `f` ne jouent pas.
pub fn rythmes(base: &Base, f: &Filtre, par_produit: bool) -> R<Vec<Rythme>> {
    let cles = if par_produit { "client, produit" } else { "client" };
    let fin = base.bornes()?.1;
    let un_an = il_y_a_un_an(fin);
    let (ou, mut v) = f.sql(false);
    for d in [fin, fin - Duration::days(90), un_an - Duration::days(90), un_an, un_an - Duration::days(90), un_an] {
        v.push(Box::new(d));
    }
    let t = base.requete(&format!(r#"
        WITH achats AS (SELECT {cles}, date_vente AS j, sum(montant)::DOUBLE AS m, sum(quantite) AS q
                        FROM commandes WHERE {ou} AND montant > 0 GROUP BY ALL),
             suite AS (SELECT *, max(j) OVER (PARTITION BY {cles}) AS derniere,
                              date_diff('day', lag(j) OVER (PARTITION BY {cles} ORDER BY j), j) AS pause FROM achats)
        SELECT {cles}, any_value(derniere) AS derniere, date_diff('day', any_value(derniere), ?::DATE) AS silence,
               median(pause) FILTER (j > derniere - INTERVAL 1 YEAR)::DOUBLE AS rythme,
               max(pause) FILTER (j > derniere - INTERVAL 1 YEAR)::DOUBLE AS pause_max,
               count(*) FILTER (j > derniere - INTERVAL 1 YEAR) AS achats,
               sum(m) FILTER (j > derniere - INTERVAL 1 YEAR) AS annuel,
               coalesce(sum(m) FILTER (j > ?::DATE), 0) AS recent,
               coalesce(sum(m) FILTER (j > ?::DATE AND j <= ?::DATE), 0) AS ancien,
               count(*) FILTER (j > ?::DATE AND j <= ?::DATE) AS achats_anciens,
               median(q) FILTER (j > derniere - INTERVAL 1 YEAR)::DOUBLE AS quantite
        FROM suite GROUP BY {cles} ORDER BY {cles}"#), &v)?;
    let d = if par_produit { 1 } else { 0 };
    Ok(t.lignes.iter().map(|l| Rythme {
        client: texte_de(&l[0]),
        produit: par_produit.then(|| texte_de(&l[1])),
        derniere: date_de(&l[1 + d]).unwrap(),
        silence: l[2 + d].as_i64().unwrap_or(0),
        rythme: l[3 + d].as_f64(),
        pause_max: l[4 + d].as_f64(),
        achats: l[5 + d].as_i64().unwrap_or(0),
        annuel: l[6 + d].as_f64().unwrap_or(0.0),
        recent: l[7 + d].as_f64().unwrap_or(0.0),
        ancien: l[8 + d].as_f64().unwrap_or(0.0),
        achats_anciens: l[9 + d].as_i64().unwrap_or(0),
        quantite: l[10 + d].as_f64(),
    }).collect())
}

/// Produits achetés régulièrement, absents des dernières commandes d'un client qui, lui, a continué à commander.
pub fn produits_abandonnes(base: &Base, f: &Filtre) -> R<Vec<Rythme>> {
    let derniere: BTreeMap<String, NaiveDate> = rythmes(base, &Filtre { famille: vec![], produit: vec![], ..f.clone() }, false)?
        .into_iter().map(|r| (r.client, r.derniere)).collect();
    let mut l: Vec<Rythme> = rythmes(base, f, true)?.into_iter().filter(|r| {
        let Some(client_derniere) = derniere.get(&r.client) else { return false };
        let absence = (*client_derniere - r.derniere).num_days() as f64;
        let (Some(rythme), Some(pause_max)) = (r.rythme, r.pause_max) else { return false };
        let seuil = (rythme * RUPTURE_FORTE).max(SILENCE_PRODUIT);
        r.achats >= ACHATS_MIN && absence >= seuil && absence > pause_max && r.silence <= 365
    }).collect();
    l.sort_by(|a, b| b.annuel.total_cmp(&a.annuel).then(a.produit.cmp(&b.produit)));
    Ok(l)
}

/// Un client à risque : niveau et signaux.
pub struct Signal {
    pub r: Rythme,
    pub niveau: &'static str,
    pub signaux: String,
    pub rupture: bool,
    pub chute: bool,
}

/// Signaux de risque des clients qui ont commandé depuis moins d'un an.
pub fn signaux(base: &Base, f: &Filtre) -> R<Vec<Signal>> {
    let (premiere, fin) = base.bornes()?;
    let couvert = premiere <= il_y_a_un_an(fin) - Duration::days(90);
    let mut abandons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for p in produits_abandonnes(base, f)? {
        abandons.entry(p.client).or_default().push(p.produit.unwrap_or_default());
    }
    let mut sortie = Vec::new();
    for r in rythmes(base, f, false)?.into_iter().filter(|r| r.silence <= 365) {
        let silence = r.silence as f64;
        // Une pause déjà vue dans l'année (congés, fermeture) n'est pas une rupture.
        let rupture = r.achats >= COMMANDES_MIN
            && r.rythme.is_some_and(|x| silence >= RUPTURE * x)
            && r.pause_max.is_some_and(|p| silence > p);
        let baisse = (couvert && r.ancien > 0.0).then(|| (r.recent - r.ancien) / r.ancien * 100.0);
        // La chute doit se voir face à l'an dernier (saison) et face au rythme de l'année (hasard d'un trimestre).
        let chute = baisse.is_some_and(|b| r.achats_anciens >= COMMANDES_MIN && b <= -BAISSE && r.recent <= r.annuel / 4.0 * (1.0 - BAISSE / 100.0));
        let perdus = abandons.get(&r.client).cloned().unwrap_or_default();
        let mut s = Vec::new();
        if rupture {
            s.push(format!("{} jours sans commande, rythme habituel {:.0} jours", r.silence, r.rythme.unwrap()));
        }
        if chute {
            s.push(format!("commandes à {} sur 90 jours", pourcent(baisse.unwrap())));
        }
        if !perdus.is_empty() {
            s.push(format!("{} ({}{})", nb(perdus.len() as i64, "produit abandonné"), perdus.iter().take(3).cloned().collect::<Vec<_>>().join(", "),
                           if perdus.len() > 3 { "…" } else { "" }));
        }
        let fort = rupture && (chute || r.rythme.is_some_and(|x| silence >= RUPTURE_FORTE * x));
        let niveau = if fort { NIVEAUX[0] } else if rupture || chute { NIVEAUX[1] } else if !perdus.is_empty() { NIVEAUX[2] } else { continue };
        sortie.push(Signal { r, niveau, signaux: s.join(" ; "), rupture, chute });
    }
    Ok(sortie)
}

pub fn clients_a_risque(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let fin = base.bornes()?.1;
    let titre = format!("Clients à risque{}", f.perimetre());
    let regles = format!("Un client est à risque s'il n'a pas commandé depuis au moins {RUPTURE:.0} fois son rythme habituel et plus longtemps que \
        toutes ses pauses de l'année, ou si ses commandes sur 90 jours baissent d'au moins {BAISSE:.0} %, à la fois sur un an et face à son rythme \
        de l'année. Le risque est faible s'il a seulement cessé de prendre un produit régulier. Les clients sans commande depuis plus d'un an ne \
        sont pas repris.");
    let mut d = signaux(base, f)?;
    if d.is_empty() {
        return Ok(Resultat::texte(titre, format!("Aucun signal de risque au {}. {regles}", jour(fin))));
    }
    let rang = |s: &Signal| NIVEAUX.iter().position(|n| *n == s.niveau).unwrap();
    d.sort_by(|a, b| rang(a).cmp(&rang(b)).then(b.r.annuel.total_cmp(&a.r.annuel)).then(a.r.client.cmp(&b.r.client)));
    let menace: Vec<&Signal> = d.iter().filter(|s| rang(s) < 2).collect();
    let mut blocs = vec![if menace.is_empty() {
        format!("Aucun client à risque au {}.", jour(fin))
    } else {
        format!("**{} à risque** au {}, dont {} en risque élevé. Commandes en jeu : **{}** par an.", nb(menace.len() as i64, "client"), jour(fin),
                menace.iter().filter(|s| rang(s) == 0).count(), euros(somme_exacte(menace.iter().map(|s| s.r.annuel))))
    }];
    if d.len() > menace.len() {
        blocs[0] += &format!(" Et {} en risque faible, pour un produit abandonné.", nb((d.len() - menace.len()) as i64, "client"));
    }
    let n = o.limite.filter(|n| *n > 0).unwrap_or(5).min(5);
    blocs.push(format!("**À traiter d'abord**\n\n{}", d.iter().take(n).map(|s| format!("- **{}** ({}, {} par an) : {}",
        sans_markdown(&s.r.client), s.niveau.to_lowercase(), euros(s.r.annuel), sans_markdown(&s.signaux))).collect::<Vec<_>>().join("\n")));
    blocs.push(regles);
    let mut t = Tableau::new(&["Client", "Risque", "Signaux", "CA annuel en jeu", "Dernière commande", "Jours sans commande", "Rythme habituel (jours)"]);
    t.lignes = d.iter().map(|s| vec![
        Value::String(s.r.client.clone()), Value::String(s.niveau.into()), Value::String(s.signaux.clone()), nombre(s.r.annuel),
        base::tableau::date(s.r.derniere), s.r.silence.into(), s.r.rythme.map_or(Value::Null, nombre),
    ]).collect();
    t.garder(o.limite.filter(|n| *n > 0));
    Ok(Resultat::avec(titre, blocs.join("\n\n"), t, &["barres", "Client", "CA annuel en jeu"]))
}

// --- Remises comparées --------------------------------------------------------------------

/// Arrondi comme numpy : au pair, à `n` décimales.
fn arrondi(x: f64, n: i32) -> f64 {
    let p = 10f64.powi(n);
    (x * p).round_ties_even() / p
}

#[derive(Debug, Clone)]
pub struct RemiseComparee {
    pub client: String,
    pub produit: String,
    pub genre: String,
    pub groupement: Value,
    pub brut: f64,
    pub net: f64,
    pub vise: bool,
    pub marge: Option<f64>,
    pub brut_autres: f64,
    pub net_autres: f64,
    pub autres: i64,
    pub remise: f64,
    pub reference: Option<f64>,
    pub ecart: Option<f64>,
    pub en_trop: Option<f64>,
}

/// Par client et produit, sur la période de `f` : sa remise, et celle des autres clients du même type sur ce produit
/// (de tous les autres clients si son type n'est pas renseigné). Les filtres de client, de ville et de groupement
/// choisissent les clients examinés, pas ceux qui servent de comparaison.
pub fn remises_comparees(base: &Base, f: &Filtre) -> R<Vec<RemiseComparee>> {
    let mut g = Filtre::periode(f.debut, f.fin);
    g.client = f.client.clone();
    g.ville = f.ville.clone();
    g.groupement = f.groupement.clone();
    g.commercial = f.commercial.clone();
    let (vises, mut v) = g.sql(false);
    let mut h = Filtre::periode(f.debut, f.fin);
    h.famille = f.famille.clone();
    h.produit = f.produit.clone();
    let (ou, v2) = h.sql(true);
    v.extend(v2);
    let t = base.requete(&format!(r#"
        WITH l AS (SELECT client, produit, groupement, montant_brut, montant, cout_revient, {vises} AS vise
                   FROM ventes WHERE {ou} AND montant_brut IS NOT NULL)
        SELECT l.client, l.produit, coalesce(any_value(nullif(trim(t.type), '')), '') AS genre, any_value(l.groupement) AS groupement,
               sum(l.montant_brut)::DOUBLE AS brut, sum(l.montant)::DOUBLE AS net, bool_or(l.vise) AS vise,
               (sum(l.montant) FILTER (l.cout_revient IS NOT NULL)::DOUBLE - sum(l.cout_revient))
                 / nullif(sum(l.montant) FILTER (l.cout_revient IS NOT NULL), 0)::DOUBLE * 100 AS marge
        FROM l LEFT JOIN (SELECT nom, type FROM clients) t ON t.nom = l.client
        GROUP BY 1, 2 HAVING sum(l.montant_brut) > 0 ORDER BY 1, 2"#), &v)?;
    let mut d: Vec<RemiseComparee> = t.lignes.iter().map(|l| RemiseComparee {
        client: texte_de(&l[0]), produit: texte_de(&l[1]), genre: texte_de(&l[2]), groupement: l[3].clone(),
        brut: l[4].as_f64().unwrap_or(0.0), net: l[5].as_f64().unwrap_or(0.0), vise: l[6].as_bool().unwrap_or(false), marge: l[7].as_f64(),
        brut_autres: 0.0, net_autres: 0.0, autres: 0, remise: 0.0, reference: None, ecart: None, en_trop: None,
    }).collect();
    // Sommes par produit et type, et par produit.
    let mut meme: BTreeMap<(String, String), (Vec<f64>, Vec<f64>, i64)> = BTreeMap::new();
    let mut tous: BTreeMap<String, (Vec<f64>, Vec<f64>, i64)> = BTreeMap::new();
    for x in &d {
        let m = meme.entry((x.produit.clone(), x.genre.clone())).or_default();
        m.0.push(x.brut);
        m.1.push(x.net);
        m.2 += 1;
        let a = tous.entry(x.produit.clone()).or_default();
        a.0.push(x.brut);
        a.1.push(x.net);
        a.2 += 1;
    }
    for x in &mut d {
        let (b, n, c) = if x.genre.is_empty() { &tous[&x.produit] } else { &meme[&(x.produit.clone(), x.genre.clone())] };
        x.brut_autres = somme_exacte(b.iter().copied()) - x.brut;
        x.net_autres = somme_exacte(n.iter().copied()) - x.net;
        x.autres = c - 1;
        x.remise = (1.0 - x.net / x.brut) * 100.0;
        x.reference = (x.brut_autres > 0.0).then(|| (1.0 - x.net_autres / x.brut_autres) * 100.0);
        x.ecart = x.reference.map(|r| arrondi(x.remise - r, 2));
        // Ce que le client aurait payé en plus avec la remise des autres.
        x.en_trop = x.reference.map(|r| x.brut * (x.remise - r) / 100.0);
    }
    Ok(d)
}

fn fois(x: f64) -> String {
    format!("{x:.1} fois").replace('.', ",")
}

/// Remises nettement plus fortes que celles des clients comparables, sur le même produit et la même période.
pub fn remises_a_revoir(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let titre = format!("Remises à revoir{}", f.perimetre());
    let k = base.indicateurs(f)?;
    if k.lignes == 0 {
        return Ok(Resultat::texte(titre, aucune_vente(base, f)?));
    }
    if k.remise.is_none() {
        return Ok(Resultat::texte(titre, "Les remises ne sont pas renseignées dans votre fichier. \
            Importez la colonne « Remise % », ou le prix unitaire avant remise avec la quantité."));
    }
    let regles = format!("Chaque remise est comparée, produit par produit et {}, à celle des autres clients du même type, ou de tous les autres \
        clients si le type n'est pas renseigné dans la fiche. Il faut au moins {COMPARABLES_MIN} autres clients qui achètent le produit. Sont retenues \
        les remises plus fortes d'au moins {ECART_REMISE:.0} points. La remise en trop est ce que le client aurait payé en plus avec la remise des autres. \
        Un écart peut être voulu : gros volumes (comparez les achats au tarif), conditions d'un groupement, geste commercial. Sans l'une de ces \
        raisons, une remise maintenue demande une contrepartie : plus de volume, une gamme en plus, un engagement.", periode(f));
    let d: Vec<RemiseComparee> = remises_comparees(base, f)?.into_iter()
        .filter(|x| x.vise && x.autres >= COMPARABLES_MIN && x.reference.is_some()).collect();
    if d.is_empty() {
        return Ok(Resultat::texte(titre, format!("Pas assez de clients comparables {} pour juger les remises. {regles}", periode(f))));
    }
    let distincts = |l: &[RemiseComparee], c: fn(&RemiseComparee) -> &str| l.iter().map(c).collect::<std::collections::BTreeSet<_>>().len() as i64;
    let compares = format!("{} comparés chez {}", nb(distincts(&d, |x| &x.produit), "produit"), nb(distincts(&d, |x| &x.client), "client"));
    let d: Vec<RemiseComparee> = d.into_iter().filter(|x| x.ecart.is_some_and(|e| e >= ECART_REMISE)).collect();
    if d.is_empty() {
        return Ok(Resultat::texte(titre, format!("Aucune remise au-dessus de celles des clients comparables {} ({compares}). {regles}", periode(f))));
    }
    let mut par_client: BTreeMap<&str, (Vec<f64>, i64)> = BTreeMap::new();
    for x in &d {
        let e = par_client.entry(x.client.as_str()).or_default();
        e.0.push(x.en_trop.unwrap_or(0.0));
        e.1 += 1;
    }
    let mut clients: Vec<(String, f64, i64)> = par_client.into_iter().map(|(c, (m, n))| (c.to_string(), somme_exacte(m.into_iter()), n)).collect();
    clients.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    if let Some(n) = o.limite.filter(|n| *n > 0) {
        clients.truncate(n);
    }
    let rang = |c: &str| clients.iter().position(|x| x.0 == c);
    let mut d: Vec<RemiseComparee> = d.into_iter().filter(|x| rang(&x.client).is_some()).collect();
    d.sort_by(|a, b| rang(&a.client).cmp(&rang(&b.client)).then(b.en_trop.unwrap_or(0.0).total_cmp(&a.en_trop.unwrap_or(0.0)))
        .then(a.produit.cmp(&b.produit)));
    let n = clients.len();
    let mut blocs = vec![format!("**{}** {} des remises au-dessus de celles des clients comparables {}, pour **{}** de remise en trop ({compares}).",
                                 nb(n as i64, "client"), if n > 1 { "ont" } else { "a" }, periode(f),
                                 euros(somme_exacte(clients.iter().map(|c| c.1))))];
    let lignes: Vec<String> = clients.iter().take(5).map(|(c, en_trop, produits)| {
        let pire = d.iter().find(|x| &x.client == c).unwrap();
        let autres = if *produits > 1 { format!(", et {}", nb(produits - 1, "autre produit")) } else { String::new() };
        let volume = pire.brut / (pire.brut_autres / pire.autres as f64);
        format!("- **{}** : {} en trop, surtout sur {} ({} contre {}, pour des achats à {} la moyenne des comparables){autres}",
                sans_markdown(c), euros(*en_trop), sans_markdown(&pire.produit), taux(pire.remise), taux(pire.reference.unwrap()), fois(volume))
    }).collect();
    blocs.push(format!("**À regarder d'abord**\n\n{}", lignes.join("\n")));
    blocs.push(regles);
    let mut t = Tableau::new(&["Client", "Produit", "Remise %", "Remise des comparables %", "Points de remise en plus", "Remise en trop",
                               "Comparé à", "Achats au tarif", "Achats au tarif des comparables, en moyenne", "Marge restante %", "Groupement"]);
    t.lignes = d.iter().map(|x| vec![
        Value::String(x.client.clone()), Value::String(x.produit.clone()), nombre(x.remise), x.reference.map_or(Value::Null, nombre),
        x.ecart.map_or(Value::Null, |e| nombre(arrondi(e, 1))), x.en_trop.map_or(Value::Null, nombre),
        Value::String(format!("{} : {}", if x.genre.is_empty() { "tous les clients" } else { &x.genre }, nb(x.autres, "autre client"))),
        nombre(x.brut), nombre(x.brut_autres / x.autres as f64), x.marge.map_or(Value::Null, nombre), x.groupement.clone(),
    ]).collect();
    if t.tout_vide("Marge restante %") {
        t.retirer("Marge restante %");
    }
    Ok(Resultat::avec(titre, blocs.join("\n\n"), t, &[]))
}

// --- Clients à cibler ---------------------------------------------------------------------

/// Clients aux habitudes les plus proches, pour estimer ce qu'un client pourrait acheter.
pub const VOISINS: usize = 10;
/// Jours sans l'article, au moins, pour parler de reconquête.
pub const ARRET_PRODUIT: f64 = 90.0;

/// Repères d'un client actif sur 12 mois.
struct Repere {
    actuel: f64,
    repere: f64,
    voisins: usize,
    acheteurs: usize,
}

/// Par client actif sur 12 mois : ses achats des articles visés, et ceux que ses voisins laissent attendre.
///
/// Voisins : les clients dont les autres achats se ressemblent le plus (produits communs / produits achetés par l'un ou l'autre).
/// Repère : la part que ces articles prennent dans les achats des voisins, appliquée aux achats du client.
fn reperes(base: &Base, f: &Filtre) -> R<Vec<(String, Repere)>> {
    let an = douze_mois(base)?;
    let mut g = Filtre::periode(an.debut, an.fin);
    g.famille = f.famille.clone();
    g.produit = f.produit.clone();
    let (ou, mut v) = g.sql(false);
    v.push(Box::new(an.debut));
    v.push(Box::new(an.fin));
    let t = base.requete(&format!("SELECT client, produit, sum(montant)::DOUBLE AS ca, bool_or({ou}) AS vise FROM commandes
                                   WHERE date_vente BETWEEN ? AND ? AND montant > 0 GROUP BY 1, 2"), &v)?;
    // Par client, dans l'ordre des noms : CA total, CA des articles visés, autres produits achetés.
    let mut clients: BTreeMap<String, (Vec<f64>, Vec<f64>, std::collections::BTreeSet<String>)> = BTreeMap::new();
    for l in &t.lignes {
        let c = clients.entry(texte_de(&l[0])).or_default();
        let ca = l[2].as_f64().unwrap_or(0.0);
        c.0.push(ca);
        if l[3].as_bool().unwrap_or(false) {
            c.1.push(ca);
        } else {
            c.2.insert(texte_de(&l[1]));
        }
    }
    let liste: Vec<(String, f64, f64, std::collections::BTreeSet<String>)> = clients.into_iter()
        .map(|(c, (tout, vise, autres))| (c, somme_exacte(tout.into_iter()), somme_exacte(vise.into_iter()), autres)).collect();
    let part: Vec<f64> = liste.iter().map(|(_, total, actuel, _)| actuel / total).collect();
    let n = liste.len();
    let mut sortie = Vec::with_capacity(n);
    for i in 0..n {
        let proximite: Vec<f64> = (0..n).map(|j| {
            if i == j {
                return 0.0;
            }
            let communs = liste[i].3.intersection(&liste[j].3).count() as f64;
            let union = (liste[i].3.len() + liste[j].3.len()) as f64 - communs;
            if union > 0.0 { communs / union } else { 0.0 }
        }).collect();
        let mut ordre: Vec<usize> = (0..n).collect();
        ordre.sort_by(|a, b| proximite[*b].total_cmp(&proximite[*a]));
        let proches: Vec<usize> = ordre.into_iter().take(VOISINS).filter(|j| proximite[*j] > 0.0).collect();
        let poids: f64 = proches.iter().map(|j| proximite[*j]).sum();
        let repere = if proches.is_empty() { 0.0 } else {
            proches.iter().map(|j| proximite[*j] * part[*j]).sum::<f64>() / poids * liste[i].1
        };
        sortie.push((liste[i].0.clone(), Repere {
            actuel: liste[i].2, repere, voisins: proches.len(), acheteurs: proches.iter().filter(|j| part[**j] > 0.0).count(),
        }));
    }
    Ok(sortie)
}

/// À qui proposer un article ou une gamme : les clients chez qui il y a le plus de CA à gagner.
pub fn cibler_clients(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    if f.produit.is_empty() && f.famille.is_empty() {
        return Ok(Resultat::texte("Clients à cibler", "Sur quel produit ou quelle famille ? Citez-le, par exemple « À qui proposer l'huile d'olive ? »."));
    }
    let vises = if f.produit.is_empty() { &f.famille } else { &f.produit };
    let articles = format!("{}{}", vises.iter().take(3).cloned().collect::<Vec<_>>().join(", "), if vises.len() > 3 { "…" } else { "" });
    let titre = format!("Clients à cibler — {articles}");
    let demande = o.limite.filter(|n| *n > 0);
    let limite = demande.unwrap_or(20);
    let df = reperes(base, f)?;
    let mut g = Filtre::periode(f.debut, f.fin);
    g.famille = f.famille.clone();
    g.produit = f.produit.clone();
    let passe: BTreeMap<String, Rythme> = rythmes(base, &g, false)?.into_iter().map(|r| (r.client.clone(), r)).collect();
    if passe.is_empty() {
        return Ok(Resultat::texte(titre, "Aucun client n'a encore acheté ces produits : rien ne permet d'estimer qui ils intéresseraient."));
    }
    // Applique les filtres de client et de ville.
    let fiches = liste_clients(base, f, false)?;
    let colonne = |nom: &str| fiches.col(nom);
    let (cc, ct, cv, cn) = (colonne("Client"), colonne("Contact"), colonne("Téléphone"), colonne("Ville"));
    let fiche: BTreeMap<String, &Vec<Value>> = fiches.lignes.iter().map(|l| (texte_de(&l[cc]), l)).collect();
    let risques: BTreeMap<String, &str> = signaux(base, &Filtre::periode(f.debut, f.fin))?.into_iter().map(|s| (s.r.client, s.niveau)).collect();

    struct Ligne { client: String, profil: &'static str, gain: f64, pourquoi: String, silencieux: bool }
    let mut lignes = Vec::new();
    for (client, l) in &df {
        if !fiche.contains_key(client) {
            continue;
        }
        let voisins = format!("{} de ses {} clients voisins en achètent", l.acheteurs, l.voisins);
        let (profil, gain, pourquoi) = match passe.get(client) {
            None => ("Nouveau", l.repere, format!("N'en a jamais pris ; {voisins}")),
            Some(p) => {
                let seuil = p.rythme.map_or(ARRET_PRODUIT, |r| ARRET_PRODUIT.max(RUPTURE_FORTE * r));
                if p.silence as f64 >= seuil {
                    ("À reconquérir", l.repere.max(p.annuel), format!("En prenait pour {} par an, plus rien depuis {} jours", euros(p.annuel), p.silence))
                } else {
                    ("À développer", l.repere - l.actuel,
                     format!("En prend pour {} par an ; ses achats en laissent attendre {}", euros(l.actuel), euros(l.repere)))
                }
            }
        };
        if gain >= 1.0 {
            let silencieux = risques.get(client) == Some(&NIVEAUX[0]);
            let pourquoi = pourquoi + if silencieux { ". Attention : ne commande plus rien en ce moment" } else { "" };
            lignes.push(Ligne { client: client.clone(), profil, gain, pourquoi, silencieux });
        }
    }
    if lignes.is_empty() {
        return Ok(Resultat::texte(titre, "Aucun client à cibler : ceux de ce périmètre en achètent déjà autant que les clients aux habitudes voisines."));
    }
    lignes.sort_by(|a, b| a.silencieux.cmp(&b.silencieux).then(b.gain.total_cmp(&a.gain)).then(a.client.cmp(&b.client)));
    let trouves = lignes.len();
    lignes.truncate(limite);
    let muets = lignes.iter().filter(|l| l.silencieux).count() as i64;
    let mut blocs = vec![format!("**{}** à qui proposer {}, pour **{}** par an à gagner au mieux.", nb(lignes.len() as i64, "client"),
                                 sans_markdown(&articles), euros(somme_exacte(lignes.iter().map(|l| l.gain))))];
    if demande.is_some_and(|d| trouves < d) {
        blocs[0] += &format!(" Vous en demandez {limite} : les autres n'ont rien commandé depuis un an, ou en achètent déjà autant que leurs voisins.");
    }
    let explications = [("Nouveau", "n'en ont jamais acheté, mais des clients aux habitudes voisines en prennent"),
                        ("À reconquérir", "en achetaient et ont arrêté"), ("À développer", "en achètent moins que les clients aux habitudes voisines")];
    blocs.push(explications.iter().filter_map(|(profil, texte)| {
        let n = lignes.iter().filter(|l| l.profil == *profil).count();
        (n > 0).then(|| format!("- **{profil}** ({n}) : {texte}"))
    }).collect::<Vec<_>>().join("\n"));
    blocs.push(format!("**Les premiers à appeler**\n\n{}", lignes.iter().take(5).enumerate().map(|(n, l)|
        format!("{}. **{}** ({}) : {}", n + 1, sans_markdown(&l.client), euros(l.gain), sans_markdown(&l.pourquoi))).collect::<Vec<_>>().join("\n")));
    if muets > 0 {
        blocs.push(format!("{} en fin de liste ne {} plus rien en ce moment : l'offre peut servir à reprendre contact, mais le gain est moins sûr.",
                           nb(muets, "client"), if muets > 1 { "commandent" } else { "commande" }));
    }
    blocs.push(format!("Les clients qui en prennent déjà autant que leurs voisins sont écartés : une promotion y baisserait le prix de ventes déjà \
        acquises. Le CA à gagner est un repère tiré des {VOISINS} clients les plus proches et des achats passés, au prix actuel. \
        Il ne prévoit pas l'effet de la promotion."));
    let mut t = Tableau::new(&["Client", "Profil", "CA annuel à gagner", "Pourquoi", "Contact", "Téléphone", "Ville"]);
    t.lignes = lignes.iter().map(|l| {
        let x = fiche[&l.client];
        vec![Value::String(l.client.clone()), Value::String(l.profil.into()), nombre(l.gain), Value::String(l.pourquoi.clone()),
             x[ct].clone(), x[cv].clone(), x[cn].clone()]
    }).collect();
    Ok(Resultat::avec(titre, blocs.join("\n\n"), t, &["barres", "Client", "CA annuel à gagner"]))
}

// --- Préparer une visite ------------------------------------------------------------------

const QUESTIONS_PROSPECT: [&str; 3] = ["Quels produits achetez-vous aujourd'hui, et à qui ?", "Qu'est-ce qui vous manque chez vos fournisseurs actuels ?",
                                       "Qui décide des achats, et quand revoyez-vous vos fournisseurs ?"];
/// Selon l'étape du prospect ; sinon, les questions de découverte ci-dessus.
fn questions_etape(etape: &str) -> Option<Vec<&'static str>> {
    match etape {
        "Offre faite" => Some(vec!["Où en est votre décision sur notre offre ?", "Qui doit encore la valider, et pour quand ?",
                                   "Qu'est-ce qui vous fait encore hésiter ?"]),
        "Perdu" => Some(vec!["Qu'est-ce qui a changé depuis notre dernière proposition ?", "Êtes-vous satisfait de votre fournisseur actuel ?"]),
        _ => None,
    }
}
const QUESTIONS_CLIENT: [&str; 2] = ["Qu'est-ce qui a changé chez vous depuis notre dernière visite ?", "Y a-t-il un produit que vous achetez encore ailleurs ?"];
const QUESTION_DECIDEUR: &str = "Qui décide du choix des fournisseurs chez vous, et pouvons-nous nous rencontrer ?";

/// Questions tirées des faits, à poser avant de proposer quoi que ce soit, et rappel de la prochaine étape.
fn questions_a_poser(questions: &[String]) -> String {
    format!("**Questions à poser**, avant de proposer\n\n{}\n\n**Avant de partir :** convenir de la prochaine étape et de sa date, puis la noter \
             dans « Action à suivre ».", questions.iter().map(|q| format!("- « {q} »")).collect::<Vec<_>>().join("\n"))
}

fn champ(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(String::from)
}

/// Une question par concurrent noté dans la fiche, au plus deux.
fn questions_concurrence(rivaux: &Tableau) -> Vec<String> {
    rivaux.lignes.iter().take(2).map(|l| format!("Qu'est-ce qui vous ferait prendre {} chez nous plutôt que chez {} ?",
        champ(&l[1]).map_or("ces produits".into(), |g| format!("vos {}", sans_markdown(&g).to_lowercase())), sans_markdown(&texte_de(&l[0]))))
        .collect()
}

/// (type, remise du client, remise moyenne des autres clients du même type, CA moyen de ces autres clients), sur 12 mois.
/// Rien à moins de 3 autres clients.
fn remise_du_type(base: &Base, client: &str) -> R<Option<(String, f64, f64, f64)>> {
    let an = douze_mois(base)?;
    let Some(genre) = champ(&infos_client(base, client)?["type"]) else { return Ok(None) };
    let autres: Vec<String> = base.requete("SELECT DISTINCT nom FROM clients JOIN ventes ON client = nom WHERE type = ? AND nom <> ? \
                                            AND date_vente BETWEEN ? AND ?",
                                           &[Box::new(genre.clone()), Box::new(client.to_string()), Box::new(an.debut), Box::new(an.fin)])?
        .lignes.iter().map(|l| texte_de(&l[0])).collect();
    if autres.len() < 3 {
        return Ok(None);
    }
    let sienne = base.indicateurs(&Filtre { client: vec![client.to_string()], ..an.clone() })?.remise;
    let n = autres.len() as f64;
    let leurs = base.indicateurs(&Filtre { client: autres, ..an })?;
    Ok(match (sienne, leurs.remise) {
        (Some(s), Some(l)) => Some((genre, s, l, leurs.ca / n)),
        _ => None,
    })
}

pub fn preparer_visite(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    if f.client.len() != 1 {
        return Ok(Resultat::texte("Préparer une visite", "Pour quel client ? Citez son nom, par exemple « Prépare ma visite chez … »."));
    }
    let aujourdhui = o.aujourdhui();
    let client = f.client[0].clone();
    let mut f = Filtre::periode(f.debut, f.fin);
    f.client = vec![client.clone()];
    let i = infos_client(base, &client)?;
    let c = |k: &str| i.get(k).and_then(champ);
    let titre = format!("Préparer la visite — {client}");
    let joindre = |l: Vec<Option<String>>| l.into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
    let qui = [joindre(["contact", "fonction", "telephone"].iter().map(|k| c(k).map(|x| sans_markdown(&x))).collect()),
               joindre(vec![c("adresse").map(|x| sans_markdown(&x)),
                            Some(sans_markdown(&[c("code_postal"), c("ville")].into_iter().flatten().collect::<Vec<_>>().join(" ")))])];
    let qui = qui.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("  \n");
    let mut blocs = vec![if qui.is_empty() { "Coordonnées non renseignées.".to_string() } else { qui }];
    // Ce qui doit être réglé avant de vendre : impayés, plafond dépassé, incidents ouverts.
    let alertes = crate::suivi::alertes_client(base, &client)?;
    if !alertes.is_empty() {
        let mut bloc = format!("**À régler d'abord**\n\n{}", alertes.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n"));
        if alertes.iter().any(|x| x.starts_with("**Impayés") || x.starts_with("**Encours")) {
            bloc += &format!("\n\n{}", crate::suivi::phrase_situation(base, aujourdhui)?);
        }
        blocs.push(bloc);
    }
    let autres = base.requete("SELECT nom, fonction, role, telephone, email FROM contacts WHERE client = ? ORDER BY rang", &[Box::new(client.clone())])?;
    if !autres.est_vide() {
        blocs.push(format!("**Interlocuteurs** : {}", autres.lignes.iter().map(|l| {
            let mut x = sans_markdown(&texte_de(&l[0]));
            for v in [&l[1], &l[3]] {
                if let Some(t) = champ(v) {
                    x += &format!(", {}", sans_markdown(&t));
                }
            }
            if let Some(r) = champ(&l[2]) {
                x += &format!(" ({})", r.to_lowercase());
            }
            x
        }).collect::<Vec<_>>().join(" ; ")));
    }
    // Plusieurs interlocuteurs sont notés, mais aucun décideur : on demande qui décide.
    let sans_decideur = !autres.est_vide() && !autres.lignes.iter().any(|l| l[2].as_str() == Some("Décideur"));
    if let Some(n) = c("notes") {
        blocs.push(format!("**À savoir :** {}", sans_markdown(&n)));
    }
    let rivaux = base.requete("SELECT concurrent, gammes, atout, remarque FROM concurrence WHERE client = ? ORDER BY rang", &[Box::new(client.clone())])?;
    if !rivaux.est_vide() {
        blocs.push(format!("**Concurrence** : {}", rivaux.lignes.iter().map(|l| format!("{}{}{}", sans_markdown(&texte_de(&l[0])),
            champ(&l[1]).map_or(String::new(), |g| format!(" pour {}", sans_markdown(&g))),
            champ(&l[2]).map_or(String::new(), |a| format!(" (atout : {})", sans_markdown(&a))))).collect::<Vec<_>>().join(" ; ")));
    }
    blocs.push(crate::suivi::rappel_visite(base, &client, aujourdhui)?);
    let potentiel = i.get("potentiel").and_then(Value::as_f64).filter(|p| *p != 0.0);

    let r = rythmes(base, &f, false)?;
    let Some(r) = r.into_iter().next() else {
        let montant_offre = i.get("montant_offre").and_then(Value::as_f64).filter(|p| *p != 0.0);
        blocs.push(format!("**Aucune commande de ce client.**{}{}{}",
                           c("etape").map_or(String::new(), |e| format!(" Étape : **{}**.", sans_markdown(&e))),
                           montant_offre.map_or(String::new(), |m| format!(" Offre : **{}**.", euros(m))),
                           potentiel.map_or(String::new(), |p| format!(" Potentiel annuel estimé : **{}**.", euros(p)))));
        if let (Some(offertes), _) = crate::conditions::pour_la_visite(base, &client, false, aujourdhui)? {
            blocs.push(offertes);
        }
        let mut questions: Vec<String> = questions_etape(&c("etape").unwrap_or_default()).unwrap_or(QUESTIONS_PROSPECT.to_vec())
            .into_iter().map(String::from).collect();
        questions.extend(questions_concurrence(&rivaux));
        if sans_decideur {
            questions.push(QUESTION_DECIDEUR.into());
        }
        blocs.push(questions_a_poser(&questions));
        return Ok(Resultat::texte(titre, blocs.join("\n\n")));
    };
    let mut an = douze_mois(base)?;
    an.client = vec![client.clone()];
    let avant = base.periode_precedente(&an)?;
    let k_an = base.indicateurs(&an)?;
    let ca = k_an.ca;
    let evolution = match &avant {
        Some(a) => crate::analyses::variation(ca, base.indicateurs(a)?.ca),
        None => None,
    };
    let mut faits = vec![format!("- CA facturé sur 12 mois : **{}**{}", euros(ca), evolution.map_or(String::new(), |e| format!(" ({} sur un an)", pourcent(e))))];
    let k_tous = base.indicateurs(&douze_mois(base)?)?;
    if let Some(t) = k_an.taux_marge {
        faits.push(format!("- Marge brute sur 12 mois : {} ({}){}", euros(k_an.marge.unwrap_or(0.0)), taux(t),
                           k_tous.taux_marge.map_or(String::new(), |x| format!(", contre {} pour l'ensemble des clients", taux(x)))));
    }
    if let Some(p) = potentiel {
        faits.push(format!("- Potentiel annuel : {}, atteint à {}", euros(p), taux(ca / p * 100.0)));
    }
    faits.push(format!("- Dernière commande : {}, il y a {}{}", jour(r.derniere), nb(r.silence, "jour"),
                       if r.achats >= COMMANDES_MIN { format!(". Rythme habituel : {:.0} jours", r.rythme.unwrap_or(f64::NAN)) } else { String::new() }));
    blocs.push(format!("**Où on en est**\n\n{}", faits.join("\n")));

    let (mut points, mut questions): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let risque = signaux(base, &f)?;
    let perdus = produits_abandonnes(base, &f)?;
    if let Some(s) = risque.first() {
        if s.rupture {
            questions.push(format!("Vous commandiez tous les {:.0} jours environ, et rien depuis le {} : qu'est-ce qui a changé ?",
                                   r.rythme.unwrap_or(f64::NAN), jour(r.derniere)));
        }
        if s.chute {
            questions.push("Vos commandes ont baissé ces trois derniers mois : moins d'activité chez vous, ou des achats ailleurs ?".into());
        }
    }
    for l in perdus.iter().take(2) {
        questions.push(format!("Vous ne prenez plus {} depuis le {} : par quoi l'avez-vous remplacé, et pourquoi ?",
                               sans_markdown(l.produit.as_deref().unwrap_or("")), jour(l.derniere)));
    }
    if let Some(s) = risque.first() {
        points.push(format!("**Risque {}** : {}", s.niveau.to_lowercase(), sans_markdown(&s.signaux)));
    } else if r.silence > 365 {
        points.push("**Client arrêté** : aucune commande depuis plus d'un an".into());
    }
    let p = encours(base, &f, false, None)?.0;
    if p.lignes > 0 {
        let detail = if livraisons_connues(base)? { format!(", dont {} à livrer et {} livrés", euros(p.montant - p.livre), euros(p.livre)) } else { String::new() };
        points.push(format!("**Au carnet de commandes** : {} commandés et non facturés{detail}. Plus ancienne commande : {}", euros(p.montant),
                            p.ancienne.map_or(String::new(), jour)));
    }
    if let Some((genre, sienne, leur, leur_ca)) = remise_du_type(base, &client)?.filter(|x| (x.1 - x.2).abs() >= 2.0) {
        let mut texte = format!("**Remise** : {} sur 12 mois, contre {} pour les autres clients de type {}", taux(sienne), taux(leur), sans_markdown(&genre));
        if sienne > leur {
            texte += &format!(". Ce client achète {} par an, contre {} en moyenne pour eux. Une remise plus forte se défend par une contrepartie : \
                               plus de volume, une gamme en plus, un engagement", euros(ca), euros(leur_ca));
        }
        points.push(texte);
    }
    let (ou, v) = an.sql(true);
    let bas = base.requete(&format!(r#"SELECT produit, sum(montant)::DOUBLE / sum(quantite) AS paye, any_value(c.plancher) AS plancher,
                                           any_value(c.plancher) * sum(quantite) - sum(montant)::DOUBLE AS manque
        FROM ventes JOIN (SELECT produit, plancher FROM catalogue) c USING (produit)
        WHERE {ou} AND quantite > 0 AND montant > 0 AND c.plancher > 0 AND montant::DOUBLE / quantite < c.plancher - 0.005
        GROUP BY client, produit ORDER BY 4 DESC, client, produit"#), &v)?;
    if !bas.est_vide() {
        points.push(format!("**Sous le prix plancher** sur 12 mois : {}. Ne pas reconduire ce prix sans contrepartie", bas.lignes.iter().take(3)
            .map(|l| format!("{} ({} payés pour un plancher de {})", sans_markdown(&texte_de(&l[0])), crate::catalogue::prix(l[1].as_f64().unwrap_or(0.0)),
                             crate::catalogue::prix(l[2].as_f64().unwrap_or(0.0)))).collect::<Vec<_>>().join(", ")));
    }
    let ruptures = crate::catalogue::ruptures(base, aujourdhui)?;
    let options = Options { limite: Some(3 + ruptures.len()), ..Default::default() };
    let idees: Vec<(String, i64)> = produits_a_proposer(base, &f, &options)?.tableau.map_or(vec![], |t| {
        let (cp, cn) = (t.col("Produit"), t.col("Clients semblables acheteurs"));
        t.lignes.iter().map(|l| (texte_de(&l[cp]), reel(&l[cn]).unwrap_or(0.0) as i64)).filter(|(p, _)| !ruptures.contains_key(p)).take(3).collect()
    });
    if !idees.is_empty() {
        points.push(format!("**À proposer** : {}", idees.iter().map(|(p, n)| format!("{} (pris par {} aux habitudes semblables)", sans_markdown(p),
                                                                                     nb(*n, "client"))).collect::<Vec<_>>().join(", ")));
        questions.push(format!("Utilisez-vous {} ? Si oui, chez qui l'achetez-vous ?", sans_markdown(&idees[0].0)));
        let mut arguments = Vec::new();
        for (p, _) in &idees {
            if let Some(x) = crate::catalogue::premier_argument(base, p)? {
                arguments.push(format!("{} : {}", sans_markdown(p), sans_markdown(&x)));
            }
        }
        if !arguments.is_empty() {
            points.push(format!("**Arguments** (catalogue) : {}", arguments.join(" ; ")));
        }
    }
    if let Some(p) = potentiel.filter(|p| *p > ca) {
        points.push(format!("**Reste à prendre** : {} par an, d'après le potentiel de la fiche", euros(p - ca)));
        questions.push("Quels produits achetez-vous encore ailleurs, et chez qui ?".into());
    }
    if sans_decideur {
        points.push(format!("**Aucun décideur noté** parmi {} : si votre contact part, le client peut partir avec lui", nb(autres.len() as i64, "interlocuteur")));
        questions.push(QUESTION_DECIDEUR.into());
    }
    questions.extend(questions_concurrence(&rivaux));
    // Conditions commerciales : seuils comparés à ses commandes ; un palier à portée devient un point à aborder.
    let (accords, paliers) = crate::conditions::pour_la_visite(base, &client, true, aujourdhui)?;
    points.extend(paliers);
    if !points.is_empty() {
        blocs.push(format!("**Points à aborder**\n\n{}", points.iter().enumerate().map(|(n, x)| format!("{}. {x}", n + 1)).collect::<Vec<_>>().join("\n")));
    }
    if questions.is_empty() {
        questions = QUESTIONS_CLIENT.iter().map(|x| x.to_string()).collect();
    }
    blocs.push(questions_a_poser(&questions));

    // Produits habituels, pour préparer la commande.
    let perdus: BTreeSet<String> = perdus.into_iter().filter_map(|p| p.produit).collect();
    let mut df: Vec<Rythme> = rythmes(base, &f, true)?.into_iter().filter(|r| r.silence <= 365).collect();
    df.sort_by(|a, b| b.annuel.total_cmp(&a.annuel).then(a.produit.cmp(&b.produit)));
    let mut table = Tableau::new(&["Produit", "À voir", "Quantité habituelle", "Rythme (jours)", "Dernière commande", "CA commandé sur un an"]);
    table.lignes = df.iter().map(|l| {
        let produit = l.produit.clone().unwrap_or_default();
        let etat = if perdus.contains(&produit) { "Abandonné ?" } else if l.achats < ACHATS_MIN { "Rythme inconnu" }
                   else if l.rythme.is_some_and(|x| l.silence as f64 >= x) { "À recommander" } else { "À jour" };
        vec![Value::String(produit), Value::String(etat.into()), l.quantite.map_or(Value::Null, nombre), l.rythme.map_or(Value::Null, nombre),
             base::tableau::date(l.derniere), nombre(l.annuel)]
    }).collect();
    let produits: Vec<String> = df.iter().map(|l| l.produit.clone().unwrap_or_default()).collect();
    let manquants: Vec<&String> = produits.iter().filter(|p| ruptures.contains_key(*p)).collect();
    if !manquants.is_empty() {
        table.inserer(2, "Disponibilité", produits.iter().map(|p| ruptures.get(p).map_or(Value::Null, |d| Value::String(format!("Rupture jusqu'au {}", jour(*d)))))
            .collect());
        blocs.push(format!("**En rupture** parmi ses produits habituels : {}. Prévenez-le, et proposez un produit de remplacement.",
                           manquants.iter().map(|p| format!("{} (jusqu'au {})", sans_markdown(p), jour(ruptures[*p]))).collect::<Vec<_>>().join(", ")));
    }
    if let Some(a) = accords {
        blocs.push(a);
    }
    if !table.est_vide() {
        let vues = crate::conditions::par_produit(base, &crate::conditions::applicables(base, &client, aujourdhui)?, &produits, aujourdhui)?;
        if !vues.is_empty() {
            table.inserer(2, "Condition", produits.iter().map(|p| vues.get(p).map_or(Value::Null, |x| Value::String(x.clone()))).collect());
        }
        blocs.push("**Produits habituels** : le tableau donne la quantité et le rythme de chacun. « À recommander » : le délai habituel est passé.".into());
    }
    Ok(Resultat::avec(titre, blocs.join("\n\n"), table, &[]))
}
