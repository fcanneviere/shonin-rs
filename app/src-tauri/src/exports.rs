//! Tableaux et exports : tableau croisé, lignes facturées, questions posées à l'assistant, et le CSV de n'importe quel tableau.
//! Tout est calculé ici ; la fenêtre affiche et enregistre le fichier.

use chrono::{Datelike, NaiveDate};
use serde_json::{Value, json};

use crate::{Etat, Reponse, texte};

/// L'année en cours jusqu'à la dernière date de la base, et le commercial choisi : le filtre des écrans.
fn filtre_ecran(base: &base::Base, commercial: Option<String>) -> Reponse<base::Filtre> {
    let fin = base.bornes().map_err(texte)?.1;
    let mut f = base::Filtre::periode(NaiveDate::from_ymd_opt(fin.year(), 1, 1).expect("1er janvier"), fin);
    f.commercial = commercial.into_iter().filter(|c| !c.is_empty()).collect();
    Ok(f)
}

/// Les axes proposés, comme la maquette : groupement et commercial seulement s'ils servent.
fn axes(base: &base::Base) -> Reponse<Vec<Value>> {
    let noms = assistant::reponse::noms_connus(base).map_err(texte)?;
    let sert = |cle: &str, sauf: &str| noms.get(cle).is_some_and(|l| l.iter().any(|n| n != sauf));
    Ok(calculs::analyses::AXES.iter()
        .filter(|(a, _)| match *a {
            "groupement" => sert("groupement", calculs::analyses::INDEPENDANTS),
            "commercial" => sert("commercial", calculs::analyses::NON_ATTRIBUE),
            _ => true,
        })
        .map(|(code, libelle)| json!({ "code": code, "libelle": libelle })).collect())
}

/// Tableau croisé des ventes facturées de l'année : un axe en lignes, le temps ou un autre axe en colonnes.
#[tauri::command]
pub async fn croise(etat: tauri::State<'_, Etat>, lignes: String, colonnes: String, mesure: String, commercial: Option<String>)
    -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    let f = filtre_ecran(&base, commercial)?;
    let t = calculs::pages::croise(&base, &f, &lignes, &colonnes, &mesure).map_err(texte)?;
    let nom_colonnes = calculs::pages::TEMPS_CROISE.iter().find(|x| x.0 == colonnes).map_or_else(|| calculs::analyses::nom_axe(&colonnes), |x| x.1);
    let valeur = if mesure == "montant" { "montant HT" } else { "quantité" };
    Ok(json!({
        "axes": axes(&base)?,
        "colonnes": t.colonnes, "lignes": t.lignes, "csv": t.en_csv(),
        "calcul": format!("Tableau croisé · {} × {} · {valeur} · {} · ventes facturées{}",
                          calculs::analyses::nom_axe(&lignes), nom_colonnes, base::du_au(f.debut, f.fin), f.perimetre()),
    }))
}

