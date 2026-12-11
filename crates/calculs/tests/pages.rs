//! Les calculs des pages redonnent ceux de la maquette (`reference/attendus/pages.jsonl.gz`, écrit par `reference/exporter_pages.py`) :
//! synthèse de l'équipe, incidents ouverts, concurrence, conditions d'un client, tableau de toutes les conditions,
//! bilan des opérations, liste du catalogue et page de chaque produit.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;

use base::{Base, Filtre, Tableau};
use calculs::{catalogue, conditions, pages, suivi};
use chrono::NaiveDate;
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

fn jour(a: i32, m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(a, m, j).unwrap()
}

fn filtre(nom: &str) -> Filtre {
    let annee = Filtre::periode(jour(2026, 1, 1), jour(2026, 12, 8));
    match nom {
        "tous" => annee,
        "Claire Morel" => Filtre { commercial: vec![nom.into()], ..annee },
        "Nantes" => Filtre { ville: vec![nom.into()], ..annee },
        "produit" => Filtre { famille: vec!["Fromages".into()], ..annee },
        "trimestre" => Filtre::periode(jour(2026, 9, 1), jour(2026, 11, 30)),
        "2024" => Filtre::periode(jour(2024, 1, 1), jour(2024, 12, 31)),
        "vide" => Filtre { client: vec!["Client inconnu".into()], ..annee },
        _ => panic!("filtre inconnu : {nom}"),
    }
}

/// Comme `tableau()` de l'exporteur : rien quand le tableau n'a pas de colonne.
fn en_json(t: &Tableau) -> Value {
    if t.colonnes.is_empty() { Value::Null } else { json!({ "colonnes": t.colonnes, "lignes": t.lignes }) }
}

/// Sans les types pandas. Deux artefacts de la maquette sans effet à l'écran sont ramenés à la forme Rust :
/// une date passée par `astype(object)` s'écrit « 2026-12-04T00:00:00 » (et une date vide « NaT »), et un tableau vide garde les colonnes
/// internes d'une fusion.
fn sans_types(v: &Value) -> Value {
    if v.is_null() || v["lignes"].as_array().is_some_and(|l| l.is_empty()) && v["colonnes"].as_array().is_some_and(|c| c.iter().any(|c| c == "remarque")) {
        return Value::Null;
    }
    let minuit = |x: &Value| match x.as_str() {
        Some("NaT") => Value::Null,
        Some(s) => s.strip_suffix("T00:00:00").map_or(x.clone(), |d| Value::String(d.into())),
        None => x.clone(),
    };
    let lignes: Vec<Value> = v["lignes"].as_array().unwrap().iter().map(|l| Value::Array(l.as_array().unwrap().iter().map(minuit).collect())).collect();
    json!({ "colonnes": v["colonnes"], "lignes": lignes })
}

