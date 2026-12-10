//! Parité avec la maquette : les 388 questions de son évaluation, passées par les règles seules (`reference/attendus/questions.jsonl.gz`).
//!
//! Chemin suivi, texte, outil, filtre, options, ligne « Calcul », choix et propositions au caractère près ;
//! résultat comme dans `calculs/tests/parite.rs`. Le modèle n'est pas appelé : une question qui le demande
//! doit rendre « assistant indisponible », comme dans l'export.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;

use assistant::reponse::{Proposition, Reponse};
use assistant::{Contexte, Erreur, repondre};
use base::{Base, Filtre};
use chrono::NaiveDate;
use serde_json::{Value, json};

fn reference() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference")
}

fn cas() -> Vec<Value> {
    let brut = std::fs::File::open(reference().join("attendus/questions.jsonl.gz")).unwrap();
    BufReader::new(flate2::read::GzDecoder::new(brut)).lines().map(|l| serde_json::from_str(&l.unwrap()).unwrap()).collect()
}

fn proche(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| proche(a, b)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| proche(v, w))),
        (Value::Null, Value::String(s)) | (Value::String(s), Value::Null) => s == "NaT",
        (Value::String(x), Value::String(y)) => x.strip_suffix("T00:00:00").unwrap_or(x) == y.strip_suffix("T00:00:00").unwrap_or(y),
        _ => a == b,
    }
}

fn filtre_json(f: &Filtre) -> Value {
    json!({
        "debut": f.debut.format("%Y-%m-%d").to_string(), "fin": f.fin.format("%Y-%m-%d").to_string(),
        "client": f.client, "ville": f.ville, "famille": f.famille, "produit": f.produit, "groupement": f.groupement, "commercial": f.commercial,
    })
}

fn proposition_json(p: &Proposition) -> Value {
    json!({"libelle": p.0, "outil": p.1, "filtre": filtre_json(&p.2), "options": Value::Object(p.3.clone())})
}

/// La réponse Rust dans la forme de l'export, sans le résultat.
fn en_json(r: &Reponse) -> Value {
    let choix: Vec<Value> = r.choix.iter().map(|(libelle, p)| {
        let precisions: serde_json::Map<String, Value> = p.iter().map(|(m, (axe, noms))| (m.clone(), json!([axe, noms]))).collect();
        json!({"libelle": libelle, "precisions": precisions})
    }).collect();
    json!({
        "chemin": r.chemin, "texte": r.texte, "outil": r.outil, "filtre": r.filtre.as_ref().map_or(Value::Null, filtre_json),
        "options": Value::Object(r.options.clone()), "source": r.source, "traduite": r.traduite, "choix": choix,
        "propositions": r.propositions.iter().map(proposition_json).collect::<Vec<_>>(),
    })
}

fn ecart_resultat(r: &Reponse, a: &Value) -> Option<String> {
    match (&r.resultat, a.is_null()) {
        (None, true) => return None,
        (None, false) | (Some(_), true) => return Some(format!("résultat : {} au lieu de {}", r.resultat.is_some(), !a.is_null())),
        _ => {}
    }
    let res = r.resultat.as_ref().unwrap();
    if res.titre != a["titre"].as_str().unwrap_or("") {
        return Some(format!("titre : {:?} au lieu de {}", res.titre, a["titre"]));
    }
    if res.texte != a["texte"].as_str().unwrap_or("") {
        return Some(format!("texte du résultat :\n  rust     : {:?}\n  maquette : {}", res.texte, a["texte"]));
    }
    let graphique = res.graphique.as_ref().map_or(Value::Null, |g| json!(g));
    if graphique != a["graphique"] {
        return Some(format!("graphique : {graphique} au lieu de {}", a["graphique"]));
    }
    match (&res.tableau, a.get("tableau").filter(|t| !t.is_null())) {
        (None, None) => None,
        (Some(t), Some(at)) => {
            let lignes = at["lignes"].as_array().unwrap();
            let colonnes = json!(t.colonnes);
            if colonnes != at["colonnes"] || t.lignes.len() != lignes.len() {
                return Some(format!("tableau : {colonnes} × {} au lieu de {} × {}", t.lignes.len(), at["colonnes"], lignes.len()));
            }
            t.lignes.iter().zip(lignes).position(|(l, al)| !proche(&Value::Array(l.clone()), al))
                .map(|i| format!("ligne {i} : {} au lieu de {}", Value::Array(t.lignes[i].clone()), lignes[i]))
        }
        (t, at) => Some(format!("tableau : {} au lieu de {}", t.is_some(), at.is_some())),
    }
}

/// Première différence entre deux valeurs JSON, avec son chemin.
fn ecart(chemin: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                match (x.get(k), y.get(k)) {
                    (Some(v), Some(w)) => {
                        if let Some(e) = ecart(&format!("{chemin}.{k}"), v, w) {
                            return Some(e);
                        }
                    }
                    (v, w) => return Some(format!("{chemin}.{k} : rust {v:?}, maquette {w:?}")),
                }
            }
            None
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            x.iter().zip(y).enumerate().find_map(|(i, (v, w))| ecart(&format!("{chemin}[{i}]"), v, w))
        }
        _ if proche(a, b) => None,
        _ => Some(format!("{chemin} :\n    rust     : {a}\n    maquette : {b}")),
    }
}