/// Le détail des lignes, les plus récentes d'abord, comme la maquette. La fenêtre en montre 5 000 ; le CSV les contient toutes.
/// `quoi` : `facturees` (les ventes de l'année), `carnet` (commandé et pas encore facturé, toutes dates)
/// ou `commandes` (commandes passées dans l'année, ou de toutes dates si un numéro est cherché ; `etat` au choix).
#[tauri::command]
pub async fn lignes_detail(etat: tauri::State<'_, Etat>, quoi: String, commercial: Option<String>,
                           etat_commande: Option<String>, numero: Option<String>) -> Reponse<Value> {
    const MONTREES: usize = 5000;
    let base = etat.base.lock().map_err(texte)?;
    let f = filtre_ecran(&base, commercial)?;
    let numero = numero.unwrap_or_default();
    let periode = base::du_au(f.debut, f.fin);
    let mut t = match quoi.as_str() {
        "facturees" => calculs::pages::lignes(&base, &f, "ventes", false, None, ""),
        "carnet" => calculs::pages::lignes(&base, &f, "commandes", true, None, ""),
        "commandes" => calculs::pages::lignes(&base, &f, "commandes", !numero.trim().is_empty(), etat_commande.as_deref(), &numero),
        autre => return Err(format!("lignes inconnues : {autre}")),
    }.map_err(texte)?;
    let colonne = |t: &base::Tableau, nom: &str| t.colonnes.iter().position(|c| c == nom);
    if quoi == "carnet" {
        let i = colonne(&t, "Facturé le").ok_or("colonne « Facturé le » absente")?;
        t.lignes.retain(|l| l[i].is_null());
    }
    let total = t.lignes.len();
    // Pour le détail des commandes : nombre de commandes et montant, comptés avant de retirer la colonne `cle`.
    let legende = match quoi.as_str() {
        "facturees" if total > 999 => format!("{} lignes facturées {periode}, qui composent le chiffre d'affaires", base::milliers(total as f64)),
        "facturees" => format!("{} {periode}", base::nb(total as i64, "ligne")),
        "commandes" => {
            let cle = colonne(&t, "cle").ok_or("colonne cle absente")?;
            let montant = colonne(&t, "Montant HT").ok_or("colonne « Montant HT » absente")?;
            let commandes: std::collections::HashSet<String> = t.lignes.iter().map(|l| l[cle].to_string()).collect();
            let somme: f64 = t.lignes.iter().filter_map(|l| l[montant].as_f64()).sum();
            format!("{}, {}, **{}**", base::nb(commandes.len() as i64, "commande"), base::nb(total as i64, "ligne"), base::euros(somme))
        }
        _ => String::new(),
    };
    // La colonne `cle` repère la commande : elle n'est ni montrée ni exportée.
    if let Some(i) = colonne(&t, "cle") {
        t.colonnes.remove(i);
        t.lignes.iter_mut().for_each(|l| { l.remove(i); });
    }
    let csv = t.en_csv();
    t.lignes.truncate(MONTREES);
    let (quoi_calcul, quand) = match quoi.as_str() {
        "facturees" => ("Lignes facturées", periode.clone()),
        "carnet" => ("Lignes du carnet de commandes", "toutes dates de commande".to_string()),
        _ if !numero.trim().is_empty() => ("Détail des commandes", format!("toutes dates · n° contenant « {} »", numero.trim())),
        _ => ("Détail des commandes", format!("commandes passées {periode}")),
    };
    let etat_calcul = etat_commande.map(|e| format!(" · état {e}")).unwrap_or_default();
    // États proposés : sans dates de livraison connues, une commande est seulement à facturer ou facturée.
    let etats: Vec<&str> = if calculs::analyses::livraisons_connues(&base).map_err(texte)? {
        calculs::analyses::ETATS.to_vec()
    } else {
        vec!["À facturer", "Facturée"]
    };
    Ok(json!({
        "colonnes": t.colonnes, "lignes": t.lignes, "total": total, "tronque": total > MONTREES, "csv": csv,
        "legende": legende, "etats": etats, "entete": format!("Commandes passées {periode}{}", f.perimetre()),
        "calcul": format!("{quoi_calcul} · {quand}{etat_calcul}{}", f.perimetre()),
    }))
}

/// Le journal de l'assistant et ses chiffres de qualité. Le CSV contient tout le détail technique.
#[tauri::command]
pub async fn questions_posees(etat: tauri::State<'_, Etat>) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    let t = assistant::journal::questions(&base).map_err(texte)?;
    let qualite = assistant::journal::qualite(&base).map_err(texte)?;
    Ok(json!({ "colonnes": t.colonnes, "lignes": t.lignes, "csv": t.en_csv(), "qualite": qualite }))
}

/// Le CSV d'un tableau déjà calculé (résultat d'une analyse).
#[tauri::command]
pub fn en_csv(colonnes: Vec<String>, lignes: Vec<Vec<Value>>) -> String {
    base::Tableau { colonnes, lignes }.en_csv()
}

/// Les axes des écrans « Par … », comme la maquette : groupement et commercial seulement s'ils servent.
#[tauri::command]
pub async fn axes_ecran(etat: tauri::State<'_, Etat>) -> Reponse<Vec<Value>> {
    let base = etat.base.lock().map_err(texte)?;
    axes(&base)
}
