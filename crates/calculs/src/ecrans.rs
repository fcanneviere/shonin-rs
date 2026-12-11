//! Données des écrans : tout ce que l'interface affiche au démarrage, en un seul envoi.
//!
//! Même contenu que `reference/donnees_prototype.py`, qui nourrissait le prototype : l'interface trie,
//! filtre et affiche, mais tout chiffre vient d'ici.

use base::{Base, Filtre, Tableau};
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{Map, Value, json};

use crate::{Options, R, analyses, competences, suivi};

/// Lignes d'un tableau, en objets « colonne : valeur ».
pub fn objets(t: &Tableau) -> Vec<Value> {
    t.lignes
        .iter()
        .map(|l| Value::Object(t.colonnes.iter().cloned().zip(l.iter().cloned()).collect()))
        .collect()
}

fn requete(base: &Base, sql: &str) -> R<Vec<Value>> {
    Ok(objets(&base.requete(sql, &[])?))
}

fn tableau(r: &crate::Resultat) -> Vec<Value> {
    r.tableau.as_ref().map(objets).unwrap_or_default()
}

/// Lignes indexées par la valeur d'une colonne.
fn par(lignes: Vec<Value>, cle: &str) -> Map<String, Value> {
    lignes.into_iter().filter_map(|l| Some((l.get(cle)?.as_str()?.to_string(), l))).collect()
}

/// Préparation de la visite d'un client : titre, texte et produits habituels.
/// Un tiers de seconde par client : l'interface la demande quand elle l'affiche.
pub fn preparation(base: &Base, aujourdhui: NaiveDate, client: &str) -> R<Value> {
    let o = Options { aujourdhui: Some(aujourdhui), ..Options::default() };
    let f = Filtre { client: vec![client.to_string()], ..annee(aujourdhui) };
    let r = competences::preparer_visite(base, &f, &o)?;
    Ok(json!({ "titre": r.titre, "texte": r.texte, "produits": tableau(&r) }))
}

/// Du 1er janvier à aujourd'hui.
fn annee(aujourdhui: NaiveDate) -> Filtre {
    Filtre::periode(NaiveDate::from_ymd_opt(aujourdhui.year(), 1, 1).unwrap(), aujourdhui)
}

