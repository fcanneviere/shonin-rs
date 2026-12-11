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

// --- Conditions commerciales ----------------------------------------------------------------

/// Les conditions à modifier, et les listes de la saisie. Avec `client`, seulement les conditions propres à ce client.
/// Chaque condition : son nom comme dans la maquette (« libellé (pour qui) »), si elle est terminée, et ce qu'il faut pour la modifier.
#[tauri::command]
pub async fn conditions_saisies(etat: tauri::State<'_, Etat>, client: Option<String>) -> Reponse<Value> {
    use calculs::conditions::{etat as etat_condition, liste, pour_qui};
    let base = etat.base.lock().map_err(texte)?;
    let jour = aujourdhui(&base)?;
    let tous: Vec<Value> = liste(&base).map_err(texte)?.into_iter()
        .filter(|c| client.as_ref().is_none_or(|n| c.client.as_ref() == Some(n)))
        .map(|c| {
            let pour = if c.client.is_some() { "client" } else if c.groupement.is_some() { "groupement" } else { "tous" };
            let gratuite = c.genre == "gratuite";
            json!({
                "id": c.id, "nom": format!("{} ({})", c.libelle, pour_qui(&c)), "terminee": etat_condition(&c, jour) == "Terminée",
                "saisie": {
                    "id": c.id, "libelle": c.libelle, "pour": pour, "client": c.client, "groupement": c.groupement,
                    "familles": c.familles, "produits": c.produits, "genre": c.genre, "seuil": c.seuil,
                    "remise": if gratuite { None } else { Some(c.remise) }, "offerts": if gratuite { Some(c.offerts) } else { None },
                    "limitee": c.debut.is_some() || c.fin.is_some(), "debut": c.debut.map(|d| d.to_string()), "fin": c.fin.map(|d| d.to_string()),
                    "remarque": c.remarque,
                },
            })
        }).collect();
    let noms = assistant::reponse::noms_connus(&base).map_err(texte)?;
    let tous_noms = |cle: &str| noms.get(cle).cloned().unwrap_or_default();
    let groupements: Vec<String> = tous_noms("groupement").into_iter().filter(|g| g != calculs::analyses::INDEPENDANTS).collect();
    Ok(json!({
        "conditions": tous,
        "genres": calculs::saisies::GENRES_CONDITION.iter().map(|(code, libelle)| json!({ "code": code, "libelle": libelle })).collect::<Vec<_>>(),
        "listes": { "groupements": groupements, "clients": tous_noms("client"), "familles": tous_noms("famille"), "produits": tous_noms("produit") },
        "aujourdhui": jour.to_string(),
    }))
}

#[derive(Deserialize)]
pub struct ConditionSaisie {
    #[serde(default)]
    id: i64,
    libelle: String,
    /// tous, groupement ou client.
    pour: String,
    client: Option<String>,
    groupement: Option<String>,
    #[serde(default)]
    familles: Vec<String>,
    #[serde(default)]
    produits: Vec<String>,
    genre: String,
    seuil: Option<f64>,
    remise: Option<f64>,
    offerts: Option<f64>,
    #[serde(default)]
    limitee: bool,
    debut: Option<NaiveDate>,
    fin: Option<NaiveDate>,
    remarque: Option<String>,
}

/// Ajoute une condition, ou remplace celle qui porte cet identifiant.
#[tauri::command]
pub async fn enregistrer_condition(etat: tauri::State<'_, Etat>, condition: ConditionSaisie) -> Reponse<i64> {
    use calculs::saisies::Pour;
    let s = condition;
    let pour = match s.pour.as_str() {
        "groupement" => Pour::Groupement,
        "client" => Pour::Client,
        _ => Pour::Tous,
    };
    let c = calculs::conditions::Condition {
        id: s.id, libelle: s.libelle, client: s.client, groupement: s.groupement, familles: s.familles, produits: s.produits, genre: s.genre,
        seuil: s.seuil.unwrap_or(0.0), remise: s.remise.unwrap_or(0.0), offerts: s.offerts.unwrap_or(0.0), debut: s.debut, fin: s.fin,
        remarque: s.remarque,
    };
    if let Some(manque) = calculs::saisies::controler_condition(&c, pour, s.limitee) {
        return Err(manque.into());
    }
    let base = etat.base.lock().map_err(texte)?;
    calculs::saisies::enregistrer_condition(&base, &c, pour, s.limitee).map_err(texte)
}

// --- Fiches produits et argumentaire ---------------------------------------------------------

const CHAMPS_PRODUIT: [&str; 13] = ["reference", "famille", "conditionnement", "prix", "plancher", "cout", "rupture", "origine", "conservation",
                                    "allergenes", "labels", "presentation", "caracteristiques"];

