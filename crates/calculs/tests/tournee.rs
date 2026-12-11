//! Les tournées redonnent celles de la maquette (`reference/attendus/tournee.jsonl.gz`, écrit par `reference/exporter_tournee.py`) :
//! clients proposés, ordre de passage, heures, distances, clients sur le chemin, fichier agenda et lecture d'une position.
//!
//! Les heures sont comparées à la microseconde près : la maquette passe par `timedelta`, qui arrondit à sa façon.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;

use base::{Base, Filtre};
use calculs::tournee::{agenda, calculer, lire_position, suggestions, sur_le_chemin};
use chrono::{NaiveDate, NaiveDateTime};
use serde_json::{Value, json};

fn proche(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| proche(a, b)),
        _ => a == b,
    }
}

fn moment(v: &Value) -> NaiveDateTime {
    let t = v.as_str().unwrap();
    NaiveDateTime::parse_from_str(t, "%Y-%m-%dT%H:%M:%S%.f").unwrap_or_else(|_| panic!("moment illisible : {t}"))
}

fn ecart_moments(a: NaiveDateTime, b: NaiveDateTime) -> i64 {
    (a - b).num_microseconds().unwrap().abs()
}

fn filtre(nom: &str) -> Filtre {
    let mut f = Filtre::periode(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), NaiveDate::from_ymd_opt(2026, 12, 8).unwrap());
    match nom {
        "tous" => {}
        "Claire Morel" => f.commercial = vec![nom.into()],
        "Nantes" => f.ville = vec![nom.into()],
        "produit" => f.famille = vec!["Fromages".into()],
        _ => panic!("filtre inconnu : {nom}"),
    }
    f
}

#[test]
fn tournees_comme_la_maquette() {
    let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fichier = std::fs::File::open(racine.join("reference/attendus/tournee.jsonl.gz")).expect("lancer reference/exporter_tournee.py");
    let base = Base::en_memoire(true).unwrap();
    base.executer("SET threads = 1", &[]).ok();
    let aujourdhui = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
    let cree = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap().and_hms_opt(7, 0, 0).unwrap();

    let (mut n, mut ecarts) = (0, Vec::new());
    for ligne in BufReader::new(flate2::read::GzDecoder::new(fichier)).lines() {
        let c: Value = serde_json::from_str(&ligne.unwrap()).unwrap();
        n += 1;
        let nom = c["filtre"].as_str().unwrap_or_default();
        match c["genre"].as_str().unwrap() {
            "suggestions" => {
                let jour = NaiveDate::parse_from_str(c["jour"].as_str().unwrap(), "%Y-%m-%d").unwrap();
                let t = suggestions(&base, &filtre(nom), jour, aujourdhui).unwrap();
                let rust = json!({ "colonnes": t.colonnes, "lignes": t.lignes });
                let attendu = json!({ "colonnes": c["tableau"]["colonnes"], "lignes": c["tableau"]["lignes"] });
                if !proche(&rust["colonnes"], &attendu["colonnes"]) || !proche(&rust["lignes"], &attendu["lignes"]) {
                    ecarts.push(format!("suggestions {nom} {jour} :\n  rust      : {}\n  maquette  : {}", rust["lignes"], attendu["lignes"]));
                }
            }
            "tournee" => {
                let clients: Vec<String> = serde_json::from_value(c["clients"].clone()).unwrap();
                let depart = c["depart"].as_array().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()));
                let debut = moment(&c["debut"]);
                let quoi = format!("tournée {nom}, {} clients, départ {depart:?}, retour {}", clients.len(), c["retour"]);
                let (etapes, sans, total) = calculer(&base, &clients, depart, debut, c["retour"].as_bool().unwrap()).unwrap();

                let attendues = c["etapes"]["lignes"].as_array().cloned().unwrap_or_default();
                let rust: Vec<Value> = etapes.iter().map(|e| json!([e.ordre, e.client, e.ville, e.arrivee.format("%H:%M").to_string(),
                    e.trajet_km, e.telephone, e.contact, e.position.0, e.position.1])).collect();
                let sans_heure: Vec<Value> = attendues.iter().map(|l| Value::Array(l.as_array().unwrap()[..9].to_vec())).collect();
                if !proche(&Value::Array(rust.clone()), &Value::Array(sans_heure.clone())) {
                    ecarts.push(format!("{quoi} : étapes\n  rust     : {rust:?}\n  maquette : {sans_heure:?}"));
                }
                for (e, l) in etapes.iter().zip(&attendues) {
                    if ecart_moments(e.arrivee, moment(&l[9])) > 2 {
                        ecarts.push(format!("{quoi} : arrivée chez {} {} / {}", e.client, e.arrivee, l[9]));
                    }
                }
                if json!(sans) != c["sans"] {
                    ecarts.push(format!("{quoi} : sans position {sans:?} / {}", c["sans"]));
                }
                let t = &c["total"];
                let fin_ok = match (total.fin, t.get("fin")) {
                    (Some(a), Some(b)) => ecart_moments(a, moment(b)) <= 2,
                    (None, None) => true,
                    _ => false,
                };
                if !proche(&json!(total.km), &t["km"]) || (total.minutes - t["minutes"].as_f64().unwrap()).abs() > 1e-4 || !fin_ok {
                    ecarts.push(format!("{quoi} : totaux {total:?} / {t}"));
                }

                let chemin = sur_le_chemin(&base, &filtre(nom), &etapes, &clients, aujourdhui).unwrap();
                if !proche(&json!(chemin.colonnes), &c["chemin"]["colonnes"]) || !proche(&json!(chemin.lignes), &c["chemin"]["lignes"]) {
                    ecarts.push(format!("{quoi} : sur le chemin\n  rust     : {:?}\n  maquette : {}", chemin.lignes, c["chemin"]["lignes"]));
                }
                let fichier = (!etapes.is_empty()).then(|| agenda(&base, &etapes, cree).unwrap());
                if json!(fichier) != c["agenda"] {
                    ecarts.push(format!("{quoi} : agenda\n  rust     : {fichier:?}\n  maquette : {}", c["agenda"]));
                }
            }
            "position" => {
                let p = lire_position(c["texte"].as_str().unwrap());
                if json!(p.map(|(a, b)| [a, b])) != c["position"] {
                    ecarts.push(format!("position « {} » : {p:?} / {}", c["texte"], c["position"]));
                }
            }
            autre => panic!("cas inconnu : {autre}"),
        }
    }
    assert!(n > 40, "trop peu de cas : {n}");
    assert!(ecarts.is_empty(), "{} écarts sur {n} cas :\n{}", ecarts.len(), ecarts.join("\n\n"));
}
