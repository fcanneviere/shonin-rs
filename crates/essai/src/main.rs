//! Premier essai : la base et le modèle, dans un seul programme.
//!
//!   essai ca                            chiffre d'affaires de la base de référence
//!   essai fiches <fiches.jsonl.gz> [n]  rejoue les fiches du modèle enregistrées dans la maquette
//!   essai question "<texte>"            le modèle remplit la fiche ; si c'est le CA, Rust le calcule

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::Instant;

use base::{Base, Filtre, analyses};
use chrono::NaiveDate;
use serde_json::Value;
use sha2::{Digest, Sha256};

fn racine() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn chemin_modele() -> PathBuf {
    std::env::var_os("SHONIN_MODELE").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("Shonin/modeles/Ministral-3-3B-Instruct-2512-Q4_K_M.gguf")
    })
}

/// Mise en forme du modèle (Ministral 3), relevée sur llama-server : voir `reference/modele`.
fn prompt(consigne: &str, question: &str) -> String {
    let question: String = question.chars().take(500).collect();
    format!("[SYSTEM_PROMPT]{consigne}[/SYSTEM_PROMPT][INST]Question : {question}\nFiche :[/INST]")
}

fn lignes(fichier: &Path) -> Vec<Value> {
    let brut = std::fs::File::open(fichier).expect("fichier de fiches");
    let lecteur: Box<dyn std::io::Read> =
        if fichier.extension().is_some_and(|e| e == "gz") { Box::new(flate2::read::GzDecoder::new(brut)) } else { Box::new(brut) };
    BufReader::new(lecteur).lines().map(|l| serde_json::from_str(&l.unwrap()).unwrap()).collect()
}

/// Consigne et format, tels que la maquette les envoie au modèle.
fn entete(fiches: &[Value]) -> (String, String) {
    let e = fiches.iter().find(|l| l["entete"] == true).expect("en-tête");
    // `preserve_order` : l'ordre des champs du format fixe l'ordre de la fiche.
    (e["consigne"].as_str().unwrap().to_string(), serde_json::to_string(&e["format"]).unwrap())
}

fn ca() {
    let depart = Instant::now();
    let base = Base::ouvrir_reference(&racine().join("reference/base")).unwrap();
    let ouverture = depart.elapsed();
    let depart = Instant::now();
    let f = Filtre::periode(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), NaiveDate::from_ymd_opt(2026, 12, 8).unwrap());
    let r = analyses::chiffre_affaires(&base, &f).unwrap();
    println!("{}\n{}\nCalcul : {}", r.titre, r.texte, r.calcul);
    println!("(base ouverte en {ouverture:.2?}, calcul en {:.2?})", depart.elapsed());
}

fn fiches(fichier: &Path, combien: usize) {
    let fiches = lignes(fichier);
    let (consigne, format) = entete(&fiches);
    let grammaire = ia::grammaire(&format).unwrap();
    let depart = Instant::now();
    let moteur = ia::Moteur::charger(&chemin_modele()).unwrap();
    let mut session = moteur.session(ia::fils_par_defaut()).unwrap();
    println!("modèle chargé en {:.1?}, {} fils", depart.elapsed(), ia::fils_par_defaut());

    let (mut memes, mut prompts_identiques, mut jetons_identiques, mut durees) = (0, 0, 0, Vec::new());
    let questions: Vec<&Value> = fiches.iter().filter(|l| l["entete"] != true).take(combien).collect();
    for (i, attendu) in questions.iter().enumerate() {
        let question = attendu["question"].as_str().unwrap();
        let texte = prompt(&consigne, question);
        prompts_identiques += (texte == attendu["prompt"].as_str().unwrap()) as usize;
        let ids = moteur.jetons(&texte);
        let empreinte = format!("{:x}", Sha256::digest(ids.iter().map(i32::to_string).collect::<Vec<_>>().join(",")));
        jetons_identiques += (empreinte == attendu["empreinte_jetons"].as_str().unwrap()) as usize;

        let depart = Instant::now();
        let sortie = session.completer(&texte, &grammaire).unwrap();
        let duree = depart.elapsed().as_secs_f64();
        let fiche: Value = serde_json::from_str(&sortie.texte).unwrap_or(Value::Null);
        let meme = fiche == attendu["fiche"];
        memes += meme as usize;
        if i > 0 {
            durees.push(duree); // la première question lit toute la consigne
        }
        println!("{} {:5.2} s  lus {:4}  écrits {:3}  {question}{}", if meme { "=" } else { "≠" }, duree, sortie.jetons_lus,
                 sortie.jetons_ecrits, if meme { String::new() } else { format!("\n    Rust : {}\n    attendu : {}", sortie.texte, attendu["fiche"]) });
    }
    durees.sort_by(f64::total_cmp);
    let n = questions.len();
    println!("\nPrompts identiques : {prompts_identiques}/{n}. Jetons identiques : {jetons_identiques}/{n}. Fiches identiques : {memes}/{n}.");
    if !durees.is_empty() {
        let moyenne = durees.iter().sum::<f64>() / durees.len() as f64;
        println!("Temps par question (hors première) : moyenne {moyenne:.2} s, médiane {:.2} s, pire {:.2} s.",
                 durees[durees.len() / 2], durees[durees.len() - 1]);
    }
}

fn question(texte: &str) {
    let fiches = lignes(&racine().join("reference/modele/fiches.jsonl.gz"));
    let (consigne, format) = entete(&fiches);
    let moteur = ia::Moteur::charger(&chemin_modele()).unwrap();
    let mut session = moteur.session(ia::fils_par_defaut()).unwrap();
    let depart = Instant::now();
    let sortie = session.completer(&prompt(&consigne, texte), &ia::grammaire(&format).unwrap()).unwrap();
    println!("Fiche du modèle ({:.1?}) : {}", depart.elapsed(), sortie.texte);
    let fiche: Value = serde_json::from_str(&sortie.texte).unwrap();
    if fiche["analyse"] == "chiffre_affaires" && fiche["noms"].as_array().is_some_and(Vec::is_empty) {
        println!("\nJ'ai compris : chiffre d'affaires. Calcul fait par Rust, pas par le modèle :");
        ca();
    } else {
        println!("\n(L'essai ne sait calculer que le chiffre d'affaires sans nom cité.)");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("ca") => ca(),
        Some("fiches") => fiches(Path::new(&args[1]), args.get(2).map_or(usize::MAX, |n| n.parse().unwrap())),
        Some("question") => question(&args[1..].join(" ")),
        _ => eprintln!("essai ca | essai fiches <fichier> [n] | essai question \"<texte>\""),
    }
}