#[test]
fn pages_comme_la_maquette() {
    let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fichier = std::fs::File::open(racine.join("reference/attendus/pages.jsonl.gz")).expect("lancer reference/exporter_pages.py");
    let base = Base::en_memoire(true).unwrap();
    base.executer("SET threads = 1", &[]).ok();
    let aujourdhui = jour(2026, 12, 8);

    let (mut n, mut ecarts) = (0, Vec::new());
    let mut ajoutes = false; // les objectifs ajoutés ne sont insérés qu'une fois
    for ligne in BufReader::new(flate2::read::GzDecoder::new(fichier)).lines() {
        let c: Value = serde_json::from_str(&ligne.unwrap()).unwrap();
        n += 1;
        let genre = c["genre"].as_str().unwrap();
        let (quoi, rust, attendu) = match genre {
            "equipe" | "incidents" | "concurrence" => {
                let nom = c["filtre"].as_str();
                let f = nom.map(filtre);
                let t = match genre {
                    "equipe" => suivi::synthese_commerciaux(&base, f.as_ref().unwrap(), aujourdhui),
                    "incidents" => suivi::incidents_ouverts(&base, f.as_ref()),
                    _ => suivi::tableau_concurrence(&base, f.as_ref().unwrap()),
                }.unwrap();
                (format!("{genre} {nom:?}"), en_json(&t), sans_types(&c["tableau"]))
            }
            "conditions" => {
                let client = c["client"].as_str().unwrap();
                let r = conditions::conditions_client(&base, client, aujourdhui).unwrap();
                let rust = json!({ "titre": r.titre, "texte": r.texte, "tableau": r.tableau.as_ref().map_or(Value::Null, en_json) });
                let a = &c["resultat"];
                (format!("conditions {client}"), rust, json!({ "titre": a["titre"], "texte": a["texte"], "tableau": sans_types(&a["tableau"]) }))
            }
            "conditions_toutes" => {
                let t = conditions::tableau(&base, &conditions::liste(&base).unwrap(), None, aujourdhui).unwrap();
                ("toutes les conditions".into(), en_json(&t), sans_types(&c["tableau"]))
            }
            "catalogue" | "catalogue_modifie" => {
                let nom = c["filtre"].as_str().unwrap_or("tous");
                if genre == "catalogue_modifie" {
                    for sql in c["modifications"].as_array().unwrap() {
                        base.executer(sql.as_str().unwrap(), &[]).unwrap();
                    }
                }
                let t = catalogue::liste(&base, &filtre(nom), aujourdhui).unwrap();
                (format!("{genre} {nom}"), en_json(&t), sans_types(&c["tableau"]))
            }
            "produit" | "produit_modifie" => {
                let produit = c["produit"].as_str().unwrap();
                let p = catalogue::page_produit(&base, produit).unwrap();
                let v = &p["ventes"];
                let rust = json!({
                    "au_catalogue": p["au_catalogue"], "fiche": p["fiche"],
                    "arguments": p["arguments"].as_array().unwrap().iter()
                        .map(|a| json!([a["levier"], a["caracteristique"], a["avantage"], a["preuve"]])).collect::<Vec<_>>(),
                    "ventes": { "debut": v["debut"], "fin": v["fin"], "lignes": v["lignes"], "ca": v["ca"], "evolution": v["evolution"],
                                "clients": v["clients"], "quantite": v["quantite"], "remise": v["remise"], "taux_marge": v["taux_marge"] },
                });
                (format!("{genre} {produit}"), rust, c["page"].clone())
            }
            "operation" => {
                let o = &c["operation"];
                let date = |k: &str| NaiveDate::parse_from_str(o[k].as_str().unwrap(), "%Y-%m-%d").unwrap();
                let liste = |k: &str| o[k].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
                let op = suivi::Operation { id: o["id"].as_i64().unwrap(), libelle: o["libelle"].as_str().unwrap().into(), debut: date("debut"),
                                            fin: date("fin"), familles: liste("familles"), produits: liste("produits") };
                let r = suivi::bilan_operation(&base, &op).unwrap();
                let rust = json!({ "titre": r.titre, "texte": r.texte, "tableau": r.tableau.as_ref().map_or(Value::Null, en_json) });
                let a = &c["resultat"];
                (format!("bilan {}", op.libelle), rust, json!({ "titre": a["titre"], "texte": a["texte"], "tableau": sans_types(&a["tableau"]) }))
            }
            "croise" => {
                let nom = c["filtre"].as_str().unwrap();
                let (l, k, m) = (c["lignes"].as_str().unwrap(), c["colonnes"].as_str().unwrap(), c["mesure"].as_str().unwrap());
                let t = pages::croise(&base, &filtre(nom), l, k, m).unwrap();
                (format!("croisé {nom} {l} × {k} {m}"), en_json(&t), sans_types(&c["tableau"]))
            }
            "lignes" => {
                let nom = c["filtre"].as_str().unwrap();
                let (vue, toutes, etat, numero) = (c["vue"].as_str().unwrap(), c["toutes_dates"].as_bool().unwrap(), c["etat"].as_str(),
                                                   c["numero"].as_str().unwrap());
                let t = pages::lignes(&base, &filtre(nom), vue, toutes, etat, numero).unwrap();
                (format!("lignes {nom} {vue} {toutes} {etat:?} {numero:?}"), en_json(&t), sans_types(&c["tableau"]))
            }
            "objectifs" | "objectifs_ajoutes" => {
                if genre == "objectifs_ajoutes" && !ajoutes {
                    for sql in c["ajouts"].as_array().unwrap() {
                        base.executer(sql.as_str().unwrap(), &[]).unwrap();
                    }
                    ajoutes = true;
                }
                let qui = c["commercial"].as_str();
                (format!("{genre} {qui:?}"), pages::objectifs(&base, aujourdhui, qui).unwrap(), c["page"].clone())
            }
            "periodes_objectif" => {
                let r = NaiveDate::parse_from_str(c["reference"].as_str().unwrap(), "%Y-%m-%d").unwrap();
                let rust: Vec<Value> = pages::periodes_objectif(r).into_iter().map(|(n, d, f)| json!([n, d.to_string(), f.to_string()])).collect();
                (format!("périodes {r}"), json!(rust), c["periodes"].clone())
            }
            autre => panic!("cas inconnu : {autre}"),
        };
        if !proche(&rust, &attendu) {
            ecarts.push(format!("{quoi} :\n  rust     : {rust}\n  maquette : {attendu}"));
        }
    }
    assert!(n > 50, "trop peu de cas : {n}");
    assert!(ecarts.is_empty(), "{} écarts sur {n} cas :\n{}", ecarts.len(), ecarts.join("\n\n"));
}