/// Ce qu'il faut pour saisir la fiche d'un produit (`nom` absent : nouveau produit) : la fiche et l'argumentaire actuels,
/// s'il est au catalogue, et les listes de la saisie (familles connues, leviers).
#[tauri::command]
pub async fn fiche_produit_saisie(etat: tauri::State<'_, Etat>, nom: Option<String>) -> Reponse<Value> {
    let base = etat.base.lock().map_err(texte)?;
    let mut fiche = json!({ "produit": nom.clone().unwrap_or_default() });
    for c in CHAMPS_PRODUIT {
        fiche[c] = Value::Null;
    }
    let mut arguments = Vec::new();
    let mut au_catalogue = false;
    if let Some(n) = &nom {
        let t = base.requete(&format!("SELECT {} FROM catalogue WHERE produit = ?", CHAMPS_PRODUIT.join(", ")), &[Box::new(n.clone())]).map_err(texte)?;
        if let Some(l) = t.lignes.first() {
            au_catalogue = true;
            for (i, c) in CHAMPS_PRODUIT.iter().enumerate() {
                fiche[*c] = l[i].clone();
            }
        }
        let a = base.requete("SELECT levier, caracteristique, avantage, preuve FROM arguments WHERE produit = ? ORDER BY rang", &[Box::new(n.clone())])
            .map_err(texte)?;
        arguments = a.lignes.iter().map(|l| json!({ "levier": l[0], "caracteristique": l[1], "avantage": l[2], "preuve": l[3] })).collect();
    }
    let noms = assistant::reponse::noms_connus(&base).map_err(texte)?;
    Ok(json!({
        "fiche": fiche, "arguments": arguments, "au_catalogue": au_catalogue,
        "familles": noms.get("famille").cloned().unwrap_or_default(), "leviers": calculs::saisies::LEVIERS,
    }))
}

#[derive(Deserialize)]
pub struct FicheSaisie {
    produit: String,
    reference: Option<String>,
    famille: Option<String>,
    conditionnement: Option<String>,
    prix: Option<f64>,
    plancher: Option<f64>,
    cout: Option<f64>,
    rupture: Option<NaiveDate>,
    origine: Option<String>,
    conservation: Option<String>,
    allergenes: Option<String>,
    labels: Option<String>,
    presentation: Option<String>,
    caracteristiques: Option<String>,
}

#[derive(Deserialize)]
pub struct ArgumentSaisi {
    levier: Option<String>,
    caracteristique: Option<String>,
    avantage: Option<String>,
    preuve: Option<String>,
}

/// Enregistre la fiche et l'argumentaire d'un produit. `nouveau` : il ne doit pas déjà être au catalogue.
/// Rend le nom enregistré, rapproché d'un produit déjà connu s'il est écrit autrement.
#[tauri::command]
pub async fn enregistrer_produit(etat: tauri::State<'_, Etat>, fiche: FicheSaisie, arguments: Vec<ArgumentSaisi>, nouveau: bool) -> Reponse<String> {
    use calculs::saisies::{Argument, FicheProduit, controler_produit, nom_produit};
    let base = etat.base.lock().map_err(texte)?;
    let f = fiche;
    let produit = if nouveau { nom_produit(&base, &f.produit).map_err(texte)? } else { f.produit.trim().to_string() };
    let fiche = FicheProduit {
        produit, reference: f.reference, famille: f.famille, conditionnement: f.conditionnement, prix: f.prix, plancher: f.plancher, cout: f.cout,
        rupture: f.rupture, origine: f.origine, conservation: f.conservation, allergenes: f.allergenes, labels: f.labels,
        presentation: f.presentation, caracteristiques: f.caracteristiques,
    };
    if let Some(manque) = controler_produit(&base, &fiche, nouveau).map_err(texte)? {
        return Err(manque);
    }
    let arguments: Vec<Argument> = arguments.into_iter()
        .map(|a| Argument { levier: a.levier, caracteristique: a.caracteristique, avantage: a.avantage, preuve: a.preuve }).collect();
    calculs::saisies::enregistrer_produit(&base, &fiche, &arguments).map_err(texte)?;
    Ok(fiche.produit)
}

/// Retire un produit du catalogue : sa fiche et ses arguments. Ses ventes restent.
#[tauri::command]
pub async fn retirer_du_catalogue(etat: tauri::State<'_, Etat>, produit: String) -> Reponse<()> {
    let base = etat.base.lock().map_err(texte)?;
    calculs::saisies::retirer_du_catalogue(&base, &produit).map_err(texte)
}

// --- Fiches clients -------------------------------------------------------------------------

