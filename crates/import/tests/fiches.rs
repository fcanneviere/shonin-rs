//! Les imports autres que les commandes redonnent ceux de la maquette (`reference/attendus/fiches/`, écrit par
//! `reference/exporter_fiches.py`) : colonnes reconnues, lignes prêtes, ignorées et écartées, nombre importé, tables écrites.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;

use base::Base;
use chrono::NaiveDate;
use import::fiches::{Sorte, Valeur, importer, preparer};
use import::{deviner, lire_fichier};
use serde_json::{Value, json};

fn proche(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| proche(a, b)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| proche(v, w))),
        _ => a == b,
    }
}

fn en_json(v: &Option<Valeur>) -> Value {
    match v {
        None => Value::Null,
        Some(Valeur::Texte(t)) => json!(t),
        Some(Valeur::Nombre(x)) => json!(x),
        Some(Valeur::Date(d)) => json!(d.to_string()),
        Some(Valeur::Oui(b)) => json!(b),
        Some(Valeur::Liste(l)) => json!(l),
    }
}

/// La table entière, sans identifiant, dans un ordre stable (comme `relire` de l'exportateur).
fn relire(base: &Base, table: &str) -> Value {
    let colonnes: Vec<String> = base
        .requete("SELECT column_name FROM information_schema.columns WHERE table_name = ? ORDER BY ordinal_position",
                 &[Box::new(table.to_string())])
        .unwrap()
        .lignes
        .into_iter()
        .filter_map(|l| l[0].as_str().map(String::from))
        .filter(|c| c != "id")
        .collect();
    let liste = colonnes.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
    let t = base.requete(&format!("SELECT {liste} FROM {table} ORDER BY ALL"), &[]).unwrap();
    json!({ "colonnes": colonnes, "lignes": t.lignes })
}

#[test]
fn imports_comme_la_maquette() {
    let dossier = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference/attendus/fiches");
    let attendus = std::fs::File::open(dossier.join("fiches.jsonl.gz")).expect("lancer reference/exporter_fiches.py");
    let jour = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
    let mut ecarts = Vec::new();
    let mut n = 0;
    for ligne in BufReader::new(flate2::read::GzDecoder::new(attendus)).lines() {
        let c: Value = serde_json::from_str(&ligne.unwrap()).unwrap();
        n += 1;
        let nom = c["fichier"].as_str().unwrap();
        let sorte = Sorte::depuis(c["sorte"].as_str().unwrap()).unwrap();
        let base = Base::en_memoire(true).unwrap();
        base.executer("DELETE FROM parametres WHERE cle = 'demo'", &[]).unwrap();
        let brut = lire_fichier(nom, &std::fs::read(dossier.join(nom)).unwrap()).unwrap();
        let choix = deviner(&brut.entetes, sorte.colonnes());
        let pretes = preparer(&base, sorte, &brut, &choix, Some("Hugo Lambert")).unwrap();
        let importees = (!pretes.lignes.is_empty()).then(|| importer(&base, &pretes, jour).unwrap());
        let tables: serde_json::Map<String, Value> =
            c["tables"].as_object().unwrap().keys().map(|t| (t.clone(), relire(&base, t))).collect();
        let rust = json!({
            "entetes": brut.entetes,
            "choix": Value::Object(choix.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()),
            "colonnes": sorte.colonnes().iter().map(|c| c.nom).collect::<Vec<_>>(),
            "pretes": pretes.lignes.iter().map(|l| l.iter().map(en_json).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "ignorees": pretes.ignorees.len(),
            "ecartees": pretes.ecartees.len(),
            "importees": importees,
            "tables": tables,
            "encours_au": base.parametre("encours_au").unwrap(),
        });
        for cle in ["entetes", "choix", "colonnes", "pretes", "ignorees", "ecartees", "importees", "encours_au"] {
            if !proche(&rust[cle], &c[cle]) {
                ecarts.push(format!("{nom} : {cle}\n  rust     : {}\n  maquette : {}", rust[cle], c[cle]));
            }
        }
        for (table, attendu) in c["tables"].as_object().unwrap() {
            if !proche(&rust["tables"][table], attendu) {
                ecarts.push(format!("{nom} : table {table}\n  rust     : {}\n  maquette : {}", rust["tables"][table], attendu));
            }
        }
    }
    assert_eq!(n, 14, "cas lus");
    assert!(ecarts.is_empty(), "{} écarts :\n{}", ecarts.len(), ecarts.join("\n\n"));
}
