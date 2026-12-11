//! Calculs des pages qui ne sont pas des outils de l'assistant : résultat à afficher et ligne « Calcul ».

use base::{Base, Filtre, du_au};
use chrono::{Datelike, NaiveDate};
use serde_json::{Value, json};

use crate::analyses::periode_courte;
use crate::suivi::{
    Avancement, COUVERTURE, GROS_CLIENTS, MESURES, ORDRE_PORTEES, PORTEES, avancement, en_cours, forme, liste_objectifs, perimetre_objectif, phrase,
    phrase_projection, synthese_commerciaux, un_an_avant,
};
use crate::{R, Resultat, conditions};

/// Pages calculées ici, en plus des outils.
pub const PAGES: [&str; 3] = ["equipe", "conditions_client", "conditions"];

/// Page Équipe, comme la maquette : tous les commerciaux, puis seulement ceux du filtre s'il y en a.
pub fn equipe(base: &Base, f: &Filtre, aujourdhui: NaiveDate) -> R<(Resultat, String)> {
    let tous = Filtre { commercial: vec![], ..f.clone() };
    let mut t = synthese_commerciaux(base, &tous, aujourdhui)?;
    if !f.commercial.is_empty() && !t.colonnes.is_empty() {
        let c = t.col("Commercial");
        t.lignes.retain(|l| l[c].as_str().is_some_and(|n| f.commercial.iter().any(|x| x == n)));
    }
    let texte = format!(
        "Ventes facturées {}{}. Le commercial vient de la fiche du client : s'il change, tout l'historique du client change de commercial.\n\n\
         Clients et prospects : tous produits. Visites faites : sur la période. Gros clients vus : les plus gros clients de chacun, qui font \
         {GROS_CLIENTS:.0} % de son CA, vus depuis {COUVERTURE} jours. Objectifs : ceux à son seul nom.",
        du_au(f.debut, f.fin), tous.perimetre());
    let qui = if f.commercial.is_empty() { "tous les commerciaux".to_string() } else { f.commercial.join(", ") };
    let calcul = format!("Synthèse de l'équipe · {} · {qui}", du_au(f.debut, f.fin));
    let titre = "Équipe";
    let r = if t.colonnes.is_empty() { Resultat::texte(titre, "Aucun commercial pour ces filtres.") } else { Resultat::avec(titre, texte, t, &[]) };
    Ok((r, calcul))
}

/// Conditions d'un client : celles du client, de son groupement et de tous, en cours ou à venir, face à ses commandes.
pub fn conditions_client(base: &Base, client: &str, aujourdhui: NaiveDate) -> R<(Resultat, String)> {
    let r = conditions::conditions_client(base, client, aujourdhui)?;
    Ok((r, format!("Conditions commerciales · {client} · ses commandes des 12 derniers mois")))
}

