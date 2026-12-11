//! Les autres imports dans la fenêtre (fiches clients, interlocuteurs, catalogue, arguments, encours, incidents, concurrence,
//! visites, objectifs, conditions), comme la page Importer de la maquette : lire le fichier, vérifier les colonnes, voir le bilan, importer.
//! Le fichier lu reste ici entre deux étapes ; l'interface n'envoie que ses choix.

use std::collections::BTreeSet;
use std::sync::Mutex;

use base::{Base, euros, jour, nb};
use chrono::NaiveDate;
use import::fiches::{self, LEVIERS, Pretes, ROLES, Sorte, Valeur, Vue};
use import::{Brut, Choix};
use serde_json::{Value, json};

use crate::{Etat, aujourdhui, texte};

/// Le dernier fichier lu, en attente d'import, et sa sorte.
#[derive(Default)]
pub struct FichierLu {
    lu: Mutex<Option<(Sorte, Brut)>>,
}

/// Ce que dit la page avant le choix du fichier.
fn consigne(sorte: Sorte) -> &'static str {
    match sorte {
        Sorte::Clients => "Une ligne par client : nom, code, type, groupement, adresse, contact, commercial, potentiel, étape des prospects… \
                           Seul le nom est obligatoire.",
        Sorte::Contacts => "Une ligne par personne : client, nom, fonction, rôle dans l'achat (Décideur, Acheteur, Utilisateur, Autre), \
                            téléphone, e-mail. Le client et le nom sont obligatoires.",
        Sorte::Produits => "Une ligne par produit : nom, référence, famille, conditionnement, prix tarif, prix plancher, coût unitaire, \
                            date de fin de rupture, origine, conservation, allergènes, labels, présentation, caractéristiques. \
                            Seul le nom est obligatoire.",
        Sorte::Arguments => "Une ligne par argument : produit, levier (Sécurité, Orgueil, Nouveauté, Confort, Argent, Sympathie ou Écologie), \
                             caractéristique, avantage pour le client, preuve. Le produit et l'avantage sont obligatoires.",
        Sorte::Factures => "L'échéancier de votre logiciel de comptabilité : une ligne par facture non réglée, avec le client, l'échéance \
                            et le reste dû. Il remplace le précédent : importez-le chaque semaine, ou avant une tournée.",
        Sorte::Incidents => "Réclamations, litiges, retards de livraison : une ligne par incident, avec le client et la date. Types : \
                             Réclamation, Litige, Retard de livraison, Erreur de livraison, Qualité, Rupture, Autre. Réglé : oui, X, clos ou réglé.",
        Sorte::Concurrence => "Une ligne par client et par concurrent : chez qui il achète, quels produits, et pourquoi.",
        Sorte::Visites => "Les visites d'un autre poste, pour les réunir. Une visite déjà en base, même client, même jour, même type et \
                           même commercial, est remplacée : réimporter le même fichier ne double rien.",
        Sorte::Objectifs => "Les objectifs fixés par la direction : une ligne par objectif, avec son nom, ses dates, sa mesure (CA, quantité, \
                             clients ou visites) et sa cible. Pour le périmètre, plusieurs valeurs dans une cellule se séparent par « ; ». \
                             Un objectif déjà en base avec le même nom, les mêmes dates et le même commercial est remplacé.",
        Sorte::Conditions => "Une ligne par condition : son nom, le client ou le groupement (vides : tous les clients), les familles ou les \
                              produits (vides : toute la gamme ; plusieurs valeurs séparées par « ; »), le type, le seuil, la remise ou les \
                              unités offertes, les dates. Type : quantité, montant, ou unités gratuites ; « 12+1 » dans la colonne Type donne \
                              aussi le seuil et les unités offertes. Une condition déjà en base avec le même nom, pour le même client ou le \
                              même groupement, est remplacée.",
    }
}

fn titre(sorte: Sorte) -> &'static str {
    match sorte {
        Sorte::Clients => "Fiches clients",
        Sorte::Contacts => "Interlocuteurs",
        Sorte::Produits => "Catalogue produits",
        Sorte::Arguments => "Arguments de vente",
        Sorte::Factures => "Encours clients",
        Sorte::Incidents => "Incidents",
        Sorte::Concurrence => "Concurrence",
        Sorte::Visites => "Visites",
        Sorte::Objectifs => "Objectifs",
        Sorte::Conditions => "Conditions commerciales",
    }
}