/// Ce qu'il faut pour saisir la fiche d'un client (`nom` absent : nouveau prospect) : ses champs, sa position, ses interlocuteurs,
/// incidents et concurrents, et les listes de la saisie.
#[tauri::command]
pub async fn fiche_client_saisie(etat: tauri::State<'_, Etat>, nom: Option<String>) -> Reponse<Value> {
    use calculs::saisies::{ETAPES, MONTANTS_FICHE, ROLES, TEXTES_FICHE, TYPES_INCIDENT};
    let base = etat.base.lock().map_err(texte)?;
    let client = nom.clone().unwrap_or_default();
    let mut valeurs = serde_json::Map::new();
    let mut position = String::new();
    let t = base.requete(&format!("SELECT {}, {}, latitude, longitude FROM clients WHERE nom = ?", TEXTES_FICHE.join(", "), MONTANTS_FICHE.join(", ")),
                         &[Box::new(client.clone())]).map_err(texte)?;
    for (i, c) in TEXTES_FICHE.iter().chain(&MONTANTS_FICHE).enumerate() {
        valeurs.insert(c.to_string(), t.lignes.first().map_or(Value::Null, |l| l[i].clone()));
    }
    if let Some(l) = t.lignes.first() {
        let n = TEXTES_FICHE.len() + MONTANTS_FICHE.len();
        if let (Some(lat), Some(lon)) = (l[n].as_f64(), l[n + 1].as_f64()) && (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) {
            position = format!("{lat:.5}, {lon:.5}");
        }
    }
    let lignes = |sql: &str| -> Reponse<Vec<Value>> {
        let t = base.requete(sql, &[Box::new(client.clone())]).map_err(texte)?;
        Ok(t.lignes.iter().map(|l| Value::Object(t.colonnes.iter().cloned().zip(l.iter().cloned()).collect())).collect())
    };
    let contacts = lignes("SELECT nom, fonction, role, telephone, email FROM contacts WHERE client = ? ORDER BY rang")?;
    let incidents = lignes("SELECT date_incident::VARCHAR AS date_incident, type, produit, description, regle FROM incidents WHERE client = ? \
                            ORDER BY date_incident DESC, id DESC")?;
    let concurrence = lignes("SELECT concurrent, gammes, atout, remarque FROM concurrence WHERE client = ? ORDER BY rang")?;
    let noms = assistant::reponse::noms_connus(&base).map_err(texte)?;
    let sauf = |cle: &str, retire: &str| -> Vec<String> { noms.get(cle).into_iter().flatten().filter(|n| *n != retire).cloned().collect() };
    let types: Vec<String> = base.requete("SELECT DISTINCT type FROM clients WHERE type IS NOT NULL ORDER BY 1", &[]).map_err(texte)?
        .lignes.iter().filter_map(|l| l[0].as_str().map(String::from)).collect();
    Ok(json!({
        "nom": client, "valeurs": valeurs, "position": position, "contacts": contacts, "incidents": incidents, "concurrence": concurrence,
        "listes": {
            "groupements": sauf("groupement", calculs::analyses::INDEPENDANTS), "commerciaux": sauf("commercial", calculs::analyses::NON_ATTRIBUE),
            "types": types, "etapes": ETAPES, "roles": ROLES, "types_incident": TYPES_INCIDENT, "produits": noms.get("produit").cloned().unwrap_or_default(),
        },
        "aujourdhui": aujourdhui(&base)?.to_string(),
    }))
}

/// Enregistre la fiche d'un client. `nouveau` : un prospect qui ne doit pas déjà exister. Rend le nom enregistré.
#[tauri::command]
pub async fn enregistrer_fiche_client(etat: tauri::State<'_, Etat>, nom: String, valeurs: serde_json::Map<String, Value>, position: String,
                                      nouveau: bool) -> Reponse<String> {
    let base = etat.base.lock().map_err(texte)?;
    if let Some(manque) = calculs::saisies::controler_fiche_client(&base, &nom, &valeurs, &position, nouveau).map_err(texte)? {
        return Err(manque);
    }
    let jour = aujourdhui(&base)?;
    calculs::saisies::enregistrer_fiche_client(&base, &nom, &valeurs, &position, jour).map_err(texte)?;
    Ok(nom.trim().to_string())
}

/// Remplace les interlocuteurs, les incidents ou les concurrents d'un client. Rend le nombre de lignes gardées.
#[tauri::command]
pub async fn remplacer_lignes_client(etat: tauri::State<'_, Etat>, client: String, table: String, lignes: Vec<serde_json::Map<String, Value>>)
                                     -> Reponse<usize> {
    let base = etat.base.lock().map_err(texte)?;
    match table.as_str() {
        "contacts" => calculs::saisies::remplacer_contacts(&base, &client, &lignes),
        "incidents" => calculs::saisies::remplacer_incidents(&base, &client, &lignes),
        "concurrence" => calculs::saisies::remplacer_concurrence(&base, &client, &lignes),
        autre => return Err(format!("table inconnue : {autre}")),
    }.map_err(texte)
}