/// Toutes les conditions, comme la page de la maquette. Les terminées ne sont montrées que si `terminees`.
pub fn toutes_les_conditions(base: &Base, aujourdhui: NaiveDate, terminees: bool) -> R<(Resultat, String)> {
    let tous = conditions::liste(base)?;
    let titre = "Conditions commerciales";
    if tous.is_empty() {
        return Ok((Resultat::texte(titre, "Aucune condition enregistrée."), "Conditions commerciales · aucune".into()));
    }
    let n_terminees = tous.iter().filter(|c| conditions::etat(c, aujourdhui) == "Terminée").count();
    let montrees: Vec<_> = tous.into_iter().filter(|c| terminees || conditions::etat(c, aujourdhui) != "Terminée").collect();
    let mut texte = String::from("Remise sur quantité, remise sur montant, unités gratuites (12+1) : pour tous les clients, un groupement ou un client.                                   « Préparer la visite » compare chaque seuil aux commandes du client et signale les paliers à sa portée.

                                  Sous le plancher : produits du catalogue dont le prix tarif, moins cette condition seule, passe sous le prix plancher.");
    if n_terminees > 0 && !terminees {
        texte += &format!("

{} masquée{}.", base::nb(n_terminees as i64, "condition terminée"), if n_terminees > 1 { "s" } else { "" });
    }
    let calcul = format!("Conditions commerciales · {}{}", base::nb(montrees.len() as i64, "condition"),
                         if terminees || n_terminees == 0 { "" } else { ", sans les terminées" });
    let t = conditions::tableau(base, &montrees, None, aujourdhui)?;
    Ok((Resultat::avec(titre, texte, t, &[]), calcul))
}

// --- Objectifs -----------------------------------------------------------------------------

/// Sections de la page des objectifs : un objectif va dans la première dont la portée est remplie (`ORDRE_PORTEES`).
pub const SECTIONS_OBJECTIFS: [(&str, Option<&str>); 8] = [
    ("Globaux", None), ("Par commercial", Some("commerciaux")), ("Par famille", Some("familles")), ("Par produit", Some("produits")),
    ("Par type de client", Some("types")), ("Par groupement", Some("groupements")), ("Par ville", Some("villes")), ("Par client", Some("clients")),
];

/// Ce que montre la carte d'un objectif, et ce qu'il faut pour le modifier.
fn carte_objectif(base: &Base, a: &Avancement, aujourdhui: NaiveDate) -> R<Value> {
    let o = &a.o;
    let texte = phrase(a);
    let mut lettres = texte.chars();
    let texte = lettres.next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + lettres.as_str()) + ".";
    let projection = phrase_projection(a);
    let mesure = MESURES.iter().find(|m| m.0 == o.mesure).map_or("", |m| m.1);
    let mut saisie = json!({ "id": o.id, "libelle": o.libelle, "debut": o.debut.to_string(), "fin": o.fin.to_string(),
                             "mesure": o.mesure, "cible": o.cible });
    for p in PORTEES {
        saisie[p] = json!(o.portee(p));
    }
    Ok(json!({
        "id": o.id, "libelle": o.libelle, "statut": a.statut, "mesure": mesure, "perimetre": perimetre_objectif(o),
        "periode": periode_courte(o.debut, o.fin), "progression": (a.atteint / 100.0).clamp(0.0, 1.0), "texte": texte,
        "projection": if projection.is_empty() { Value::Null } else { json!(projection) },
        "un_an_avant": un_an_avant(base, o, 1, aujourdhui)?.map(|v| forme(&o.mesure, v)),
        "saisie": saisie,
    }))
}

/// Page des objectifs, comme la maquette : en cours, à venir, terminés ; dans chacun, une section par portée.
/// Avec un commercial, seulement les objectifs sans commercial ou à son nom.
pub fn objectifs(base: &Base, aujourdhui: NaiveDate, commercial: Option<&str>) -> R<Value> {
    let mut tous = Vec::new();
    for o in liste_objectifs(base)? {
        if commercial.is_none_or(|c| o.portee("commerciaux").is_empty() || o.portee("commerciaux").iter().any(|x| x == c)) {
            tous.push(avancement(base, &o, aujourdhui)?);
        }
    }
    let mut groupes: [(&str, Vec<&Avancement>); 3] = [("En cours", vec![]), ("À venir", vec![]), ("Terminés", vec![])];
    for a in &tous {
        let i = if en_cours(base, &a.o, aujourdhui)? { 0 } else if a.statut == "À venir" { 1 } else { 2 };
        groupes[i].1.push(a);
    }
    let mut page = Vec::new();
    for (nom, objectifs) in groupes {
        let mut sections = Vec::new();
        for (section, portee) in SECTIONS_OBJECTIFS {
            let mut cartes = Vec::new();
            for a in objectifs.iter().filter(|a| ORDRE_PORTEES.iter().copied().find(|c| !a.o.portee(c).is_empty()) == portee) {
                cartes.push(carte_objectif(base, a, aujourdhui)?);
            }
            if !cartes.is_empty() {
                sections.push(json!({ "section": section, "objectifs": cartes }));
            }
        }
        page.push(json!({ "nom": nom, "nombre": objectifs.len(), "sections": sections }));
    }
    Ok(Value::Array(page))
}

/// Périodes proposées à la saisie d'un objectif : année, trimestre et mois en cours, et les suivants.
pub fn periodes_objectif(reference: NaiveDate) -> Vec<(String, NaiveDate, NaiveDate)> {
    // Un bloc de `n` mois à partir du mois numéro `index` (année × 12 + mois - 1).
    let bloc = |index: i32, n: i32| {
        let premier = |i: i32| NaiveDate::from_ymd_opt(i / 12, (i % 12 + 1) as u32, 1).expect("premier du mois");
        (premier(index), premier(index + n).pred_opt().expect("veille"))
    };
    let mois = reference.year() * 12 + reference.month0() as i32;
    let mut choix = Vec::new();
    for an in [reference.year(), reference.year() + 1] {
        choix.push((format!("Année {an}"), bloc(an * 12, 12).0, bloc(an * 12, 12).1));
    }
    for i in [mois / 3 * 3, mois / 3 * 3 + 3] {
        let (d, f) = bloc(i, 3);
        choix.push((format!("T{} {}", i % 12 / 3 + 1, i / 12), d, f));
    }
    for i in [mois, mois + 1] {
        let (d, f) = bloc(i, 1);
        choix.push((format!("{:02}/{}", i % 12 + 1, i / 12), d, f));
    }
    choix
}
