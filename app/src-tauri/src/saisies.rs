//! Saisies de la fenêtre : opérations commerciales, et suppression d'un élément saisi.
//! Les contrôles et l'écriture sont dans `calculs::saisies` ; ici, on traduit pour l'écran.

use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Etat, Reponse, texte};

/// Noms présents en base, pour les listes de choix : clients, villes, familles, produits, groupements, commerciaux, opérations.
#[tauri::command]
pub async fn noms_connus(etat: tauri::State<'_, Etat>) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    Ok(json!(assistant::reponse::noms_connus(&base).map_err(texte)?))
}

#[derive(Deserialize)]
pub struct OperationSaisie {
    #[serde(default)]
    id: i64,
    libelle: String,
    debut: Option<NaiveDate>,
    fin: Option<NaiveDate>,
    #[serde(default)]
    familles: Vec<String>,
    #[serde(default)]
    produits: Vec<String>,
}

const OPERATION_INCOMPLETE: &str = "Indiquez le nom, les deux dates et au moins une famille ou un produit.";

/// Ajoute une opération, ou remplace celle qui porte cet identifiant.
#[tauri::command]
pub async fn enregistrer_operation(etat: tauri::State<'_, Etat>, operation: OperationSaisie) -> Reponse<i64> {
    let (Some(debut), Some(fin)) = (operation.debut, operation.fin) else { return Err(OPERATION_INCOMPLETE.into()) };
    let o = calculs::suivi::Operation { id: operation.id, libelle: operation.libelle, debut, fin, familles: operation.familles, produits: operation.produits };
    if let Some(manque) = calculs::saisies::controler_operation(&o) {
        return Err(manque.into());
    }
    let base = etat.base.lock().map_err(texte)?;
    calculs::saisies::enregistrer_operation(&base, &o).map_err(texte)
}

/// Supprime un élément saisi : visite, objectif, opération ou condition.
#[tauri::command]
pub async fn supprimer(etat: tauri::State<'_, Etat>, table: String, id: i64) -> Reponse<()> {
    let base = etat.base.lock().map_err(texte)?;
    calculs::saisies::supprimer(&base, &table, id).map_err(texte)
}