/// Pourquoi une ligne est ignorée : une colonne obligatoire vide ou illisible.
fn motif_ignorees(sorte: Sorte) -> String {
    match sorte {
        Sorte::Clients => "nom du client vide.".into(),
        Sorte::Contacts => "client ou nom vide.".into(),
        Sorte::Produits => "nom du produit vide.".into(),
        Sorte::Arguments => "produit ou avantage vide.".into(),
        Sorte::Conditions => "nom, type ou seuil manquant ou illisible, remise hors de 0 à 100 %, unités offertes absentes, client et \
                              groupement à la fois, ou fin avant le début."
            .into(),
        _ => {
            let obligatoires: Vec<String> = sorte.colonnes().iter().filter(|c| c.obligatoire).map(|c| c.libelle.to_lowercase()).collect();
            format!("{} vide ou illisible.", obligatoires.join(", "))
        }
    }
}

/// « 1 ligne ignorée », « 3 lignes ignorées ».
fn ignorees(n: usize) -> String {
    format!("{} ignorée{}", nb(n as i64, "ligne"), if n > 1 { "s" } else { "" })
}

/// Ce qui arrive aux données déjà en base.
fn regle(sorte: Sorte) -> Option<&'static str> {
    match sorte {
        Sorte::Clients | Sorte::Produits => Some("Les fiches existantes sont complétées. Une cellule vide n'efface rien."),
        Sorte::Contacts => Some("Pour chaque client du fichier, ces interlocuteurs remplacent les siens. Les autres clients gardent les leurs."),
        Sorte::Arguments => Some("Pour chaque produit du fichier, ces arguments remplacent les siens. Les autres produits gardent les leurs."),
        Sorte::Factures => Some("L'ancien échéancier est remplacé en entier."),
        Sorte::Incidents | Sorte::Concurrence => {
            Some("Pour chaque client du fichier, ces lignes remplacent les siennes. Les autres clients gardent les leurs.")
        }
        _ => None,
    }
}

/// Choix venus de l'interface : colonne attendue → en-tête du fichier.
fn choix_de(sorte: Sorte, paires: &[(String, Option<String>)], brut: &Brut) -> Choix {
    sorte
        .colonnes()
        .iter()
        .map(|c| (c.nom, paires.iter().find(|(n, _)| n == c.nom).and_then(|(_, e)| e.clone()).filter(|e| brut.entetes.contains(e))))
        .collect()
}

fn noms(base: &Base, sql: &str) -> Result<BTreeSet<String>, String> {
    Ok(base.requete(sql, &[]).map_err(texte)?.lignes.into_iter().filter_map(|l| l[0].as_str().map(String::from)).collect())
}

/// Une cellule de l'aperçu : texte, nombre, ou rien.
fn montrer(sorte: Sorte, colonne: &str, v: Option<&Valeur>) -> Value {
    match v {
        None => Value::Null,
        Some(Valeur::Texte(t)) => match (sorte, colonne, t.as_str()) {
            (Sorte::Objectifs, "mesure", m) => json!(calculs::suivi::MESURES.iter().find(|(c, _)| *c == m).map_or(m, |(_, l)| l)),
            (Sorte::Conditions, "genre", g) => json!(match g {
                "quantite" => "Remise sur quantité",
                "montant" => "Remise sur montant",
                _ => "Unités gratuites",
            }),
            _ => json!(t),
        },
        Some(Valeur::Nombre(x)) => json!(x),
        Some(Valeur::Date(d)) => json!(jour(*d)),
        Some(Valeur::Oui(b)) => json!(if *b { "Oui" } else { "Non" }),
        Some(Valeur::Liste(l)) => json!(l.join("; ")),
    }
}

/// Valeurs distinctes d'une colonne, dans l'ordre alphabétique.
fn distincts(p: &Pretes, colonne: &str) -> BTreeSet<String> {
    p.lignes.iter().filter_map(|l| Vue::de(p.sorte, l).texte(colonne).map(String::from)).collect()
}

