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
    let mut rust = donnees(&base, NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(), MOI, true).unwrap();
    // Les totaux du tableau de bord n'existaient pas dans le prototype : vérifiés à part, dans `totaux_du_tableau_de_bord`.
    rust.as_object_mut().unwrap().remove("tableau_de_bord");
    let mut attendu: Value = serde_json::from_str(&std::fs::read_to_string(racine.join("app/src/lib/donnees.json")).unwrap()).unwrap();
    for v in attendu["visites"].as_array_mut().unwrap() {
        v.as_object_mut().unwrap().remove("heure");
    }
    if let Some(e) = ecart("", &rust, &attendu) {
        panic!("écart avec le prototype {e}");
    }
}

fn somme_sql(base: &Base, sql: &str) -> f64 {
    base.ligne(sql, &[], |r| r.get::<_, Option<f64>>(0)).unwrap().unwrap_or(0.0)
}

fn egal(quoi: &str, a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0), "{quoi} : tableau de bord {a}, calcul direct {b}");
}

/// Les totaux du tableau de bord redonnent les sommes faites directement sur la base, pour l'équipe et pour chaque commercial.
#[test]
fn totaux_du_tableau_de_bord() {
    let base = Base::en_memoire(true).unwrap();
    base.executer("SET threads = 1", &[]).ok();
    let d = donnees(&base, NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(), MOI, false).unwrap();
    let t = &d["tableau_de_bord"];
    let x = |v: &Value, k: &str| v[k].as_f64().unwrap_or_else(|| panic!("{k} absent"));
    let jour = "DATE '2026-12-08'";
    let quoi = |qui: &str| if qui.is_empty() { "1 = 1".to_string() } else { format!("c.commercial = '{qui}'") };
    let mut qui: Vec<String> = d["commerciaux"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect();
    qui.insert(0, String::new());
    for nom in &qui {
        let v = &t[nom.as_str()];
        let ou = quoi(nom);
        let de = format!("FROM ventes v LEFT JOIN clients c ON c.nom = v.client WHERE {ou}");
        egal(&format!("{nom} CA 12 mois"), x(v, "ca12"), somme_sql(&base, &format!("SELECT sum(montant)::DOUBLE {de} AND date_vente > {jour} - INTERVAL 365 DAY")));
        egal(&format!("{nom} CA 12 mois d'avant"), x(v, "ca12_avant"), somme_sql(&base, &format!(
            "SELECT sum(montant)::DOUBLE {de} AND date_vente <= {jour} - INTERVAL 365 DAY AND date_vente > {jour} - INTERVAL 730 DAY")));
        egal(&format!("{nom} CA de l'année"), x(v, "ca_annee"), somme_sql(&base, &format!("SELECT sum(montant)::DOUBLE {de} AND year(date_vente) = 2026")));
        egal(&format!("{nom} marge de l'année"), x(v, "marge_annee"),
             somme_sql(&base, &format!("SELECT sum(montant - cout_revient)::DOUBLE {de} AND year(date_vente) = 2026")));
        let mois: f64 = v["mois"].as_array().unwrap().iter().map(|m| x(m, "ca")).sum();
        egal(&format!("{nom} mois"), mois, x(v, "ca_annee"));
        let actifs = somme_sql(&base, &format!("SELECT count(DISTINCT client)::DOUBLE {de} AND date_vente > {jour} - INTERVAL 365 DAY"));
        egal(&format!("{nom} clients actifs"), x(v, "actifs"), actifs);
        let par_client = format!("SELECT coalesce(sum(montant) FILTER (date_vente > {jour} - INTERVAL 365 DAY), 0) AS a,
            coalesce(sum(montant) FILTER (date_vente <= {jour} - INTERVAL 365 DAY AND date_vente > {jour} - INTERVAL 730 DAY), 0) AS b {de} GROUP BY client");
        egal(&format!("{nom} nouveaux"), x(v, "nouveaux"), somme_sql(&base, &format!("SELECT count(*)::DOUBLE FROM ({par_client}) WHERE a > 0 AND b = 0")));
        egal(&format!("{nom} perdus"), x(v, "perdus"), somme_sql(&base, &format!("SELECT count(*)::DOUBLE FROM ({par_client}) WHERE a = 0 AND b > 0")));
        let familles: f64 = v["familles"].as_array().unwrap().iter().map(|f| x(f, "ca")).sum();
        egal(&format!("{nom} familles"), familles, x(v, "ca12"));
        egal(&format!("{nom} carnet"), x(v, "carnet"), somme_sql(&base, &format!(
            "SELECT sum(montant)::DOUBLE FROM lignes v LEFT JOIN clients c ON c.nom = v.client WHERE {ou} AND date_facture IS NULL")));
    }
    // Chaque client a un commercial dans les données fictives : les commerciaux réunis font toute l'équipe.
    let ca: f64 = qui[1..].iter().map(|n| x(&t[n.as_str()], "ca12")).sum();
    egal("somme des commerciaux", ca, x(&t[""], "ca12"));
}
