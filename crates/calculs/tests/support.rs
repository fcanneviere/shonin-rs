//! Support de visite : ce que voit le client, et ce qui reste dans les notes du commercial.
//!
//! `SHONIN_SUPPORT_SORTIE=<dossier>` : écrit aussi la présentation de chaque client essayé, pour la regarder.

use base::Base;
use calculs::support::support_visite;
use chrono::NaiveDate;
use serde_json::Value;

/// Mots des données internes : jamais sur une diapositive.
const INTERDITS: [&str; 9] = ["marge", "plancher", "impayé", "risque", "encours", "échu", "remise moyenne", "potentiel", "abandonné"];

fn textes_visibles(diapo: &Value) -> String {
    let mut s = String::new();
    for e in diapo["elements"].as_array().unwrap() {
        if let Some(h) = e["html"].as_str() {
            s += h;
        }
        for l in e["rows"].as_array().into_iter().flatten() {
            for c in l["cells"].as_array().unwrap() {
                s += c["html"].as_str().unwrap_or("");
            }
        }
        s += "\n";
    }
    s.to_lowercase()
}

#[test]
fn rien_d_interne_sur_les_diapositives() {
    let base = Base::en_memoire(true).unwrap();
    base.executer("SET threads = 1", &[]).ok();
    let jour = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
    let clients: Vec<String> = base.requete("SELECT DISTINCT client FROM commandes ORDER BY 1 LIMIT 12", &[]).unwrap()
        .lignes.iter().map(|l| l[0].as_str().unwrap().to_string()).collect();
    let sortie = std::env::var_os("SHONIN_SUPPORT_SORTIE").map(std::path::PathBuf::from);
    for client in clients.iter().map(String::as_str).chain(["Boulangerie des Halles"]) {
        let doc = support_visite(&base, jour, client, "Claire Morel").unwrap();
        let diapos = doc["slides"].as_array().unwrap();
        assert!(diapos.len() >= 2, "{client} : {} diapositive(s)", diapos.len());
        assert_eq!(diapos[0]["id"], "couverture");
        for d in diapos {
            let vus = textes_visibles(d);
            for mot in INTERDITS {
                assert!(!vus.contains(mot), "{client}, diapositive {} : « {mot} » visible\n{vus}", d["id"]);
            }
        }
        // La préparation complète reste lisible par le commercial, dans les notes de la couverture.
        assert!(!diapos[0]["notes"].as_str().unwrap().is_empty());
        if let Some(d) = &sortie {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join(format!("{client}.json")), serde_json::to_string_pretty(&doc).unwrap()).unwrap();
        }
    }
}

#[test]
fn quantites_entieres_devant_le_client() {
    let base = Base::en_memoire(true).unwrap();
    let doc = support_visite(&base, NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(), "Boulangerie des Halles", "Claire Morel").unwrap();
    let habituels = doc["slides"].as_array().unwrap().iter().find(|d| d["id"] == "habituels").unwrap();
    let table = habituels["elements"].as_array().unwrap().iter().find(|e| e["type"] == "table").unwrap();
    let quantites: Vec<&str> = table["rows"].as_array().unwrap()[1..].iter().map(|l| l["cells"][1]["html"].as_str().unwrap()).collect();
    assert!(quantites.iter().all(|q| !q.contains(',')), "{quantites:?}");
    // Œufs plein air x180 : médiane de 8,5, montrée 9.
    assert!(quantites.contains(&"9 unités"), "{quantites:?}");
}