#[test]
fn questions_comme_la_maquette() {
    let base = Base::ouvrir_reference(&reference().join("base")).unwrap();
    let jour = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
    let filtre = Filtre::periode(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), jour);
    let c = Contexte { base: &base, aujourdhui: jour, filtre: &filtre, precedente: None, immediate: true };
    let mut sans_modele = |_: &str| -> Result<Value, String> { Err("modèle non appelé : l'export ne mesure que les règles".into()) };
    let (mut ok, mut echecs) = (0, Vec::new());
    let tous = cas();
    for attendu in &tous {
        let question = attendu["question"].as_str().unwrap();
        let rendu = repondre(&c, question, &vec![], &mut sans_modele);
        let e = match (rendu, attendu.get("reponse")) {
            (Err(Erreur::Indisponible(_)), Some(a)) if a["chemin"] == "modèle requis" => None,
            (Err(e), _) if attendu.get("erreur").is_some() => {
                let _ = e;
                None
            }
            (Err(e), _) => Some(format!("erreur Rust : {e}")),
            (Ok(_), Some(a)) if a["chemin"] == "modèle requis" => Some("la maquette demande le modèle".into()),
            (Ok(_), None) => Some(format!("la maquette lève : {}", attendu["erreur"])),
            (Ok(r), Some(a)) => {
                let mut sans_resultat = a.clone();
                sans_resultat.as_object_mut().unwrap().remove("resultat");
                ecart("", &en_json(&r), &sans_resultat).or_else(|| ecart_resultat(&r, &a["resultat"]))
            }
        };
        match e {
            None => ok += 1,
            Some(e) => echecs.push(format!("« {question} »{e}")),
        }
    }
    println!("{ok}/{} questions comme la maquette.", tous.len());
    for e in echecs.iter().take(40) {
        println!("\n{e}");
    }
    assert!(echecs.is_empty(), "{} questions diffèrent de la maquette", echecs.len());
}

/// Les 176 questions qui passent par le modèle, avec les fiches qu'il a rendues dans la maquette :
/// Rust doit en tirer la même réponse (contrôle de la fiche, outil et options proposés, ligne « Calcul »).
#[test]
fn fiches_du_modele_comme_la_maquette() {
    let base = Base::ouvrir_reference(&reference().join("base")).unwrap();
    let jour = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
    let filtre = Filtre::periode(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), jour);
    let c = Contexte { base: &base, aujourdhui: jour, filtre: &filtre, precedente: None, immediate: true };
    let brut = std::fs::File::open(reference().join("attendus/questions_modele.jsonl.gz")).unwrap();
    let tous: Vec<Value> =
        BufReader::new(flate2::read::GzDecoder::new(brut)).lines().map(|l| serde_json::from_str(&l.unwrap()).unwrap()).collect();
    let (mut ok, mut echecs) = (0, Vec::new());
    for attendu in &tous {
        let question = attendu["question"].as_str().unwrap();
        let fiche = attendu["fiche"].clone();
        let mut rejouer = |_: &str| -> Result<Value, String> { if fiche.is_null() { Err("pas de fiche".into()) } else { Ok(fiche.clone()) } };
        let a = &attendu["reponse"];
        let e = match repondre(&c, question, &vec![], &mut rejouer) {
            Err(Erreur::Indisponible(_)) if a["chemin"] == "indisponible" && a.get("erreur").is_some() => None,
            Err(e) => Some(format!("erreur Rust : {e}")),
            Ok(r) => {
                let mut sans_resultat = a.clone();
                sans_resultat.as_object_mut().unwrap().remove("resultat");
                ecart("", &en_json(&r), &sans_resultat).or_else(|| ecart_resultat(&r, &a["resultat"]))
            }
        };
        match e {
            None => ok += 1,
            Some(e) => echecs.push(format!("« {question} » {fiche}{e}")),
        }
    }
    println!("{ok}/{} questions du modèle comme la maquette.", tous.len());
    for e in echecs.iter().take(40) {
        println!("\n{e}");
    }
    assert!(echecs.is_empty(), "{} questions diffèrent de la maquette", echecs.len());
}

/// La consigne et le format envoyés au modèle sont ceux de son évaluation, au caractère près.
#[test]
fn consigne_comme_la_maquette() {
    let brut = std::fs::File::open(reference().join("modele/fiches.jsonl.gz")).unwrap();
    let entete: Value = BufReader::new(flate2::read::GzDecoder::new(brut)).lines()
        .map(|l| serde_json::from_str::<Value>(&l.unwrap()).unwrap()).find(|l| l["entete"] == true).unwrap();
    let consigne = entete["consigne"].as_str().unwrap();
    let rust = assistant::traduction::CONSIGNE.as_str();
    if rust != consigne {
        let i = rust.chars().zip(consigne.chars()).take_while(|(a, b)| a == b).count();
        panic!("consigne différente au caractère {i} :\n  rust     : {:?}\n  maquette : {:?}",
               rust.chars().skip(i).take(80).collect::<String>(), consigne.chars().skip(i).take(80).collect::<String>());
    }
    assert_eq!(serde_json::to_string(&*assistant::traduction::FORMAT).unwrap(), serde_json::to_string(&entete["format"]).unwrap());
    assert!(entete["debut_commun"].as_str().is_none_or(|d| d.trim_end() == assistant::traduction::debut_prompt()), "début commun du prompt");
}