/// Ce que l'interface affiche avant d'importer. `qui` : auteur des visites sans colonne Commercial ; `situation` : date de l'encours.
fn bilan(base: &Base, sorte: Sorte, brut: &Brut, choix: &Choix, qui: Option<&str>, situation: NaiveDate) -> Result<Value, String> {
    let colonnes = sorte.colonnes();
    let entete = |nom: &str| choix.iter().find(|(n, _)| *n == nom).and_then(|(_, e)| e.clone());
    let manque: Vec<&str> =
        colonnes.iter().filter(|c| c.obligatoire && entete(c.nom).is_none()).map(|c| c.libelle).collect();
    let mut b = json!({
        "sorte": sorte.nom(), "titre": titre(sorte), "consigne": consigne(sorte),
        "entetes": brut.entetes,
        "colonnes": colonnes.iter().map(|c| json!({ "nom": c.nom, "libelle": c.libelle, "obligatoire": c.obligatoire,
                                                     "entete": entete(c.nom) })).collect::<Vec<_>>(),
        "manque": manque,
        "lues": brut.lignes.len(),
        "sans_commercial": sorte == Sorte::Visites && entete("commercial").is_none(),
        "situation": situation,
    });
    if sorte == Sorte::Visites {
        b["commerciaux"] = json!(noms(base, "SELECT DISTINCT commercial FROM clients WHERE commercial IS NOT NULL AND commercial <> '' \
                                            AND commercial <> 'Non attribué' ORDER BY 1")?);
    }
    if !manque.is_empty() {
        return Ok(b);
    }
    let p = fiches::preparer(base, sorte, brut, choix, qui).map_err(texte)?;
    let connus = noms(base, "SELECT client FROM lignes UNION SELECT nom FROM clients")?;
    let mut avertissements: Vec<String> = Vec::new();
    if !p.ignorees.is_empty() || (sorte == Sorte::Conditions && !p.ecartees.is_empty()) {
        let n = p.ignorees.len() + if sorte == Sorte::Conditions { p.ecartees.len() } else { 0 };
        avertissements.push(format!("{} : {}", ignorees(n), motif_ignorees(sorte)));
    }
    if sorte == Sorte::Objectifs && !p.ecartees.is_empty() {
        avertissements.push(format!("{} : mesure non reconnue (écrivez CA, quantité, clients ou visites), cible nulle, \
                                     ou fin avant le début.", ignorees(p.ecartees.len())));
    }
    let sans = |colonne: &str| p.lignes.iter().filter(|l| Vue::de(sorte, l).valeur(colonne).is_none()).count() as i64;
    if sorte == Sorte::Contacts && entete("role").is_some() && sans("role") > 0 {
        avertissements.push(format!("Rôle non reconnu sur {}, laissé vide. Écrivez l'un de : {}.", nb(sans("role"), "ligne"), ROLES.join(", ")));
    }
    if sorte == Sorte::Arguments && entete("levier").is_some() && sans("levier") > 0 {
        avertissements.push(format!("Levier non reconnu sur {}, laissé vide. Écrivez l'un de : {}.", nb(sans("levier"), "ligne"),
                                    LEVIERS.join(", ")));
    }
    let n = p.lignes.len() as i64;
    // Les clients cités, pour les sortes qui en ont (pas les fiches clients, le catalogue ni les objectifs).
    let clients = if colonnes.iter().any(|c| c.nom == "client") { distincts(&p, "client") } else { BTreeSet::new() };
    let (resume, inconnus): (String, Option<(String, Vec<String>)>) = match sorte {
        Sorte::Clients => {
            let avec = noms(base, "SELECT DISTINCT client FROM lignes")?;
            let fiches = distincts(&p, "nom");
            let sans: Vec<String> = fiches.difference(&avec).cloned().collect();
            (format!("{}, dont {} pour des clients avec des commandes.", nb(fiches.len() as i64, "fiche"), fiches.intersection(&avec).count()),
             Some((format!("{} sans commande : des prospects, ou un nom écrit autrement que dans vos commandes", sans.len()), sans)))
        }
        Sorte::Produits | Sorte::Arguments => {
            let vendus = noms(base, "SELECT DISTINCT produit FROM lignes")?;
            let produits = distincts(&p, "produit");
            let nouveaux: Vec<String> = produits.difference(&vendus).cloned().collect();
            let resume = if sorte == Sorte::Produits {
                format!("{}, dont {} pour des produits déjà vendus.", nb(produits.len() as i64, "fiche"),
                        produits.intersection(&vendus).count())
            } else {
                format!("{} pour {}.", nb(n, "argument"), nb(produits.len() as i64, "produit"))
            };
            (resume, Some((format!("{} jamais vendu{} : des nouveautés, ou un nom écrit autrement que dans vos commandes", nouveaux.len(),
                                   if nouveaux.len() > 1 { "s" } else { "" }),
                           nouveaux)))
        }
        Sorte::Factures => {
            let montants = |echu: bool| {
                base::tableau::somme_exacte(p.lignes.iter().map(|l| Vue::de(sorte, l)).filter(|v| !echu || v.date("echeance") < Some(situation))
                    .filter_map(|v| v.nombre("montant")))
            };
            (format!("{} pour {}, {} d'encours dont {} échus au {}.", nb(n, "facture"), nb(clients.len() as i64, "client"),
                     euros(montants(false)), euros(montants(true)), jour(situation)), None)
        }
        Sorte::Visites => {
            let dates: Vec<NaiveDate> = p.lignes.iter().filter_map(|l| Vue::de(sorte, l).date("date_visite")).collect();
            let (debut, fin) = (dates.iter().min(), dates.iter().max());
            (match (debut, fin) {
                (Some(d), Some(f)) => format!("{} chez {}, du {} au {}.", nb(n, "visite"), nb(clients.len() as i64, "client"), jour(*d), jour(*f)),
                _ => String::new(),
            }, None)
        }
        Sorte::Contacts => (format!("{} pour {}.", nb(n, "interlocuteur"), nb(clients.len() as i64, "client")), None),
        Sorte::Incidents => (format!("{} pour {}.", nb(n, "incident"), nb(clients.len() as i64, "client")), None),
        Sorte::Concurrence => (format!("{} pour {}.", nb(n, "concurrent"), nb(clients.len() as i64, "client")), None),
        Sorte::Objectifs => (format!("{}.", nb(n, "objectif")), None),
        Sorte::Conditions => {
            let groupements = noms(base, "SELECT DISTINCT groupement FROM clients WHERE groupement IS NOT NULL")?;
            let mut absents: Vec<String> = clients.difference(&connus).cloned().collect();
            absents.extend(distincts(&p, "groupement").difference(&groupements).cloned());
            if !absents.is_empty() {
                absents.truncate(50);
                avertissements.push(format!("Absents de vos commandes et de vos fiches, un nom écrit autrement ? {}", absents.join(", ")));
            }
            (format!("{}.", nb(n, "condition")), None)
        }
    };
    let inconnus = inconnus.or_else(|| {
        let absents: Vec<String> = clients.difference(&connus).cloned().collect();
        (matches!(sorte, Sorte::Contacts | Sorte::Factures | Sorte::Incidents | Sorte::Concurrence | Sorte::Visites))
            .then(|| (format!("{} de vos commandes et de vos fiches : un nom écrit autrement ?", nb(absents.len() as i64, "client absent")), absents))
    });
    let taille = if matches!(sorte, Sorte::Objectifs | Sorte::Conditions) { 10 } else { 5 };
    b["ignorees"] = json!(p.ignorees.iter().take(50).map(|r| r + 2).collect::<Vec<_>>());
    b["nb_ignorees"] = json!(p.ignorees.len());
    b["pretes"] = json!(n);
    b["avertissements"] = json!(avertissements);
    b["resume"] = json!(resume);
    b["inconnus"] = match inconnus {
        Some((texte, mut liste)) if !liste.is_empty() => {
            liste.truncate(200);
            json!({ "texte": texte, "noms": liste })
        }
        _ => Value::Null,
    };
    b["regle"] = json!(regle(sorte));
    b["apercu"] = json!(p.lignes.iter().take(taille).map(|l| {
        colonnes.iter().zip(l).map(|(c, v)| montrer(sorte, c.nom, v.as_ref())).collect::<Vec<_>>()
    }).collect::<Vec<_>>());
    Ok(b)
}

