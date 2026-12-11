//! L'import des commandes redonne celui de la maquette (`reference/attendus/import/`, écrit par `reference/exporter_import.py`) :
//! colonnes reconnues, lignes prêtes et rejetées, remises incohérentes, modes d'import, lignes remplacées, base après import.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;

use base::Base;
use chrono::NaiveDate;
use import::{deviner_colonnes, importer, lignes_remplacees, lire_fichier, modes_possibles, preparer, remises_incoherentes};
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

#[test]
fn import_comme_la_maquette() {
    let dossier = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference/attendus/import");
    let attendus = std::fs::File::open(dossier.join("import.jsonl.gz")).expect("lancer reference/exporter_import.py");
    let aujourdhui = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
    let mut ecarts = Vec::new();
    let mut n = 0;
    for ligne in BufReader::new(flate2::read::GzDecoder::new(attendus)).lines() {
        let c: Value = serde_json::from_str(&ligne.unwrap()).unwrap();
        n += 1;
        let nom = c["fichier"].as_str().unwrap();
        let brut = lire_fichier(nom, &std::fs::read(dossier.join(nom)).unwrap()).unwrap();
        let choix = deviner_colonnes(&brut.entetes);
        let (pretes, rejetees) = preparer(&brut, &choix, aujourdhui);
        let rust = json!({
            "entetes": brut.entetes,
            "lignes_lues": brut.lignes.len(),
            "choix": Value::Object(choix.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()),
            "pretes": pretes.iter().map(|l| json!([l.numero, l.date_commande, l.date_livraison, l.date_facture, l.client, l.ville,
                l.produit, l.famille, l.quantite, l.tarif, l.remise, l.montant_brut, l.montant, l.cout])).collect::<Vec<_>>(),
            "rejetees": rejetees,
            "incoherentes": remises_incoherentes(&pretes),
        });
        let attendu = json!({
            "entetes": c["entetes"], "lignes_lues": c["lignes_lues"], "choix": c["choix"], "pretes": c["pretes"]["lignes"],
            "rejetees": c["rejetees"], "incoherentes": c["incoherentes"],
        });
        for cle in ["entetes", "lignes_lues", "choix", "pretes", "rejetees", "incoherentes"] {
            if !proche(&rust[cle], &attendu[cle]) {
                ecarts.push(format!("{nom} : {cle}\n  rust     : {}\n  maquette : {}", rust[cle], attendu[cle]));
            }
        }

        for genre in ["demo", "reelle"] {
            let base = Base::en_memoire(true).unwrap();
            if genre == "reelle" {
                base.executer("DELETE FROM parametres WHERE cle = 'demo'", &[]).unwrap();
            }
            let modes = if pretes.is_empty() { vec![] } else { modes_possibles(&base, &pretes).unwrap() };
            let remplacees: serde_json::Map<String, Value> =
                modes.iter().map(|m| (m.to_string(), json!(lignes_remplacees(&base, &pretes, m).unwrap()))).collect();
            let importees = (!pretes.is_empty()).then(|| importer(&base, &pretes, modes[0]).unwrap());
            let t = base.requete("SELECT count(*), coalesce(sum(montant), 0)::DOUBLE, (SELECT count(*) FROM clients) FROM lignes", &[]).unwrap();
            let rust = json!({
                "modes": modes, "remplacees": remplacees, "importees": importees, "lignes": t.lignes[0][0], "total": t.lignes[0][1],
                "clients": t.lignes[0][2], "demo": import::est_demo(&base).unwrap(),
            });
            if !proche(&rust, &c[genre]) {
                ecarts.push(format!("{nom} : base {genre}\n  rust     : {rust}\n  maquette : {}", c[genre]));
            }
            if genre == "demo" && base.parametre("jour_demo").unwrap().is_some() {
                ecarts.push(format!("{nom} : la date figée de la démonstration doit partir au premier vrai import"));
            }
        }
    }
    assert_eq!(n, 5, "cas lus");
    assert!(ecarts.is_empty(), "{} écarts :\n{}", ecarts.len(), ecarts.join("\n\n"));
}
