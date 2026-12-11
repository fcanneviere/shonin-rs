//! Premier essai : la base et le modèle, dans un seul programme.
//!
//!   essai ca                            chiffre d'affaires de la base de référence
//!   essai fiches <fiches.jsonl.gz> [n] [--sortie f.jsonl]
//!                                       rejoue les fiches du modèle enregistrées dans la maquette ;
//!                                       `--sortie` écrit les fiches pour `reference/evaluer_fiches.py`
//!   essai question "<texte>"            le modèle remplit la fiche ; si c'est le CA, Rust le calcule
//!   essai ecrans                        temps de calcul des données des écrans
//!   essai journal <base.duckdb> [n]     dernières questions posées à l'assistant, et par où elles sont passées
//!   essai support [demandes.json]       évalue le plan du support réglé par le modèle (`reference/support/demandes.json`)

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::Instant;

use base::{Base, Filtre};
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

/// Début commun à tous les prompts : sa lecture est gardée sur disque.
fn debut_prompt(consigne: &str) -> String {
    format!("[SYSTEM_PROMPT]{consigne}[/SYSTEM_PROMPT][INST]Question :")
}

fn dossier_cache() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("Shonin/cache")
}

/// Session prête : modèle chargé, consigne lue ou reprise du disque.
fn preparer<'m>(moteur: &'m ia::Moteur, consigne: &str) -> ia::Session<'m> {
    let mut session = moteur.session(ia::fils_par_defaut()).unwrap();
    let depart = Instant::now();
    let reprise = session.lire_consigne(&debut_prompt(consigne), &dossier_cache()).unwrap();
    println!("consigne {} en {:.1?}", if reprise { "reprise du disque" } else { "lue et enregistrée" }, depart.elapsed());
    session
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
    let r = calculs::lancer(&base, "chiffre_affaires", &f, &calculs::Options::default()).unwrap();
    println!("{}
{}
Calcul : {}", r.resultat.titre, r.resultat.texte, r.calcul);
    println!("(base ouverte en {ouverture:.2?}, calcul en {:.2?})", depart.elapsed());
}

fn fiches(fichier: &Path, combien: usize, sortie: Option<&Path>) {
    let fiches = lignes(fichier);
    let (consigne, format) = entete(&fiches);
    let grammaire = ia::grammaire(&format).unwrap();
    let depart = Instant::now();
    let moteur = ia::Moteur::charger(&chemin_modele()).unwrap();
    println!("modèle chargé en {:.1?}, {} fils", depart.elapsed(), ia::fils_par_defaut());
    let mut session = preparer(&moteur, &consigne);
    let mut ecrites = sortie.map(|f| std::io::BufWriter::new(std::fs::File::create(f).unwrap()));

    let (mut memes, mut prompts_identiques, mut jetons_identiques, mut durees) = (0, 0, 0, Vec::new());
    let questions: Vec<&Value> = fiches.iter().filter(|l| l["entete"] != true).take(combien).collect();
    for attendu in &questions {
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
        if let Some(f) = ecrites.as_mut() {
            use std::io::Write;
            writeln!(f, "{}", serde_json::json!({"question": question, "fiche": fiche})).unwrap();
        }
        let meme = fiche == attendu["fiche"];
        memes += meme as usize;
        durees.push(duree);
        println!("{} {:5.2} s  lus {:4} ({:.2} s)  écrits {:3} (calcul {:.2} s, choix {:.2} s)  {question}{}",
                 if meme { "=" } else { "≠" }, duree, sortie.jetons_lus, sortie.temps_lecture.as_secs_f64(), sortie.jetons_ecrits,
                 sortie.temps_calcul.as_secs_f64(), sortie.temps_choix.as_secs_f64(), if meme { String::new() } else { format!("\n    Rust : {}\n    attendu : {}", sortie.texte, attendu["fiche"]) });
    }
    durees.sort_by(f64::total_cmp);
    let n = questions.len();
    println!("\nPrompts identiques : {prompts_identiques}/{n}. Jetons identiques : {jetons_identiques}/{n}. Fiches identiques : {memes}/{n}.");
    if !durees.is_empty() {
        let moyenne = durees.iter().sum::<f64>() / durees.len() as f64;
        println!("Temps par question : moyenne {moyenne:.2} s, médiane {:.2} s, pire {:.2} s.",
                 durees[durees.len() / 2], durees[durees.len() - 1]);
    }
}