fn sorte_de(nom: &str) -> Result<Sorte, String> {
    Sorte::depuis(nom).ok_or_else(|| format!("Import inconnu : {nom}"))
}

/// Lit un fichier (CSV ou Excel) et devine ses colonnes. Refusé tant que la base contient les données fictives.
#[tauri::command]
pub async fn lire_fiches(etat: tauri::State<'_, Etat>, fichier: tauri::State<'_, FichierLu>, sorte: String, nom: String, contenu: Vec<u8>)
                         -> Result<Value, String> {
    let sorte = sorte_de(&sorte)?;
    let base = etat.base.lock().map_err(texte)?;
    if import::est_demo(&base).map_err(texte)? {
        return Err("Importez d'abord vos commandes : elles remplacent les données fictives. Vous pourrez ensuite importer ce fichier.".into());
    }
    let brut = import::lire_fichier(&nom, &contenu)
        .map_err(|e| format!("{e}. Enregistrez-le à nouveau en .xlsx ou .csv, puis réessayez."))?;
    if brut.lignes.is_empty() {
        return Err("Ce fichier ne contient aucune ligne.".into());
    }
    let choix = import::deviner(&brut.entetes, sorte.colonnes());
    let resultat = bilan(&base, sorte, &brut, &choix, None, aujourdhui(&base)?)?;
    *fichier.lu.lock().map_err(texte)? = Some((sorte, brut));
    Ok(resultat)
}

