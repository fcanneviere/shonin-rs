//! Import des commandes dans la fenêtre, comme la page Import de la maquette :
//! lire le fichier, vérifier les colonnes reconnues, voir le bilan, choisir quoi remplacer, importer.
//! Le fichier lu reste ici entre deux étapes ; l'interface n'envoie que ses choix.

use std::sync::Mutex;

use base::Base;
use import::{Brut, COLONNES, Choix, Ligne};
use serde_json::{Value, json};

use crate::{Etat, aujourdhui, texte};

/// Le dernier fichier lu, en attente d'import.
#[derive(Default)]
pub struct FichierLu {
    brut: Mutex<Option<Brut>>,
}

const TEXTES: &[(&str, &str, &str)] = &[
    ("commandes", "Mettre à jour les commandes du fichier, garder les autres",
     "Chaque commande du fichier doit y figurer en entier. Une commande annulée, donc absente du fichier, reste en base."),
    ("periode", "Remplacer toutes les commandes de la période du fichier",
     "Le fichier doit contenir toutes les commandes passées sur sa période, facturées ou non, pas celles d'un seul client."),
    ("tout", "Tout effacer et ne garder que ce fichier", "Le fichier doit contenir tout votre historique."),
];

/// Choix venus de l'interface : colonne attendue → en-tête du fichier.
fn choix_de(paires: &[(String, Option<String>)], brut: &Brut) -> Choix {
    COLONNES
        .iter()
        .map(|c| {
            let e = paires.iter().find(|(n, _)| n == c.nom).and_then(|(_, e)| e.clone()).filter(|e| brut.entetes.contains(e));
            (c.nom, e)
        })
        .collect()
}

fn base_vide(base: &Base) -> Result<bool, String> {
    Ok(base.requete("SELECT count(*) FROM lignes", &[]).map_err(texte)?.lignes[0][0].as_i64().unwrap_or(0) == 0)
}

/// Ce que l'interface affiche avant d'importer : colonnes, lignes prêtes et ignorées, montants, aperçu, modes possibles.
fn bilan(base: &Base, brut: &Brut, choix: &Choix) -> Result<Value, String> {
    let (pretes, rejetees) = import::preparer(brut, choix, aujourdhui(base)?);
    let demo = import::est_demo(base).map_err(texte)?;
    let vide = base_vide(base)?;
    let dates: Vec<_> = pretes.iter().filter_map(Ligne::date_de_reference).collect();
    let somme = |facturees: bool| -> f64 {
        base::tableau::somme_exacte(pretes.iter().filter(|l| l.date_facture.is_some() == facturees).map(|l| l.montant))
    };
    let modes: Vec<Value> = if demo || vide || pretes.is_empty() {
        vec![]
    } else {
        import::modes_possibles(base, &pretes)
            .map_err(texte)?
            .into_iter()
            .map(|m| {
                let (_, libelle, conseil) = TEXTES.iter().find(|t| t.0 == m).expect("mode connu");
                Ok(json!({ "mode": m, "libelle": libelle, "conseil": conseil,
                           "effacees": import::lignes_remplacees(base, &pretes, m).map_err(texte)? }))
            })
            .collect::<Result<_, String>>()?
    };
    let apercu: Vec<Value> = pretes.iter().take(5).map(|l| json!({
        "numero": l.numero, "date_commande": l.date_commande, "date_livraison": l.date_livraison, "date_facture": l.date_facture,
        "client": l.client, "ville": l.ville, "produit": l.produit, "famille": l.famille, "quantite": l.quantite, "tarif": l.tarif,
        "remise": l.remise, "montant": l.montant, "cout": l.cout,
    })).collect();
    Ok(json!({
        "entetes": brut.entetes,
        "colonnes": COLONNES.iter().map(|c| json!({
            "nom": c.nom, "libelle": c.libelle, "obligatoire": c.obligatoire,
            "entete": choix.iter().find(|(n, _)| *n == c.nom).and_then(|(_, e)| e.clone()),
        })).collect::<Vec<_>>(),
        "lues": brut.lignes.len(),
        "pretes": pretes.len(),
        // Rangs dans le fichier, comptés à partir de la première ligne après les en-têtes.
        "ignorees": rejetees.iter().take(50).map(|r| r + 2).collect::<Vec<_>>(),
        "nb_ignorees": rejetees.len(),
        "incoherentes": import::remises_incoherentes(&pretes),
        "debut": dates.iter().min(), "fin": dates.iter().max(),
        "facture": somme(true), "carnet": somme(false),
        "lignes_carnet": pretes.iter().filter(|l| l.date_facture.is_none()).count(),
        "apercu": apercu,
        "demo": demo, "base_vide": vide,
        "modes": modes,
    }))
}

/// Lit un fichier de commandes (CSV ou Excel) et devine ses colonnes.
#[tauri::command]
pub async fn lire_commandes(etat: tauri::State<'_, Etat>, fichier: tauri::State<'_, FichierLu>, nom: String, contenu: Vec<u8>)
                            -> Result<Value, String> {
    let brut = import::lire_fichier(&nom, &contenu)
        .map_err(|e| format!("{e}. Enregistrez-le à nouveau en .xlsx ou .csv, puis réessayez."))?;
    if brut.lignes.is_empty() {
        return Err("Ce fichier ne contient aucune ligne.".into());
    }
    let choix = import::deviner_colonnes(&brut.entetes);
    let base = etat.base.lock().map_err(texte)?;
    let resultat = bilan(&base, &brut, &choix)?;
    *fichier.brut.lock().map_err(texte)? = Some(brut);
    Ok(resultat)
}

/// Le bilan refait avec les colonnes choisies par l'utilisateur.
#[tauri::command]
pub async fn colonnes_commandes(etat: tauri::State<'_, Etat>, fichier: tauri::State<'_, FichierLu>,
                                choix: Vec<(String, Option<String>)>) -> Result<Value, String> {
    let lu = fichier.brut.lock().map_err(texte)?;
    let brut = lu.as_ref().ok_or("Aucun fichier lu.")?;
    let base = etat.base.lock().map_err(texte)?;
    bilan(&base, brut, &choix_de(&choix, brut))
}

/// Importe le fichier lu. Base vide ou de démonstration : tout est remplacé. Rend le nombre de lignes importées.
#[tauri::command]
pub async fn importer_commandes(etat: tauri::State<'_, Etat>, fichier: tauri::State<'_, FichierLu>,
                                choix: Vec<(String, Option<String>)>, mode: Option<String>) -> Result<usize, String> {
    let mut lu = fichier.brut.lock().map_err(texte)?;
    let brut = lu.as_ref().ok_or("Aucun fichier lu.")?;
    let base = etat.base.lock().map_err(texte)?;
    let (pretes, _) = import::preparer(brut, &choix_de(&choix, brut), aujourdhui(&base)?);
    let mode = if import::est_demo(&base).map_err(texte)? || base_vide(&base)? { "tout".to_string() } else {
        mode.ok_or("Choisissez quoi faire des lignes déjà en base.")?
    };
    if !import::modes_possibles(&base, &pretes).map_err(texte)?.contains(&mode.as_str()) && mode != "tout" {
        return Err(format!("Mode d'import impossible pour ce fichier : {mode}"));
    }
    let n = import::importer(&base, &pretes, &mode).map_err(texte)?;
    *lu = None;
    Ok(n)
}
