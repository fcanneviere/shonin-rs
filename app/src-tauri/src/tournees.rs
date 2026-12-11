//! Tournée du jour, calculée par Rust (`calculs::tournee`) : clients proposés, ordre de passage, clients sur le chemin,
//! visites à prévoir et fichier agenda. Comme la page Tournée de la maquette.

use base::{Base, Filtre, ToSql};
use calculs::tournee::{self, Etape, lire_position};
use chrono::{Datelike, NaiveDate, NaiveTime};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Etat, aujourdhui, moi, texte};

/// Nombre de clients proposés d'office dans la tournée, comme la maquette.
const D_OFFICE: usize = 6;

#[derive(Deserialize)]
pub struct DemandeTournee {
    jour: NaiveDate,
    /// « 08:30 ».
    heure: String,
    /// Clients choisis ; absent : les six premiers clients proposés.
    clients: Option<Vec<String>>,
    #[serde(default = "vrai")]
    retour: bool,
    commercial: Option<String>,
}

fn vrai() -> bool {
    true
}

/// Les clients proposés suivent le filtre de l'écran : l'année en cours et le commercial choisi.
fn filtre(base: &Base, commercial: Option<String>) -> Result<Filtre, String> {
    let fin = base.bornes().map_err(texte)?.1;
    let mut f = Filtre::periode(NaiveDate::from_ymd_opt(fin.year(), 1, 1).expect("1er janvier"), fin);
    f.commercial = commercial.into_iter().filter(|c| !c.is_empty()).collect();
    Ok(f)
}

fn etape(e: &Etape) -> Value {
    json!({
        "ordre": e.ordre, "client": e.client, "ville": e.ville, "arrivee": e.arrivee.format("%H:%M").to_string(),
        "trajet_km": e.trajet_km, "telephone": e.telephone, "contact": e.contact,
        "latitude": e.position.0, "longitude": e.position.1,
    })
}

/// Objets `{colonne: valeur}` d'un tableau, colonnes renommées pour l'interface.
fn lignes(t: &base::Tableau, noms: &[(&str, &str)]) -> Vec<Value> {
    t.lignes
        .iter()
        .map(|l| Value::Object(noms.iter().map(|(colonne, cle)| (cle.to_string(), l[t.col(colonne)].clone())).collect()))
        .collect()
}

/// La tournée d'un jour : clients proposés, étapes dans l'ordre de passage, totaux, clients sur le chemin et fichier agenda.
#[tauri::command]
pub async fn tournee(etat: tauri::State<'_, Etat>, demande: DemandeTournee) -> Result<Value, String> {
    let base = etat.base.lock().map_err(texte)?;
    let jour = aujourdhui(&base)?;
    let f = filtre(&base, demande.commercial)?;
    let depart_texte = base.parametre("depart").map_err(texte)?.unwrap_or_default();
    let depart = lire_position(&depart_texte);
    let heure = NaiveTime::parse_from_str(&demande.heure, "%H:%M").map_err(|_| format!("Heure illisible : {}", demande.heure))?;

    let proposes = tournee::suggestions(&base, &f, demande.jour, jour).map_err(texte)?;
    let choisis = demande.clients.unwrap_or_else(|| {
        proposes.valeurs("Client").take(D_OFFICE).filter_map(|c| c.as_str().map(String::from)).collect()
    });
    let retour = demande.retour && depart.is_some();
    let (etapes, sans, total) = tournee::calculer(&base, &choisis, depart, demande.jour.and_time(heure), retour).map_err(texte)?;
    let chemin = tournee::sur_le_chemin(&base, &f, &etapes, &choisis, jour).map_err(texte)?;
    let agenda = if etapes.is_empty() {
        None
    } else {
        Some(tournee::agenda(&base, &etapes, chrono::Utc::now().naive_utc()).map_err(texte)?)
    };
    // Clients avec une commande ou une fiche (les prospects n'ont que la fiche), comme `noms_clients` de la maquette.
    let noms: Vec<String> = base
        .requete("SELECT client FROM lignes UNION SELECT nom FROM clients ORDER BY 1", &[])
        .map_err(texte)?
        .lignes
        .iter()
        .filter_map(|l| l[0].as_str().map(String::from))
        .collect();
    Ok(json!({
        "depart": depart_texte,
        "depart_lu": depart.is_some(),
        "retour": retour,
        "proposes": lignes(&proposes, &[("Client", "client"), ("Pourquoi", "pourquoi"), ("Ville", "ville"), ("CA 12 mois", "ca12")]),
        "choisis": choisis,
        "etapes": etapes.iter().map(etape).collect::<Vec<_>>(),
        "sans": sans,
        "total": { "km": total.km, "minutes": total.minutes, "fin": total.fin.map(|f| f.format("%H:%M").to_string()) },
        "chemin": lignes(&chemin, &[("Client", "client"), ("Statut", "statut"), ("Ville", "ville"), ("CA 12 mois", "ca12"),
                                    ("Distance (km)", "km"), ("Près de l'étape", "pres")]),
        "agenda": agenda,
        "noms": noms,
        "regles": {
            "detour": tournee::DETOUR, "vitesse": tournee::VITESSE, "visite": tournee::DUREE_VISITE, "proche": tournee::PROCHE,
            "couverture": calculs::suivi::COUVERTURE,
        },
    }))
}

/// Enregistre une visite prévue ce jour-là chez chaque client, sauf s'il en a déjà une. Rend le nombre ajouté et toutes les visites.
#[tauri::command]
pub async fn prevoir_tournee(etat: tauri::State<'_, Etat>, jour: NaiveDate, clients: Vec<String>) -> Result<Value, String> {
    let base = etat.base.lock().map_err(texte)?;
    let commercial = Some(moi(&base)?).filter(|m| !m.is_empty());
    let mut ajoutees = 0;
    for client in clients {
        let deja = base
            .requete("SELECT 1 FROM visites WHERE client = ? AND date_visite = ?", &[Box::new(client.clone()), Box::new(jour)])
            .map_err(texte)?;
        if !deja.lignes.is_empty() {
            continue;
        }
        let v: Vec<Box<dyn ToSql>> = vec![Box::new(client.clone()), Box::new(jour), Box::new(commercial.clone()), Box::new(client)];
        base.executer("INSERT INTO visites (client, date_visite, type, action_faite, commercial, contact)
                       VALUES (?, ?, 'Visite', false, ?, (SELECT contact FROM clients WHERE nom = ?))", &v)
            .map_err(texte)?;
        ajoutees += 1;
    }
    let t = base.requete("SELECT * FROM visites ORDER BY date_visite, id", &[]).map_err(texte)?;
    Ok(json!({ "ajoutees": ajoutees, "visites": calculs::ecrans::objets(&t) }))
}
