//! Saisies de la fenêtre : opérations commerciales, objectifs, et suppression d'un élément saisi.
//! Les contrôles et l'écriture sont dans `calculs::saisies` ; ici, on traduit pour l'écran.

use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Value, json};

use calculs::suivi::{Objectif, PART_PROJECTION, PORTEES};

use crate::{Etat, Reponse, aujourdhui, texte};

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

// --- Objectifs -----------------------------------------------------------------------------

/// Page des objectifs : les groupes de la maquette, les périodes proposées, les listes de la saisie et le texte d'aide.
/// Avec un commercial, seulement les objectifs sans commercial ou à son nom.
#[tauri::command]
pub async fn objectifs(etat: tauri::State<'_, Etat>, commercial: Option<String>) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    let jour = aujourdhui(&base)?;
    let groupes = calculs::pages::objectifs(&base, jour, commercial.as_deref()).map_err(texte)?;
    let periodes: Vec<Value> = calculs::pages::periodes_objectif(jour).into_iter()
        .map(|(nom, debut, fin)| json!({ "nom": nom, "debut": debut.to_string(), "fin": fin.to_string() })).collect();
    // Les listes de la saisie, comme la maquette : sans « Non attribué » ni « Indépendants » ; groupements et commerciaux
    // seulement s'ils servent (au moins un client en a un).
    let noms = assistant::reponse::noms_connus(&base).map_err(texte)?;
    let sauf = |cle: &str, retire: &str| -> Vec<String> { noms.get(cle).into_iter().flatten().filter(|n| *n != retire).cloned().collect() };
    let commerciaux = sauf("commercial", calculs::analyses::NON_ATTRIBUE);
    let groupements = sauf("groupement", calculs::analyses::INDEPENDANTS);
    let types: Vec<String> = base.requete("SELECT DISTINCT type FROM clients WHERE type IS NOT NULL ORDER BY 1", &[]).map_err(texte)?
        .lignes.iter().filter_map(|l| l[0].as_str().map(String::from)).collect();
    let tous = |cle: &str| noms.get(cle).cloned().unwrap_or_default();
    let aide = format!(
        "Chaque objectif a sa période et son périmètre : les filtres de l'écran ne s'appliquent pas, sauf celui du commercial. \
         « Attendu à ce jour » suit la saison moyenne des ventes des deux années précédentes. La projection prolonge le réalisé \
         selon cette même saison, à partir de {} % de l'objectif attendu ; le carnet de commandes n'y est pas ajouté. \
         Les objectifs fixés par la direction s'importent : Réglages > Objectifs.",
        (PART_PROJECTION * 100.0).round()
    );
    Ok(json!({
        "groupes": groupes, "periodes": periodes, "aide": aide,
        "mesures": calculs::suivi::MESURES.iter().map(|(code, libelle)| json!({ "code": code, "libelle": libelle })).collect::<Vec<_>>(),
        "avec_groupements": !groupements.is_empty(), "avec_commerciaux": !commerciaux.is_empty(),
        "listes": { "commerciaux": commerciaux, "types": types, "groupements": groupements, "familles": tous("famille"),
                    "produits": tous("produit"), "villes": tous("ville"), "clients": tous("client") },
    }))
}

#[derive(Deserialize)]
pub struct ObjectifSaisie {
    #[serde(default)]
    id: i64,
    libelle: String,
    debut: Option<NaiveDate>,
    fin: Option<NaiveDate>,
    mesure: String,
    cible: Option<f64>,
    #[serde(default)]
    commerciaux: Vec<String>,
    #[serde(default)]
    types: Vec<String>,
    #[serde(default)]
    groupements: Vec<String>,
    #[serde(default)]
    familles: Vec<String>,
    #[serde(default)]
    produits: Vec<String>,
    #[serde(default)]
    villes: Vec<String>,
    #[serde(default)]
    clients: Vec<String>,
}

const OBJECTIF_INCOMPLET: &str = "Indiquez le nom, la cible et les deux dates de la période.";

impl ObjectifSaisie {
    /// L'objectif saisi, ou le message de la maquette s'il manque une date.
    fn objectif(self) -> Result<Objectif, String> {
        let (Some(debut), Some(fin)) = (self.debut, self.fin) else { return Err(OBJECTIF_INCOMPLET.into()) };
        let mut portees: [Vec<String>; 7] = Default::default();
        for (i, p) in PORTEES.iter().enumerate() {
            portees[i] = match *p {
                "commerciaux" => self.commerciaux.clone(),
                "types" => self.types.clone(),
                "groupements" => self.groupements.clone(),
                "familles" => self.familles.clone(),
                "produits" => self.produits.clone(),
                "villes" => self.villes.clone(),
                _ => self.clients.clone(),
            };
        }
        Ok(Objectif { id: self.id, libelle: self.libelle, debut, fin, mesure: self.mesure, cible: self.cible.unwrap_or(0.0), portees })
    }
}

/// « Même périmètre, un an plus tôt sur la période entière : … », pendant la saisie. Rien si les données ne couvrent pas cette période.
#[tauri::command]
pub async fn objectif_un_an_avant(etat: tauri::State<'_, Etat>, objectif: ObjectifSaisie) -> Reponse<Option<String>> {
    let Ok(mut o) = objectif.objectif() else { return Ok(None) };
    if o.debut > o.fin || !calculs::suivi::MESURES.iter().any(|m| m.0 == o.mesure) {
        return Ok(None);
    }
    if o.mesure == "visites" {
        o.portees[PORTEES.iter().position(|p| *p == "familles").unwrap()].clear();
        o.portees[PORTEES.iter().position(|p| *p == "produits").unwrap()].clear();
    }
    let base = etat.base.lock().map_err(texte)?;
    let jour = aujourdhui(&base)?;
    let avant = calculs::suivi::un_an_avant(&base, &o, 1, jour).map_err(texte)?;
    Ok(avant.map(|v| format!("Même périmètre, un an plus tôt sur la période entière : {}.", calculs::suivi::forme(&o.mesure, v))))
}

/// Ajoute un objectif, ou remplace celui qui porte cet identifiant.
#[tauri::command]
pub async fn enregistrer_objectif(etat: tauri::State<'_, Etat>, objectif: ObjectifSaisie) -> Reponse<i64> {
    let o = objectif.objectif()?;
    if let Some(manque) = calculs::saisies::controler_objectif(&o) {
        return Err(manque.into());
    }
    let base = etat.base.lock().map_err(texte)?;
    calculs::saisies::enregistrer_objectif(&base, &o).map_err(texte)
}