fn question(texte: &str) {
    let fiches = lignes(&racine().join("reference/modele/fiches.jsonl.gz"));
    let (consigne, format) = entete(&fiches);
    let moteur = ia::Moteur::charger(&chemin_modele()).unwrap();
    let mut session = preparer(&moteur, &consigne);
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

/// Évalue le plan du support réglé d'une phrase : le modèle remplit la fiche, Rust l'applique au plan type.
/// JUSTE : le plan attendu (ou un refus attendu). REFUS : Shonin demande alors qu'un plan était attendu.
/// FAUX : un plan qui n'est pas celui demandé, ou un plan alors qu'il fallait demander. Le pire : en garder zéro.
fn support(fichier: &Path) {
    use assistant::support as s;
    let cas: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(fichier).expect("demandes")).unwrap();
    let moteur = ia::Moteur::charger(&chemin_modele()).unwrap();
    let mut session = moteur.session(ia::fils_par_defaut()).unwrap();
    let depart = Instant::now();
    let reprise = session.lire_consigne(&s::debut_prompt(), &dossier_cache()).unwrap();
    println!("consigne du support {} en {:.1?}", if reprise { "reprise du disque" } else { "lue et enregistrée" }, depart.elapsed());
    let grammaire = ia::grammaire(&s::FORMAT.to_string()).unwrap();
    let plan = s::plan_type();
    let (mut juste, mut refus, mut faux) = (0, 0, 0);
    let depart = Instant::now();
    for c in &cas {
        let demande = c["demande"].as_str().unwrap();
        let sortie = session.completer(&s::prompt(demande), &grammaire).unwrap();
        let fiche: Value = serde_json::from_str(&sortie.texte).unwrap_or(Value::Null);
        let obtenu = s::appliquer(&plan, &fiche, demande);
        let attendu: Option<Vec<&str>> = c["montrees"].as_array().map(|l| l.iter().map(|v| v.as_str().unwrap()).collect());
        let (verdict, detail) = match (&obtenu, &attendu) {
            (Err(_), None) => ("JUSTE", "refus attendu".to_string()),
            (Err(e), Some(_)) => ("REFUS", e.clone()),
            (Ok(p), Some(a)) if p.choix.iter().filter(|x| x.1).map(|x| x.0.as_str()).eq(a.iter().copied()) => ("JUSTE", String::new()),
            (Ok(p), _) => ("FAUX", format!("montrées : {}", p.choix.iter().filter(|x| x.1).map(|x| x.0.as_str()).collect::<Vec<_>>().join(" "))),
        };
        match verdict { "JUSTE" => juste += 1, "REFUS" => refus += 1, _ => faux += 1 }
        println!("{verdict:5}  {demande}\n       fiche : {}{}", sortie.texte, if detail.is_empty() { String::new() } else { format!("\n       {detail}") });
    }
    println!("\n{} demandes en {:.0?} : {juste} JUSTE, {refus} REFUS, {faux} FAUX", cas.len(), depart.elapsed());
}

/// Temps de calcul des données des écrans, en tout et par morceau.
fn ecrans() {
    let base = Base::en_memoire(true).unwrap();
    let jour = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
    for _ in 0..2 {
        let depart = Instant::now();
        let d = calculs::ecrans::donnees(&base, jour, "Claire Morel", false).unwrap();
        println!("données des écrans : {:.2?} ({} Ko)", depart.elapsed(), d.to_string().len() / 1024);
    }
    let o = calculs::Options { aujourdhui: Some(jour), ..Default::default() };
    let annee = Filtre::periode(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), jour);
    let douze = Filtre::periode(jour - chrono::Duration::days(364), jour);
    let mesure = |nom: &str, f: &dyn Fn()| {
        let depart = Instant::now();
        f();
        println!("  {nom} : {:.2?}", depart.elapsed());
    };
    mesure("préparations des 35 clients", &|| {
        for l in base.requete("SELECT nom FROM clients", &[]).unwrap().lignes {
            let f = Filtre { client: vec![l[0].as_str().unwrap().to_string()], ..annee.clone() };
            calculs::competences::preparer_visite(&base, &f, &o).unwrap();
        }
    });
    mesure("segments", &|| { calculs::competences::segments_clients(&base, &douze, &o).unwrap(); });
    mesure("risques", &|| { calculs::competences::clients_a_risque(&base, &douze, &o).unwrap(); });
    mesure("impayés", &|| { calculs::suivi::impayes(&base, &douze, &o).unwrap(); });
    mesure("objectifs", &|| { calculs::suivi::suivi_objectifs(&base, &annee, &o).unwrap(); });
    mesure("prospects", &|| { calculs::suivi::prospects(&base, &annee, &o).unwrap(); });
}

fn journal(chemin: &Path, combien: usize) {
    let base = Base::ouvrir(chemin, false).unwrap();
    let t = base
        .requete("SELECT strftime(moment, '%d/%m %H:%M'), chemin, outil, duree, question, fiche FROM journal ORDER BY moment DESC LIMIT ?",
                 &[Box::new(combien as i64)])
        .unwrap();
    for l in t.lignes.iter().rev() {
        let champ = |i: usize| l[i].as_str().map(String::from).unwrap_or_else(|| if l[i].is_null() { "-".into() } else { l[i].to_string() });
        println!("{}  {:12} {:18} {:>5}  {}", champ(0), champ(1), champ(2), champ(3), champ(4));
        if !l[5].is_null() {
            println!("{:>40}fiche : {}", "", champ(5));
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("ca") => ca(),
        Some("fiches") => {
            let combien = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(usize::MAX);
            let sortie = args.iter().position(|a| a == "--sortie").map(|i| Path::new(&args[i + 1]));
            fiches(Path::new(&args[1]), combien, sortie)
        }
        Some("question") => question(&args[1..].join(" ")),
        Some("ecrans") => ecrans(),
        Some("support") => support(&args.get(1).map(PathBuf::from).unwrap_or_else(|| racine().join("reference/support/demandes.json"))),
        Some("journal") => journal(Path::new(&args[1]), args.get(2).and_then(|n| n.parse().ok()).unwrap_or(20)),
        _ => eprintln!("essai ca | essai fiches <fichier> [n] [--sortie f.jsonl] | essai question \"<texte>\" | essai ecrans                         | essai journal <base> [n]"),
    }
}
