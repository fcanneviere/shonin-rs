//! Les données des écrans redonnent celles du prototype (`app/src/lib/donnees.json`, tirées de la maquette).
//!
//! Le prototype ajoutait trois visites le 08/12/2026 pour montrer une journée : on les ajoute aussi.
//! L'heure de ces visites n'existe que dans le prototype : elle n'est pas comparée.

use std::path::PathBuf;

use base::{Base, ToSql};
use calculs::ecrans::donnees;
use chrono::NaiveDate;
use serde_json::Value;

const MOI: &str = "Claire Morel";

fn proche(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| proche(a, b)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| proche(v, w)))
        }
        _ => a == b,
    }
}

/// Chemin de la première différence.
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
                    (v, w) => return Some(format!("{chemin}.{k} : rust {v:?}, prototype {w:?}")),
                }
            }
            None
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            x.iter().zip(y).enumerate().find_map(|(i, (v, w))| ecart(&format!("{chemin}[{i}]"), v, w))
        }
        _ if proche(a, b) => None,
        _ => Some(format!("{chemin} :\n  rust      : {}\n  prototype : {}", trop_long(a), trop_long(b))),
    }
}

fn trop_long(v: &Value) -> String {
    let t = v.to_string();
    if t.chars().count() > 300 { t.chars().take(300).collect::<String>() + "…" } else { t }
}

#[test]
fn donnees_comme_le_prototype() {
    let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let base = Base::en_memoire(true).unwrap();
    base.executer("SET threads = 1", &[]).ok();
    for client in ["Boulangerie des Halles", "Boulangerie du Marché", "Restaurant La Marmite"] {
        let v: Vec<Box<dyn ToSql>> = vec![Box::new(client.to_string()), Box::new(MOI.to_string())];
        base.executer("INSERT INTO visites (client, date_visite, type, commercial) VALUES (?, DATE '2026-12-08', 'Visite', ?)", &v)
            .unwrap();
    }
    let rust = donnees(&base, NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(), MOI, true).unwrap();
    let mut attendu: Value = serde_json::from_str(&std::fs::read_to_string(racine.join("app/src/lib/donnees.json")).unwrap()).unwrap();
    for v in attendu["visites"].as_array_mut().unwrap() {
        v.as_object_mut().unwrap().remove("heure");
    }
    if let Some(e) = ecart("", &rust, &attendu) {
        panic!("écart avec le prototype {e}");
    }
}