/// Tout ce que l'interface affiche. `moi` : le commercial qui utilise le poste.
/// `preparations` : calculer aussi la préparation de visite de chaque client (une dizaine de secondes) ;
/// sinon elles sont vides, et l'interface les demande une à une (`preparation`).
pub fn donnees(base: &Base, aujourdhui: NaiveDate, moi: &str, preparations: bool) -> R<Value> {
    let o = Options { aujourdhui: Some(aujourdhui), ..Options::default() };
    let annee = annee(aujourdhui);
    let douze = Filtre::periode(aujourdhui - Duration::days(364), aujourdhui);
    let jour = format!("DATE '{}'", aujourdhui.format("%Y-%m-%d"));
    let (an, an_avant) = (aujourdhui.year(), aujourdhui.year() - 1);

    let segments_r = competences::segments_clients(base, &douze, &o)?;
    let risques_r = competences::clients_a_risque(base, &douze, &o)?;
    let segments = par(tableau(&segments_r), "Client");
    let risques = par(tableau(&risques_r), "Client");
    let impayes = par(tableau(&suivi::impayes(base, &douze, &o)?), "Client");
    let ventes = par(requete(base, &format!("
        SELECT client,
               sum(montant) FILTER (date_vente > {jour} - INTERVAL 365 DAY)::DOUBLE AS ca12,
               sum(montant) FILTER (date_vente <= {jour} - INTERVAL 365 DAY AND date_vente > {jour} - INTERVAL 730 DAY)::DOUBLE AS ca12_avant
        FROM ventes GROUP BY client"))?, "client");

    let vide = Value::Null;
    // Comme la maquette (liste_clients) : les clients des commandes, avec ou sans fiche, et les fiches sans commande.
    let mut clients = Vec::new();
    for fiche in requete(base, "SELECT c.* REPLACE (n.nom AS nom) FROM (SELECT client AS nom FROM lignes UNION SELECT nom FROM clients) n LEFT JOIN clients c ON c.nom = n.nom ORDER BY n.nom")? {
        let nom = fiche["nom"].as_str().unwrap_or_default().to_string();
        let champ = |m: &Map<String, Value>, k: &str| m.get(&nom).and_then(|l| l.get(k)).unwrap_or(&vide).clone();
        let montant = |k: &str| match champ(&ventes, k) {
            Value::Null => json!(0),
            v => v,
        };
        let mut c = fiche.as_object().cloned().unwrap_or_default();
        let ajouts = [
            ("prospect", Value::Bool(!ventes.contains_key(&nom))),
            ("segment", champ(&segments, "Segment")),
            ("a_faire", champ(&segments, "À faire")),
            ("derniere_commande", champ(&segments, "Dernière commande")),
            ("jours_sans_commande", champ(&segments, "Jours sans commande")),
            ("commandes12", champ(&segments, "Commandes sur 12 mois")),
            ("ca12", montant("ca12")),
            ("ca12_avant", montant("ca12_avant")),
            ("risque", champ(&risques, "Risque")),
            ("signaux", champ(&risques, "Signaux")),
            ("ca_en_jeu", champ(&risques, "CA annuel en jeu")),
            ("encours", champ(&impayes, "Encours")),
            ("echu", champ(&impayes, "Échu")),
            ("retard", champ(&impayes, "Retard (jours)")),
            ("depassement", champ(&impayes, "Dépassement")),
        ];
        for (k, v) in ajouts {
            c.insert(k.into(), v);
        }
        clients.push(Value::Object(c));
    }

    let mut liste = Map::new();
    if preparations {
        for c in &clients {
            let nom = c["nom"].as_str().unwrap_or_default().to_string();
            liste.insert(nom.clone(), preparation(base, aujourdhui, &nom)?);
        }
    }

    // Commandes des deux dernières années, avec leurs lignes : produit, quantité, tarif, remise, montant.
    let mut commandes = requete(base, &format!("
        SELECT client, commande AS numero, min(coalesce(date_commande, date_facture))::DATE AS commande_le,
               max(date_livraison)::DATE AS livree_le, max(date_facture)::DATE AS facturee_le,
               bool_or(date_facture IS NULL) AS a_facturer, bool_or(date_livraison IS NULL AND date_facture IS NULL) AS a_livrer,
               sum(montant)::DOUBLE AS montant,
               list([produit, quantite::VARCHAR, tarif::VARCHAR, remise::VARCHAR, montant::VARCHAR] ORDER BY produit) AS lignes
        FROM commandes WHERE date_vente > {jour} - INTERVAL 730 DAY
        GROUP BY client, commande ORDER BY client, commande_le DESC"))?;
    for cmd in &mut commandes {
        let lignes = cmd["lignes"].as_array().cloned().unwrap_or_default();
        cmd["lignes"] = lignes
            .into_iter()
            .map(|l| {
                let l = l.as_array().cloned().unwrap_or_default();
                let mut sortie = vec![l.first().cloned().unwrap_or(Value::Null)];
                sortie.extend(l.iter().skip(1).map(|v| {
                    v.as_str().and_then(|t| t.parse::<f64>().ok()).map_or(Value::Null, base::tableau::nombre)
                }));
                Value::Array(sortie)
            })
            .collect();
    }

    let commerciaux: Vec<Value> = base
        .requete("SELECT DISTINCT commercial FROM clients WHERE commercial IS NOT NULL ORDER BY 1", &[])?
        .lignes
        .into_iter()
        .map(|mut l| l.remove(0))
        .collect();
    let ca = analyses::chiffre_affaires(base, &annee)?;

    Ok(json!({
        "aujourdhui": aujourdhui.format("%Y-%m-%d").to_string(),
        "moi": moi,
        "commerciaux": commerciaux,
        "clients": clients,
        "preparations": liste,
        "visites": requete(base, "SELECT * FROM visites ORDER BY date_visite, id")?,
        "contacts": requete(base, "SELECT * FROM contacts ORDER BY client, rang")?,
        "concurrence": requete(base, "SELECT * FROM concurrence ORDER BY client, rang")?,
        "incidents": requete(base, "SELECT * FROM incidents ORDER BY date_incident DESC")?,
        "factures": requete(base, "SELECT * FROM factures ORDER BY echeance")?,
        "produits": requete(base, &format!("
            SELECT c.*, v.ca12, v.clients12 FROM catalogue c LEFT JOIN (
                SELECT produit, sum(montant)::DOUBLE AS ca12, count(DISTINCT client) AS clients12 FROM ventes
                WHERE date_vente > {jour} - INTERVAL 365 DAY GROUP BY produit) v USING (produit)
            ORDER BY famille, produit"))?,
        "arguments": requete(base, "SELECT * FROM arguments ORDER BY produit, rang")?,
        "operations": requete(base, "SELECT * FROM operations ORDER BY debut DESC")?,
        "conditions": requete(base, "SELECT * FROM conditions ORDER BY libelle")?,
        "objectifs": tableau(&suivi::suivi_objectifs(base, &annee, &o)?),
        "prospects": tableau(&suivi::prospects(base, &annee, &o)?),
        "ca_mois": requete(base, &format!("
            SELECT month(date_vente) AS mois,
                   sum(montant) FILTER (year(date_vente) = {an})::DOUBLE AS ca,
                   sum(montant) FILTER (year(date_vente) = {an_avant})::DOUBLE AS ca_avant
            FROM ventes WHERE year(date_vente) IN ({an_avant}, {an}) GROUP BY 1 ORDER BY 1"))?,
        "ventes_mois": requete(base, &format!("
            SELECT client, year(date_vente) AS annee, month(date_vente) AS mois, sum(montant)::DOUBLE AS ca,
                   sum(montant) FILTER (cout_revient IS NOT NULL)::DOUBLE AS ca_cout,
                   sum(montant - cout_revient)::DOUBLE AS marge
            FROM ventes WHERE year(date_vente) IN ({an_avant}, {an}) GROUP BY ALL ORDER BY ALL"))?,
        "ventes_produits": requete(base, &format!("
            SELECT client, produit, famille,
                   sum(montant) FILTER (date_vente > {jour} - INTERVAL 365 DAY)::DOUBLE AS ca12,
                   sum(montant) FILTER (date_vente <= {jour} - INTERVAL 365 DAY
                                        AND date_vente > {jour} - INTERVAL 730 DAY)::DOUBLE AS ca12_avant,
                   max(date_vente)::DATE AS derniere
            FROM ventes GROUP BY ALL ORDER BY ALL"))?,
        "commandes": commandes,
        "carnet": requete(base, "SELECT client, sum(montant)::DOUBLE AS montant FROM lignes WHERE date_facture IS NULL GROUP BY ALL")?,
        "chiffre_affaires": { "titre": ca.titre, "texte": ca.texte },
        "segments_resume": segments_r.texte,
        "risques_resume": risques_r.texte,
    }))
}
