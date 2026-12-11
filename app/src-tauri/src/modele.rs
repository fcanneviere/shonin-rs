//! Le modèle de langue, dans son propre fil : il est chargé une fois, au démarrage, et ne se partage pas entre fils.
//! Il ne voit que la question et rend une fiche. Rust contrôle la fiche, l'utilisateur la confirme.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use assistant::traduction::{FORMAT, debut_prompt, prompt, verifier};
use serde_json::Value;

/// Une question, et où rendre la fiche.
type Demande = (String, mpsc::Sender<Result<Value, String>>);

const DEMARRE: u8 = 0;
const PRET: u8 = 1;
const ABSENT: u8 = 2;

/// Attente maximale d'une fiche, comme la maquette.
const DELAI: Duration = Duration::from_secs(120);

pub struct Modele {
    envoi: Mutex<mpsc::Sender<Demande>>,
    etat: Arc<AtomicU8>,
    raison: Arc<Mutex<String>>,
}

fn local() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Shonin")
}

/// `%LOCALAPPDATA%\Shonin\modeles\…gguf`, ou `SHONIN_MODELE`.
fn chemin() -> PathBuf {
    std::env::var_os("SHONIN_MODELE")
        .map(PathBuf::from)
        .unwrap_or_else(|| local().join("modeles").join("Ministral-3-3B-Instruct-2512-Q4_K_M.gguf"))
}

impl Modele {
    /// Lance le fil du modèle. Le chargement se fait en fond : les questions simples n'attendent pas.
    pub fn demarrer() -> Self {
        let (envoi, reception) = mpsc::channel::<Demande>();
        let etat = Arc::new(AtomicU8::new(DEMARRE));
        let raison = Arc::new(Mutex::new(String::new()));
        let (e, r) = (etat.clone(), raison.clone());
        std::thread::Builder::new()
            .name("modèle".into())
            .spawn(move || {
                if let Err(texte) = servir(&reception, &e) {
                    e.store(ABSENT, Ordering::SeqCst);
                    if let Ok(mut r) = r.lock() {
                        *r = texte.clone();
                    }
                    for (_, retour) in reception {
                        let _ = retour.send(Err(texte.clone()));
                    }
                }
            })
            .expect("le fil du modèle n'a pas pu démarrer");
        Modele { envoi: Mutex::new(envoi), etat, raison }
    }

    /// La fiche du modèle pour une question, contrôlée, ou la raison de son échec.
    pub fn traduire(&self, question: &str) -> Result<Value, String> {
        if self.etat.load(Ordering::SeqCst) == ABSENT {
            return Err(self.raison.lock().map(|r| r.clone()).unwrap_or_default());
        }
        let (retour, attente) = mpsc::channel();
        self.envoi
            .lock()
            .map_err(|e| e.to_string())?
            .send((question.to_string(), retour))
            .map_err(|_| "le modèle s'est arrêté".to_string())?;
        attente.recv_timeout(DELAI).map_err(|_| "le modèle n'a pas répondu à temps".to_string())?
    }

    /// « démarre », « prêt » ou « absent » : l'interface prévient tant que les questions libres attendent.
    pub fn etat(&self) -> (&'static str, String) {
        match self.etat.load(Ordering::SeqCst) {
            PRET => ("prêt", String::new()),
            ABSENT => ("absent", self.raison.lock().map(|r| r.clone()).unwrap_or_default()),
            _ => ("démarre", String::new()),
        }
    }
}

/// Charge le modèle, lit la consigne (ou la reprend du disque), puis répond aux questions une à une.
fn servir(reception: &mpsc::Receiver<Demande>, etat: &AtomicU8) -> Result<(), String> {
    let fichier = chemin();
    if !fichier.is_file() {
        return Err(format!("le modèle n'est pas installé sur ce poste ({})", fichier.display()));
    }
    let texte = |e: ia::Erreur| e.to_string();
    let grammaire = ia::grammaire(&FORMAT.to_string()).map_err(texte)?;
    let moteur = ia::Moteur::charger(&fichier).map_err(texte)?;
    let mut session = moteur.session(ia::fils_par_defaut()).map_err(texte)?;
    session.lire_consigne(&debut_prompt(), &local().join("cache")).map_err(texte)?;
    etat.store(PRET, Ordering::SeqCst);
    for (question, retour) in reception {
        let fiche = session
            .completer(&prompt(&question), &grammaire)
            .map_err(texte)
            .and_then(|s| serde_json::from_str::<Value>(&s.texte).map_err(|e| format!("Fiche illisible : {e}")))
            .and_then(|f| verifier(&f).map(|()| f));
        let _ = retour.send(fiche);
    }
    Ok(())
}
