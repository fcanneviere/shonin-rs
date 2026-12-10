//! Parité avec la maquette : chaque cas enregistré dans `reference/attendus/outils.jsonl.gz` doit redonner
//! le même résultat. Titre, texte et ligne « Calcul » au caractère près ; tableau et graphique aux arrondis près.
//!
//! Ce qui n'existe que dans pandas n'est pas comparé : types de colonnes, numéros de ligne gardés après un tri,
//! dates écrites avec l'heure (« 2026-10-12T00:00:00 ») et dates vides écrites « NaT ».

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

use base::{Base, Filtre};
use calculs::{Erreur, Options, lancer};
use chrono::NaiveDate;
use serde_json::Value;

fn reference() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reference")
}

fn cas(fichier: &str) -> impl Iterator<Item = Value> {
    let brut = std::fs::File::open(reference().join("attendus").join(fichier)).unwrap();
    BufReader::new(flate2::read::GzDecoder::new(brut)).lines().map(|l| serde_json::from_str(&l.unwrap()).unwrap())
}

fn filtre(v: &Value) -> Filtre {
    let date = |k: &str| NaiveDate::parse_from_str(v[k].as_str().unwrap(), "%Y-%m-%d").unwrap();
    let noms = |k: &str| v[k].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect();
    Filtre { debut: date("debut"), fin: date("fin"), client: noms("client"), ville: noms("ville"), famille: noms("famille"),
             produit: noms("produit"), groupement: noms("groupement"), commercial: noms("commercial") }
}

/// Égalité aux arrondis près : les sommes faites dans un autre ordre diffèrent vers la 15e décimale.
fn proche(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| proche(a, b)),
        (Value::Null, Value::String(s)) | (Value::String(s), Value::Null) => s == "NaT",
        (Value::String(x), Value::String(y)) => x.strip_suffix("T00:00:00").unwrap_or(x) == y.strip_suffix("T00:00:00").unwrap_or(y),
        _ => a == b,
    }
}

/// Première différence entre le résultat Rust et celui de la maquette.
fn ecart(r: &calculs::Reponse, attendu: &Value) -> Option<String> {
    let a = &attendu["resultat"];
    let res = &r.resultat;
    if res.titre != a["titre"].as_str().unwrap_or("") {
        return Some(format!("titre\n  rust     : {}\n  maquette : {}", res.titre, a["titre"]));
    }
    if res.texte != a["texte"].as_str().unwrap_or("") {
        let m = a["texte"].as_str().unwrap_or("");
        let i = res.texte.chars().zip(m.chars()).take_while(|(x, y)| x == y).count();
        let suite = |s: &str| s.chars().skip(i).take(40).collect::<String>();
        return Some(format!("texte, écart au caractère {i}\n  rust     : {:?}\n  maquette : {:?}", suite(&res.texte), suite(m)));
    }
    if r.calcul != attendu["source"].as_str().unwrap_or("") {
        return Some(format!("ligne Calcul\n  rust     : {}\n  maquette : {}", r.calcul, attendu["source"]));
    }
    let graphique = res.graphique.as_ref().map_or(Value::Null, |g| serde_json::json!(g));
    if graphique != a["graphique"] {
        return Some(format!("graphique : {graphique} au lieu de {}", a["graphique"]));
    }
    match (&res.tableau, a.get("tableau").filter(|t| !t.is_null())) {
        (None, None) => None,
        (Some(t), Some(at)) => {
            let colonnes: Vec<&str> = at["colonnes"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
            if t.colonnes != colonnes {
                return Some(format!("colonnes\n  rust     : {:?}\n  maquette : {colonnes:?}", t.colonnes));
            }
            // Un index fait de numéros de ligne n'est qu'une trace du tri de pandas.
            if at["index"].as_array().is_some_and(|i| !i.iter().all(Value::is_i64)) {
                return Some("la maquette a un index de lignes".into());
            }
            let lignes = at["lignes"].as_array().unwrap();
            if t.lignes.len() != lignes.len() {
                return Some(format!("{} lignes au lieu de {}", t.lignes.len(), lignes.len()));
            }
            for (i, (l, al)) in t.lignes.iter().zip(lignes).enumerate() {
                if !proche(&Value::Array(l.clone()), al) {
                    return Some(format!("ligne {i}\n  rust     : {}\n  maquette : {al}", Value::Array(l.clone())));
                }
            }
            None
        }
        (t, at) => Some(format!("tableau : {} au lieu de {}", t.is_some(), at.is_some())),
    }
}

#[test]
fn outils_comme_la_maquette() {
    let base = Base::ouvrir_reference(&reference().join("base")).unwrap();
    // outil → (réussis, total, non portés, premier écart)
    let mut bilan: BTreeMap<String, (usize, usize, usize, Option<String>)> = BTreeMap::new();
    for c in cas("outils.jsonl.gz") {
        let nom = c["outil"].as_str().unwrap().to_string();
        let f = filtre(&c["filtre"]);
        let mut options = Options::depuis_json(&c["options"]).unwrap();
        // La maquette a été exportée avec la date du jour fixée au 08/12/2026.
        options.aujourdhui = NaiveDate::from_ymd_opt(2026, 12, 8);
        let ligne = bilan.entry(nom.clone()).or_default();
        ligne.1 += 1;
        let contexte = format!("{} {} {}", c["contexte"], c["periode"], c["options"]);
        let ecart = match (lancer(&base, &nom, &f, &options), c.get("reponse")) {
            (Err(Erreur::NonPorte(_)), _) => {
                ligne.2 += 1;
                continue;
            }
            (Err(_), None) => None, // erreur dans la maquette aussi
            (Err(e), Some(_)) => Some(format!("erreur Rust : {e}")),
            (Ok(_), None) => Some(format!("la maquette lève : {}", c["erreur"])),
            (Ok(r), Some(attendu)) => ecart(&r, attendu),
        };
        match ecart {
            None => ligne.0 += 1,
            Some(e) => {
                ligne.3.get_or_insert(format!("{contexte} : {e}"));
            }
        }
    }
    let (mut ok, mut total, mut portes) = (0, 0, 0);
    let mut echecs = Vec::new();
    for (nom, (reussis, n, non_portes, premier)) in &bilan {
        total += n;
        if *non_portes == *n {
            continue;
        }
        portes += n;
        ok += reussis;
        println!("{:<26} {reussis:>4}/{n}", nom);
        if let Some(e) = premier {
            echecs.push(format!("{nom} : {e}"));
        }
    }
    println!("\n{ok}/{portes} cas identiques sur les outils portés ; {} cas d'outils pas encore portés.", total - portes);
    for e in &echecs {
        println!("\n{e}");
    }
    assert!(echecs.is_empty(), "{} outils diffèrent de la maquette", echecs.len());
}
