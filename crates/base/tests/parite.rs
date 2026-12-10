//! Parité avec la maquette : chaque cas enregistré dans `reference/attendus` doit redonner le même résultat.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;

use base::{Base, Filtre, analyses};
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

#[test]
fn chiffre_affaires() {
    let base = Base::ouvrir_reference(&reference().join("base")).unwrap();
    let mut n = 0;
    for c in cas("outils.jsonl.gz").filter(|c| c["outil"] == "chiffre_affaires") {
        let attendu = &c["reponse"];
        let f = filtre(&attendu["filtre"]);
        let r = analyses::chiffre_affaires(&base, &f).unwrap();
        let contexte = format!("{} {} {}", c["contexte"], c["periode"], c["options"]);
        assert_eq!(r.titre, attendu["resultat"]["titre"].as_str().unwrap(), "titre, {contexte}");
        assert_eq!(r.texte, attendu["resultat"]["texte"].as_str().unwrap(), "texte, {contexte}");
        assert_eq!(r.calcul, attendu["source"].as_str().unwrap(), "ligne Calcul, {contexte}");
        n += 1;
    }
    assert!(n >= 16, "{n} cas seulement");
}
