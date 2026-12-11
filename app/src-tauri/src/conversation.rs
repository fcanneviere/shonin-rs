//! L'assistant dans la fenêtre. La conversation reste ici : l'interface n'affiche que les messages
//! et renvoie le numéro du message et du bouton cliqué. Chaque réponse est notée dans le journal, comme la maquette.

use std::sync::{LazyLock, Mutex};

use assistant::comprehension::Precisions;
use assistant::traduction::{CONSIGNE, json_python};
use assistant::{Contexte, Erreur, Reponse, repondre};
use base::{Base, Filtre, ToSql};
use chrono::{Datelike, NaiveDate};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::modele::Modele;
use crate::{Etat, aujourdhui, texte};

/// Les messages de l'assistant depuis l'ouverture, ou le dernier « Effacer ».
#[derive(Default)]
pub struct Conversation {
    messages: Mutex<Vec<Reponse>>,
}

/// Version de l'application et empreinte de la consigne : une évolution du taux de confirmation s'explique.
static VERSION: LazyLock<String> = LazyLock::new(|| {
    let empreinte = format!("{:x}", Sha256::digest(CONSIGNE.as_bytes()));
    format!("{} · consigne {}", env!("CARGO_PKG_VERSION"), &empreinte[..8])
});

/// Journal local des questions, pour retrouver et corriger les mauvaises réponses.
/// Une proposition du modèle est notée avec l'outil proposé ; son lancement, d'un clic, avec la question d'origine.
fn noter(base: &Base, r: &Reponse) -> Result<(), String> {
    let outil = r.outil.clone().or_else(|| r.propositions.first().filter(|_| r.traduite).map(|p| p.1.clone()));
    let question = if r.demande.is_empty() { &r.question } else { &r.demande };
    let valeurs: Vec<Box<dyn ToSql>> = vec![
        Box::new(question.clone()),
        Box::new(outil),
        Box::new(r.source.clone()),
        Box::new(r.texte.clone()),
        Box::new(Some(r.chemin.clone()).filter(|c| !c.is_empty())),
        Box::new(r.fiche.as_ref().map(json_python)),
        Box::new(r.duree),
        Box::new(VERSION.clone()),
    ];
    base.executer("INSERT INTO journal (question, outil, perimetre, reponse, chemin, fiche, duree, version) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                  &valeurs)
        .map(|_| ())
        .map_err(texte)
}

/// Ce que l'interface affiche d'une réponse. Les choix et propositions ne gardent que leur libellé.
fn message(numero: usize, r: &Reponse, demo: bool) -> Value {
    let resultat = r.resultat.as_ref().map(|x| {
        json!({
            "titre": x.titre, "texte": x.texte, "graphique": x.graphique,
            "tableau": x.tableau.as_ref().map(|t| json!({ "colonnes": t.colonnes, "lignes": t.lignes })),
        })
    });
    json!({
        "numero": numero,
        "question": r.question,
        "texte": r.texte,
        // La ligne « Calcul » n'accompagne qu'un résultat : ce qui a été réellement calculé.
        "calcul": resultat.as_ref().map(|_| r.source.clone()),
        "resultat": resultat,
        "choix": r.choix.iter().map(|c| c.0.clone()).collect::<Vec<_>>(),
        "propositions": r.propositions.iter().map(|p| p.0.clone()).collect::<Vec<_>>(),
        "traduite": r.traduite,
        "demo": demo,
    })
}

/// Le filtre de l'écran : l'année en cours jusqu'à la dernière date de la base, et le commercial choisi.
fn filtre(base: &Base, commercial: Option<String>) -> Result<Filtre, String> {
    let fin = base.bornes().map_err(texte)?.1;
    let mut f = Filtre::periode(NaiveDate::from_ymd_opt(fin.year(), 1, 1).expect("1er janvier"), fin);
    f.commercial = commercial.into_iter().filter(|c| !c.is_empty()).collect();
    Ok(f)
}

fn ajouter(base: &Base, messages: &mut Vec<Reponse>, r: Reponse) -> Result<Value, String> {
    noter(base, &r)?;
    let demo = base.parametre("jour_demo").map_err(texte)?.is_some();
    messages.push(r);
    Ok(message(messages.len() - 1, &messages[messages.len() - 1], demo))
}

fn demander(base: &Base, modele: &Modele, messages: &mut Vec<Reponse>, question: &str, precisions: &Precisions,
            commercial: Option<String>) -> Result<Value, String> {
    let f = filtre(base, commercial)?;
    let precedente = messages.iter().rposition(|m| m.outil.is_some());
    let immediate = messages.is_empty() || precedente == Some(messages.len() - 1);
    let c = Contexte { base, aujourdhui: aujourdhui(base)?, filtre: &f, precedente: precedente.map(|i| &messages[i]), immediate };
    let r = match repondre(&c, question, precisions, &mut |q| modele.traduire(q)) {
        Ok(r) => r,
        Err(Erreur::Indisponible(raison)) => {
            let texte = match modele.etat() {
                ("absent", _) => format!("Je ne peux pas lire cette question : {raison}. Les questions simples ont une réponse, \
                                          par exemple « Quel est mon CA ce trimestre ? »."),
                _ => "L'assistant n'a pas répondu. Il démarre peut-être encore : réessayez dans une minute ou deux.".to_string(),
            };
            Reponse { texte, question: question.into(), chemin: "indisponible".into(), ..Default::default() }
        }
        Err(e) => return Err(texte(e)),
    };
    ajouter(base, messages, r)
}

/// Une question posée dans la barre de l'assistant.
#[tauri::command]
pub async fn question(etat: tauri::State<'_, Etat>, modele: tauri::State<'_, Modele>, conversation: tauri::State<'_, Conversation>,
                      texte: String, commercial: Option<String>) -> Result<Value, String> {
    let mut messages = conversation.messages.lock().map_err(crate::texte)?;
    let base = etat.base.lock().map_err(crate::texte)?;
    demander(&base, &modele, &mut messages, texte.trim(), &Precisions::new(), commercial)
}

/// Un nom était ambigu : la question est reposée avec la précision choisie.
#[tauri::command]
pub async fn choisir(etat: tauri::State<'_, Etat>, modele: tauri::State<'_, Modele>, conversation: tauri::State<'_, Conversation>,
                     numero: usize, choix: usize, commercial: Option<String>) -> Result<Value, String> {
    let mut messages = conversation.messages.lock().map_err(texte)?;
    let base = etat.base.lock().map_err(texte)?;
    let m = messages.get(numero).ok_or("message inconnu")?;
    let (question, precisions) = (m.question.clone(), m.choix.get(choix).ok_or("choix inconnu")?.1.clone());
    demander(&base, &modele, &mut messages, &question, &precisions, commercial)
}

/// Une analyse proposée, lancée d'un clic : confirmée si le modèle l'a proposée, choisie sinon.
#[tauri::command]
pub async fn proposer(etat: tauri::State<'_, Etat>, conversation: tauri::State<'_, Conversation>, numero: usize, choix: usize)
                      -> Result<Value, String> {
    let mut messages = conversation.messages.lock().map_err(texte)?;
    let base = etat.base.lock().map_err(texte)?;
    let m = messages.get(numero).ok_or("message inconnu")?;
    let (_, outil, f, options) = m.propositions.get(choix).ok_or("proposition inconnue")?.clone();
    let (demande, chemin) = (m.question.clone(), if m.traduite { "confirmé" } else { "choisi" });
    let libelle = calculs::outils::outil(&outil).map(|o| o.libelle).unwrap_or_default();
    let r = assistant::reponse::lancer(&base, &outil, &f, &options, libelle, aujourdhui(&base)?).map_err(texte)?;
    ajouter(&base, &mut messages, Reponse { demande, chemin: chemin.into(), ..r })
}

/// Les analyses que l'utilisateur peut choisir lui-même : toutes, sauf celles qui demandent une question.
#[tauri::command]
pub async fn outils_simples() -> Result<Value, String> {
    Ok(calculs::outils::OUTILS
        .iter()
        .filter(|o| !matches!(o.nom, "nombre" | "comparer"))
        .map(|o| json!({ "nom": o.nom, "libelle": o.libelle, "aide": o.aide }))
        .collect())
}

/// Une analyse choisie par l'utilisateur, sans passer par le modèle. Utile s'il a été mal compris :
/// la période et les filtres de la dernière réponse sont gardés, comme le nombre de lignes demandé.
#[tauri::command]
pub async fn choisir_outil(etat: tauri::State<'_, Etat>, conversation: tauri::State<'_, Conversation>, outil: String,
                           commercial: Option<String>) -> Result<Value, String> {
    let mut messages = conversation.messages.lock().map_err(texte)?;
    let base = etat.base.lock().map_err(texte)?;
    let libelle = calculs::outils::outil(&outil).ok_or("analyse inconnue")?.libelle;
    let dernier = messages.iter().rev().find(|m| m.filtre.is_some());
    let cible = match dernier.and_then(|m| m.filtre.clone()) {
        Some(f) => f,
        None => filtre(&base, commercial)?,
    };
    let garde = dernier
        .map(|m| m.options.iter().filter(|(k, _)| matches!(k.as_str(), "limite" | "explicite")).map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    let r = assistant::reponse::lancer(&base, &outil, &cible, &garde, libelle, aujourdhui(&base)?).map_err(texte)?;
    ajouter(&base, &mut messages, Reponse { chemin: "choix manuel".into(), ..r })
}

/// Efface la conversation. Le journal, lui, garde tout.
#[tauri::command]
pub async fn effacer(conversation: tauri::State<'_, Conversation>) -> Result<(), String> {
    conversation.messages.lock().map_err(texte)?.clear();
    Ok(())
}

/// Où en est le modèle : « démarre », « prêt » ou « absent », avec la raison.
#[tauri::command]
pub async fn etat_assistant(modele: tauri::State<'_, Modele>) -> Result<Value, String> {
    let (etat, raison) = modele.etat();
    Ok(json!({ "etat": etat, "raison": raison }))
}
