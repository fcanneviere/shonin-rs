// En version finale, pas de console noire derrière la fenêtre.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! La fenêtre Shonin : l'interface demande, Rust calcule sur la base du poste.
//! Aucun port n'est ouvert : l'interface appelle ces commandes de l'intérieur du programme.

mod conversation;
mod fiches;
mod imports;
mod modele;
mod saisies;
mod exports;
mod sauvegardes;
mod supports;
mod tournees;

use std::path::PathBuf;
use std::sync::Mutex;

use base::{Base, ToSql};
use calculs::{Options, ecrans};
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use serde_json::{Value, json};

/// La base du poste. Une seule connexion, prise à tour de rôle.
pub struct Etat {
    pub base: Mutex<Base>,
    /// Le fichier de la base : les sauvegardes le ferment, le copient et le rouvrent.
    pub chemin: PathBuf,
}

type Reponse<T> = Result<T, String>;

pub fn texte(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// `%LOCALAPPDATA%\Shonin\shonin.duckdb`, ou `SHONIN_BASE`.
fn chemin_base() -> PathBuf {
    std::env::var_os("SHONIN_BASE").map(PathBuf::from).unwrap_or_else(|| {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        local.join("Shonin").join("shonin.duckdb")
    })
}

/// La date du jour, lue une fois par demande. Une base de démonstration reste à la date de ses données.
pub fn aujourdhui(base: &Base) -> Reponse<NaiveDate> {
    let demo = base.parametre("jour_demo").map_err(texte)?;
    Ok(demo
        .and_then(|j| NaiveDate::parse_from_str(&j, "%Y-%m-%d").ok())
        .unwrap_or_else(|| chrono::Local::now().date_naive()))
}

/// Le commercial qui utilise le poste (réglage « commercial », comme la maquette).
pub fn moi(base: &Base) -> Reponse<String> {
    let nom = base.parametre("commercial").map_err(texte)?;
    let demo = base.parametre("jour_demo").map_err(texte)?.is_some();
    Ok(nom.unwrap_or_else(|| if demo { "Claire Morel".into() } else { String::new() }))
}

/// Tout ce que l'interface affiche.
#[tauri::command]
async fn donnees(etat: tauri::State<'_, Etat>) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    let jour = aujourdhui(&base)?;
    let mut d = ecrans::donnees(&base, jour, &moi(&base)?, false).map_err(texte)?;
    // La ligne « Calcul » du chiffre d'affaires de l'année, tel que Rust l'a calculé.
    let annee = base::Filtre::periode(NaiveDate::from_ymd_opt(jour.year(), 1, 1).expect("1er janvier"), jour);
    let o = Options { aujourdhui: Some(jour), ..Options::default() };
    d["chiffre_affaires"]["calcul"] = Value::String(calculs::lancer(&base, "chiffre_affaires", &annee, &o).map_err(texte)?.calcul);
    d["depart"] = Value::String(base.parametre("depart").map_err(texte)?.unwrap_or_default());
    // Données fictives, effacées au premier import des commandes : les autres imports attendent ce moment.
    d["demo"] = Value::Bool(import::est_demo(&base).map_err(texte)?);
    Ok(d)
}

/// La préparation de la visite d'un client, calculée quand l'interface l'affiche.
#[tauri::command]
async fn preparation(etat: tauri::State<'_, Etat>, client: String) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    let jour = aujourdhui(&base)?;
    ecrans::preparation(&base, jour, &client).map_err(texte)
}

fn visites(base: &Base) -> Reponse<Value> {
    let t = base.requete("SELECT * FROM visites ORDER BY date_visite, id", &[]).map_err(texte)?;
    Ok(Value::Array(ecrans::objets(&t)))
}

#[derive(Deserialize)]
struct Note {
    client: String,
    genre: String,
    compte_rendu: String,
    action: Option<String>,
    echeance: Option<NaiveDate>,
}

/// Note une visite faite aujourd'hui. Une visite prévue ce jour chez ce client, sans compte rendu, est complétée ;
/// sinon une visite est ajoutée. Rend toutes les visites.
#[tauri::command]
async fn noter_visite(etat: tauri::State<'_, Etat>, note: Note) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    let jour = aujourdhui(&base)?;
    let compte_rendu = note.compte_rendu.trim().to_string();
    if compte_rendu.is_empty() {
        return Err("Le compte rendu est vide.".into());
    }
    let action = note.action.map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
    let echeance = if action.is_some() { note.echeance } else { None };
    let moi = Some(moi(&base)?).filter(|m| !m.is_empty());
    let prevue = base
        .requete("SELECT id FROM visites WHERE client = ? AND date_visite = ? AND compte_rendu IS NULL ORDER BY id LIMIT 1",
                 &[Box::new(note.client.clone()), Box::new(jour)])
        .map_err(texte)?
        .lignes
        .first()
        .and_then(|l| l[0].as_i64());
    let communs: Vec<Box<dyn ToSql>> =
        vec![Box::new(note.genre), Box::new(compte_rendu), Box::new(action), Box::new(echeance), Box::new(moi)];
    match prevue {
        Some(id) => {
            let mut v = communs;
            v.push(Box::new(id));
            base.executer("UPDATE visites SET type = ?, compte_rendu = ?, action = ?, echeance = ?, action_faite = false,
                           commercial = coalesce(?, commercial) WHERE id = ?", &v)
        }
        None => {
            let mut v: Vec<Box<dyn ToSql>> = vec![Box::new(note.client.clone()), Box::new(jour)];
            v.extend(communs);
            v.push(Box::new(note.client));
            base.executer("INSERT INTO visites (client, date_visite, type, compte_rendu, action, echeance, commercial, contact)
                           VALUES (?, ?, ?, ?, ?, ?, ?, (SELECT contact FROM clients WHERE nom = ?))", &v)
        }
    }
    .map_err(texte)?;
    visites(&base)
}

/// Marque faite (ou à faire) l'action promise lors d'une visite. Rend toutes les visites.
#[tauri::command]
async fn action_faite(etat: tauri::State<'_, Etat>, id: i64, faite: bool) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    base.executer("UPDATE visites SET action_faite = ? WHERE id = ?", &[Box::new(faite), Box::new(id)]).map_err(texte)?;
    visites(&base)
}

#[derive(Deserialize)]
struct Demande {
    outil: String,
    /// Sans période : l'année en cours, jusqu'à la dernière date de la base.
    debut: Option<NaiveDate>,
    fin: Option<NaiveDate>,
    #[serde(default)]
    client: Vec<String>,
    #[serde(default)]
    groupement: Vec<String>,
    #[serde(default)]
    commercial: Vec<String>,
    #[serde(default)]
    produit: Vec<String>,
    #[serde(default)]
    options: Value,
}

/// Lance une analyse, comme l'assistant : résultat et ligne « Calcul ».
#[tauri::command]
async fn analyse(etat: tauri::State<'_, Etat>, demande: Demande) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    let derniere = base.bornes().map_err(texte)?.1;
    let debut = demande.debut.unwrap_or_else(|| NaiveDate::from_ymd_opt(derniere.year(), 1, 1).expect("1er janvier"));
    let mut f = base::Filtre::periode(debut, demande.fin.unwrap_or(derniere));
    f.client = demande.client;
    f.groupement = demande.groupement;
    f.commercial = demande.commercial;
    f.produit = demande.produit;
    let jour = aujourdhui(&base)?;
    // Pages qui ne sont pas des outils de l'assistant : équipe, conditions (toutes, ou d'un client).
    let (resultat, calcul) = match demande.outil.as_str() {
        "equipe" => calculs::pages::equipe(&base, &f, jour).map_err(texte)?,
        "conditions" => {
            let terminees = demande.options.get("terminees").and_then(Value::as_bool).unwrap_or(false);
            calculs::pages::toutes_les_conditions(&base, jour, terminees).map_err(texte)?
        }
        "conditions_client" => {
            let client = f.client.first().ok_or("conditions_client : client manquant")?.clone();
            calculs::pages::conditions_client(&base, &client, jour).map_err(texte)?
        }
        // Bilan d'une opération choisie dans Produits > Opérations : ses dates et ses produits, toute l'équipe (comme la maquette).
        "operation" => {
            let id = demande.options.get("id").and_then(Value::as_i64).ok_or("operation : identifiant manquant")?;
            let o = calculs::suivi::liste_operations(&base).map_err(texte)?.into_iter().find(|o| o.id == id)
                .ok_or("Cette opération n'existe plus.")?;
            let calcul = format!("Bilan de l'opération : {} · {} · produits de l'opération · toute l'équipe", o.libelle, base::du_au(o.debut, o.fin));
            (calculs::suivi::bilan_operation(&base, &o).map_err(texte)?, calcul)
        }
        outil => {
            let mut o = if demande.options.is_object() { Options::depuis_json(&demande.options).map_err(texte)? } else { Options::default() };
            o.aujourdhui = Some(jour);
            let r = calculs::lancer(&base, outil, &f, &o).map_err(texte)?;
            (r.resultat, r.calcul)
        }
    };
    let tableau = resultat.tableau.map(|t| json!({ "colonnes": t.colonnes, "lignes": t.lignes }));
    Ok(json!({
        "titre": resultat.titre, "texte": resultat.texte, "tableau": tableau,
        "graphique": resultat.graphique, "calcul": calcul,
    }))
}

/// La liste du catalogue : tous les produits, vendus ou au catalogue, avec leurs ventes des 12 derniers mois (toute l'équipe).
#[tauri::command]
async fn catalogue(etat: tauri::State<'_, Etat>) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    let jour = aujourdhui(&base)?;
    let t = calculs::catalogue::liste(&base, &base::Filtre::periode(jour, jour), jour).map_err(texte)?;
    // Les 12 derniers mois de la base, comme la liste.
    let fin = base.bornes().map_or(jour, |b| b.1);
    let debut = base::il_y_a_un_an(fin) + chrono::Duration::days(1);
    Ok(json!({
        "colonnes": t.colonnes, "lignes": t.lignes,
        "calcul": format!("Catalogue · {} · ventes {} · toute l'équipe", base::nb(t.lignes.len() as i64, "produit"), base::du_au(debut, fin)),
    }))
}

/// La page d'un produit : fiche, argumentaire, ventes des 12 derniers mois face aux 12 d'avant (toute l'équipe).
#[tauri::command]
async fn produit(etat: tauri::State<'_, Etat>, nom: String) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    let mut p = calculs::catalogue::page_produit(&base, &nom).map_err(texte)?;
    let v = &p["ventes"];
    let periode = |c: &str| v[c].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
    if let (Some(d), Some(f)) = (periode("debut"), periode("fin")) {
        p["calcul"] = json!(format!("Fiche produit · {nom} · ventes {} · toute l'équipe", base::du_au(d, f)));
    }
    Ok(p)
}

/// Réglages enregistrés dans la base.
#[tauri::command]
async fn regler(etat: tauri::State<'_, Etat>, cle: String, valeur: Option<String>) -> Reponse<()> {
    if !["commercial", "depart"].contains(&cle.as_str()) {
        return Err(format!("réglage inconnu : {cle}"));
    }
    let valeur = valeur.as_deref().map(str::trim).filter(|v| !v.is_empty());
    if cle == "depart" && valeur.is_some_and(|v| calculs::tournee::lire_position(v).is_none()) {
        return Err("Position illisible. Écrivez la latitude puis la longitude, séparées par une virgule : 47.21840, -1.55360.".into());
    }
    let base = etat.base.lock().map_err(texte)?;
    base.regler(&cle, valeur).map_err(texte)
}

fn main() {
    let chemin = chemin_base();
    // Copie du jour, base fermée, à côté de la base (dossier « sauvegardes »).
    let dossier = sauvegardes::dossier(&chemin);
    if let Err(e) = base::sauvegarde::sauvegarder(&chemin, &dossier, chrono::Local::now().date_naive(), base::sauvegarde::GARDER) {
        eprintln!("La sauvegarde du jour n'a pas pu se faire dans {} : {e}", dossier.display());
    }
    let base = match Base::ouvrir(&chemin, true) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("La base {} n'a pas pu s'ouvrir : {e}", chemin.display());
            std::process::exit(1);
        }
    };
    tauri::Builder::default()
        .manage(Etat { base: Mutex::new(base), chemin })
        .manage(modele::Modele::demarrer())
        .manage(conversation::Conversation::default())
        .manage(imports::FichierLu::default())
        .manage(fiches::FichierLu::default())
        // Les supports de visite, servis à leur fenêtre et enregistrés par elle (voir `supports`).
        .register_uri_scheme_protocol("support", |ctx, requete| match supports::dossier_supports(ctx.app_handle()) {
            Some(dossier) => supports::protocole(&dossier, &requete),
            None => tauri::http::Response::builder().status(500).body(b"Dossier Documents introuvable.".to_vec()).expect("réponse valide"),
        })
        .invoke_handler(tauri::generate_handler![
            donnees, preparation, noter_visite, action_faite, analyse, regler, catalogue, produit,
            conversation::question, conversation::choisir, conversation::proposer, conversation::effacer,
            conversation::etat_assistant, conversation::outils_simples, conversation::choisir_outil,
            tournees::tournee, tournees::prevoir_tournee,
            imports::lire_commandes, imports::colonnes_commandes, imports::importer_commandes,
            fiches::lire_fiches, fiches::revoir_fiches, fiches::importer_fiches,
            sauvegardes::sauvegarder_maintenant, sauvegardes::sauvegardes, sauvegardes::restaurer_copie,
            saisies::noms_connus, saisies::enregistrer_operation, saisies::supprimer,
            saisies::objectifs, saisies::objectif_un_an_avant, saisies::enregistrer_objectif,
            saisies::conditions_saisies, saisies::enregistrer_condition,
            saisies::fiche_produit_saisie, saisies::enregistrer_produit, saisies::retirer_du_catalogue,
            saisies::fiche_client_saisie, saisies::enregistrer_fiche_client, saisies::remplacer_lignes_client,
            exports::croise, exports::lignes_detail, exports::questions_posees, exports::en_csv, exports::axes_ecran,
            supports::support_visite, supports::copie_pour_le_client, supports::plan_support, supports::appliquer_plan_support,
            supports::demande_plan_support
        ])
        .run(tauri::generate_context!())
        .expect("la fenêtre Shonin n'a pas pu s'ouvrir");
}
