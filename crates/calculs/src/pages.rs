//! Calculs des pages qui ne sont pas des outils de l'assistant : résultat à afficher et ligne « Calcul ».

use base::{Base, Filtre, du_au};
use chrono::NaiveDate;

use crate::suivi::{COUVERTURE, GROS_CLIENTS, synthese_commerciaux};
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
