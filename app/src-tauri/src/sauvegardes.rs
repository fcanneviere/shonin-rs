//! Sauvegarder maintenant, et restaurer une copie, depuis les Réglages.
//! La base est fermée le temps de la copie, puis rouverte : la copie est cohérente, comme celle faite au démarrage.

use std::path::{Path, PathBuf};

use base::Base;
use base::sauvegarde::{GARDER, copies, restaurer, sauvegarder_sous};
use serde_json::{Value, json};

use crate::{Etat, texte};

/// Les copies sont rangées à côté de la base, dans le dossier « sauvegardes ».
pub fn dossier(chemin: &Path) -> PathBuf {
    chemin.parent().map(|d| d.join("sauvegardes")).unwrap_or_else(|| PathBuf::from("sauvegardes"))
}

/// Ferme la base le temps de `f`, puis la rouvre, même si `f` échoue.
fn base_fermee<T>(etat: &Etat, f: impl FnOnce() -> std::io::Result<T>) -> Result<T, String> {
    let mut base = etat.base.lock().map_err(texte)?;
    // Remplacer la connexion la ferme : le fichier est libre.
    *base = Base::en_memoire(false).map_err(texte)?;
    let fait = f();
    *base = Base::ouvrir(&etat.chemin, false).map_err(|e| format!("La base n'a pas pu se rouvrir : {e}"))?;
    fait.map_err(|e| format!("La copie n'a pas pu se faire : {e}"))
}

/// « shonin-2026-12-11.duckdb » → « 11/12/2026 (démarrage) » ; « shonin-2026-12-11_14h30.duckdb » → « 11/12/2026 à 14h30 » ;
/// « shonin-2026-12-11_14h30-avant.duckdb » → « 11/12/2026 à 14h30 (avant restauration) ».
fn quand(copie: &Path) -> String {
    let nom = copie.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let date = nom.trim_start_matches("shonin-").trim_end_matches(".duckdb");
    let (jour, heure) = date.split_once('_').map_or((date, None), |(j, h)| (j, Some(h)));
    let jour = chrono::NaiveDate::parse_from_str(jour, "%Y-%m-%d").map_or(jour.to_string(), base::jour);
    match heure {
        Some(h) => match h.strip_suffix("-avant") {
            Some(h) => format!("{jour} à {h} (avant restauration)"),
            None => format!("{jour} à {h}"),
        },
        None => format!("{jour} (démarrage)"),
    }
}

fn maintenant() -> String {
    chrono::Local::now().format("%Y-%m-%d_%Hh%M").to_string()
}

/// Copie la base tout de suite. Rend le message à afficher.
#[tauri::command]
pub async fn sauvegarder_maintenant(etat: tauri::State<'_, Etat>) -> Result<String, String> {
    let dossier = dossier(&etat.chemin);
    let copie = base_fermee(&etat, || sauvegarder_sous(&etat.chemin, &dossier, &maintenant(), GARDER))?;
    Ok(format!("Copie faite ({}). Les {GARDER} dernières sont gardées, dans {}.", quand(&copie), dossier.display()))
}

/// Les copies que l'on peut restaurer, la plus récente d'abord.
#[tauri::command]
pub async fn sauvegardes(etat: tauri::State<'_, Etat>) -> Result<Value, String> {
    let dossier = dossier(&etat.chemin);
    let liste = copies(&dossier).map_err(texte)?;
    Ok(json!({
        "dossier": dossier.display().to_string(),
        "copies": liste.iter().map(|c| json!({
            "fichier": c.file_name().and_then(|n| n.to_str()).unwrap_or_default(),
            "quand": quand(c),
        })).collect::<Vec<_>>(),
    }))
}

/// Remet une copie à la place de la base. La base d'avant est d'abord copiée, pour pouvoir revenir en arrière.
#[tauri::command]
pub async fn restaurer_copie(etat: tauri::State<'_, Etat>, fichier: String) -> Result<String, String> {
    let dossier = dossier(&etat.chemin);
    // Seulement une copie de la liste : le nom venu de l'interface ne désigne rien d'autre.
    let copie = copies(&dossier).map_err(texte)?.into_iter().find(|c| c.file_name().and_then(|n| n.to_str()) == Some(fichier.as_str()))
        .ok_or("Cette copie n'existe plus.")?;
    // Nom à part : une copie faite dans la même minute n'est pas remplacée.
    let nom_avant = format!("{}-avant", maintenant());
    if fichier == format!("shonin-{nom_avant}.duckdb") {
        return Err("Cette copie vient d'être faite : attendez une minute avant de la restaurer.".into());
    }
    let avant = base_fermee(&etat, || {
        // Aucune copie effacée ici : celle à restaurer pourrait être la plus ancienne.
        let avant = sauvegarder_sous(&etat.chemin, &dossier, &nom_avant, usize::MAX)?;
        restaurer(&copie, &etat.chemin)?;
        Ok(avant)
    })?;
    Ok(format!("La copie du {} est restaurée. La base d'avant est gardée : copie du {}.", quand(&copie), quand(&avant)))
}
