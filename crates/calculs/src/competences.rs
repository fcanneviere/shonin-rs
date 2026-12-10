//! Compétences du commercial (`competences.py` de la maquette) : segments, risque, préparation, ciblage, remises à revoir.

use std::collections::BTreeMap;

use base::tableau::{nombre, somme_exacte};
use base::{Base, Filtre, Tableau, ToSql, euros, jour, nb, taux};
use chrono::NaiveDate;
use serde_json::Value;

use crate::analyses::{douze_mois, sans_markdown};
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