/// Le bilan refait avec les colonnes, l'auteur des visites ou la date de l'encours choisis par l'utilisateur.
#[tauri::command]
pub async fn revoir_fiches(etat: tauri::State<'_, Etat>, fichier: tauri::State<'_, FichierLu>, choix: Vec<(String, Option<String>)>,
                           qui: Option<String>, situation: Option<NaiveDate>) -> Result<Value, String> {
    let lu = fichier.lu.lock().map_err(texte)?;
    let (sorte, brut) = lu.as_ref().ok_or("Aucun fichier lu.")?;
    let base = etat.base.lock().map_err(texte)?;
    let situation = match situation {
        Some(s) => s,
        None => aujourdhui(&base)?,
    };
    bilan(&base, *sorte, brut, &choix_de(*sorte, &choix, brut), qui.as_deref(), situation)
}

/// Importe le fichier lu. Rend le message à afficher.
#[tauri::command]
pub async fn importer_fiches(etat: tauri::State<'_, Etat>, fichier: tauri::State<'_, FichierLu>, choix: Vec<(String, Option<String>)>,
                             qui: Option<String>, situation: Option<NaiveDate>) -> Result<String, String> {
    let mut lu = fichier.lu.lock().map_err(texte)?;
    let (sorte, brut) = lu.as_ref().ok_or("Aucun fichier lu.")?;
    let sorte = *sorte;
    let base = etat.base.lock().map_err(texte)?;
    if import::est_demo(&base).map_err(texte)? {
        return Err("Importez d'abord vos commandes : elles remplacent les données fictives.".into());
    }
    let choix = choix_de(sorte, &choix, brut);
    if let Some(c) = sorte.colonnes().iter().find(|c| c.obligatoire && !choix.iter().any(|(n, e)| *n == c.nom && e.is_some())) {
        return Err(format!("Indiquez la colonne pour : {}.", c.libelle));
    }
    let p = fiches::preparer(&base, sorte, brut, &choix, qui.as_deref()).map_err(texte)?;
    if p.lignes.is_empty() {
        return Err("Rien à importer. Vérifiez le choix des colonnes.".into());
    }
    // Un changement d'étape est daté du vrai jour ; l'encours, de la date choisie.
    let jour_import = if sorte == Sorte::Factures {
        match situation {
            Some(s) => s,
            None => aujourdhui(&base)?,
        }
    } else {
        aujourdhui(&base)?
    };
    let n = fiches::importer(&base, &p, jour_import).map_err(texte)? as i64;
    *lu = None;
    let s = if n > 1 { "s" } else { "" };
    Ok(match sorte {
        Sorte::Clients => format!("{} à jour.", nb(n, "fiche")),
        Sorte::Produits => format!("{} à jour.", nb(n, "fiche produit")),
        Sorte::Factures => format!("{} importée{s}, situation au {}.", nb(n, "facture"), jour(jour_import)),
        Sorte::Contacts => format!("{} importé{s}.", nb(n, "interlocuteur")),
        Sorte::Arguments => format!("{} importé{s}.", nb(n, "argument")),
        Sorte::Incidents => format!("{} importé{s}.", nb(n, "incident")),
        Sorte::Concurrence => format!("{} importé{s}.", nb(n, "concurrent")),
        Sorte::Visites => format!("{} importée{s}.", nb(n, "visite")),
        Sorte::Objectifs => format!("{} importé{s}.", nb(n, "objectif")),
        Sorte::Conditions => format!("{} importée{s}.", nb(n, "condition")),
    })
}
