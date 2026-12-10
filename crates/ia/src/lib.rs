//! Moteur d'inférence, dans le programme : llama.cpp sur le processeur.
//!
//! Le modèle traduit une question en fiche JSON. Il ne voit aucune donnée, ne reçoit pas la conversation
//! et ne produit aucun chiffre. La grammaire tirée du format JSON l'empêche d'écrire autre chose qu'une fiche.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::token::data::LlamaTokenData;
use llama_cpp_2::token::data_array::LlamaTokenDataArray;
use sha2::{Digest, Sha256};

/// Taille du contexte, comme la maquette (`-c 4096`).
pub const CONTEXTE: u32 = 4096;
/// Longueur maximale d'une fiche, comme la maquette (`max_tokens`).
pub const JETONS_MAX: usize = 160;

#[derive(Debug, thiserror::Error)]
#[error("modèle : {0}")]
pub struct Erreur(String);

fn erreur(e: impl std::fmt::Display) -> Erreur {
    Erreur(e.to_string())
}

/// Grammaire llama.cpp tirée d'un format JSON. Même conversion que llama-server.
pub fn grammaire(format_json: &str) -> Result<String, Erreur> {
    llama_cpp_2::json_schema_to_grammar(format_json).map_err(erreur)
}

/// Fils de calcul : un par cœur physique, estimé à la moitié des processeurs logiques.
/// `SHONIN_FILS` impose un autre nombre, pour les essais.
pub fn fils_par_defaut() -> i32 {
    if let Some(n) = std::env::var("SHONIN_FILS").ok().and_then(|n| n.parse().ok()) {
        return n;
    }
    std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).max(1)) as i32
}

pub struct Moteur {
    backend: LlamaBackend,
    modele: LlamaModel,
}

impl Moteur {
    pub fn charger(chemin: &Path) -> Result<Self, Erreur> {
        let mut backend = LlamaBackend::init().map_err(erreur)?;
        backend.void_logs();
        let modele = LlamaModel::load_from_file(&backend, chemin, &LlamaModelParams::default()).map_err(erreur)?;
        Ok(Moteur { backend, modele })
    }

    /// Jetons d'un texte, comme `/tokenize` de llama-server (jetons spéciaux ajoutés et reconnus).
    pub fn jetons(&self, texte: &str) -> Vec<i32> {
        self.modele.vocab().tokenize(texte.as_bytes(), true, true).iter().map(|j| j.0).collect()
    }

    pub fn session(&self, fils: i32) -> Result<Session<'_>, Erreur> {
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXTE))
            .with_n_batch(CONTEXTE)
            .with_n_threads(fils)
            .with_n_threads_batch(fils);
        let ctx = self.modele.new_context(&self.backend, params).map_err(erreur)?;
        Ok(Session { modele: &self.modele, ctx, en_cache: Vec::new() })
    }
}

/// Un contexte qui garde en mémoire ce qu'il a déjà lu : la consigne n'est lue qu'une fois.
pub struct Session<'m> {
    modele: &'m LlamaModel,
    ctx: LlamaContext<'m>,
    en_cache: Vec<LlamaToken>,
}

#[derive(Debug, Clone)]
pub struct Sortie {
    pub texte: String,
    /// Jetons du prompt réellement lus ; les autres venaient du prompt précédent.
    pub jetons_lus: usize,
    pub jetons_reutilises: usize,
    pub jetons_ecrits: usize,
    /// Temps passé à lire le prompt, à calculer les jetons écrits, à les choisir sous la grammaire.
    pub temps_lecture: Duration,
    pub temps_calcul: Duration,
    pub temps_choix: Duration,
}


/// Rang du plus grand ; le premier en cas d'égalité, comme llama.cpp.
fn premier_max(valeurs: impl Iterator<Item = (i32, f32)>) -> i32 {
    valeurs.fold((0, f32::NEG_INFINITY), |m, (i, l)| if l > m.1 { (i, l) } else { m }).0
}

/// Le jeton le plus probable parmi ceux que la grammaire permet.
///
/// Même choix que la grammaire suivie du plus probable, mais la grammaire n'examine tout le vocabulaire
/// que si le plus probable ne lui convient pas : la plupart du temps, elle ne vérifie qu'un jeton.
fn choisir(logits: &[f32], grammaire: &mut LlamaSampler) -> LlamaToken {
    let meilleur = LlamaToken(premier_max(logits.iter().enumerate().map(|(i, &l)| (i as i32, l))));
    let mut un = LlamaTokenDataArray::new(vec![LlamaTokenData::new(meilleur, 0.0, 0.0)], false);
    grammaire.apply(&mut un);
    if un.data[0].logit() != f32::NEG_INFINITY {
        return meilleur;
    }
    let tous = logits.iter().enumerate().map(|(i, &l)| LlamaTokenData::new(LlamaToken(i as i32), l, 0.0));
    let mut tous = LlamaTokenDataArray::new(tous.collect(), false);
    grammaire.apply(&mut tous);
    LlamaToken(premier_max(tous.data.iter().map(|d| (d.id().0, d.logit()))))
}

impl Session<'_> {
    /// Lit `debut` (la consigne), ou reprend sa lecture enregistrée dans `dossier`.
    ///
    /// La lecture de la consigne prend près d'une minute ; la reprendre, une fraction de seconde.
    /// Le fichier dépend du modèle et du texte exact : un autre modèle ou une autre consigne en refait un.
    /// Rend `true` si la lecture enregistrée a servi.
    pub fn lire_consigne(&mut self, debut: &str, dossier: &Path) -> Result<bool, Erreur> {
        let jetons = self.modele.vocab().tokenize(debut.as_bytes(), true, true);
        if jetons.len() + JETONS_MAX >= CONTEXTE as usize {
            return Err(Erreur(format!("consigne de {} jetons", jetons.len())));
        }
        let fichier = self.fichier_consigne(&jetons, dossier);
        if fichier.exists() {
            match self.ctx.state_seq_load_file(&fichier, 0, jetons.len()) {
                Ok((lus, _)) if lus == jetons => {
                    self.en_cache = lus;
                    return Ok(true);
                }
                // Fichier abîmé ou d'une autre version de llama.cpp : on relit la consigne.
                _ => {
                    self.ctx.clear_kv_cache();
                    self.en_cache.clear();
                    let _ = std::fs::remove_file(&fichier);
                }
            }
        }
        let commun = self.en_cache.iter().zip(&jetons).take_while(|(a, b)| a == b).count();
        if commun < jetons.len() {
            self.ctx.clear_kv_cache_seq(Some(0), Some(commun as u32), None).map_err(erreur)?;
            self.en_cache.truncate(commun);
            let mut lot = LlamaBatch::new(CONTEXTE as usize, 1);
            for (i, &j) in jetons[commun..].iter().enumerate() {
                lot.add(j, (commun + i) as i32, &[0], false).map_err(erreur)?;
            }
            self.ctx.decode(&mut lot).map_err(erreur)?;
            self.en_cache.extend_from_slice(&jetons[commun..]);
        }
        // Écrit à côté puis renommé : un arrêt brutal ne laisse pas de fichier à moitié écrit.
        std::fs::create_dir_all(dossier).map_err(erreur)?;
        let provisoire = fichier.with_extension("provisoire");
        self.ctx.state_seq_save_file(&provisoire, 0, &jetons).map_err(erreur)?;
        std::fs::rename(&provisoire, &fichier).map_err(erreur)?;
        Ok(false)
    }

    fn fichier_consigne(&self, jetons: &[LlamaToken], dossier: &Path) -> PathBuf {
        let mut h = Sha256::new();
        h.update(format!("{} {} {CONTEXTE}", self.modele.n_params(), self.modele.size()));
        for j in jetons {
            h.update(j.0.to_le_bytes());
        }
        let empreinte = format!("{:x}", h.finalize());
        dossier.join(format!("consigne-{}.etat", &empreinte[..16]))
    }

    /// Complète `prompt` en température 0, sous la contrainte de la grammaire.
    pub fn completer(&mut self, prompt: &str, grammaire: &str) -> Result<Sortie, Erreur> {
        let vocab = self.modele.vocab();
        let jetons = vocab.tokenize(prompt.as_bytes(), true, true);
        if jetons.is_empty() || jetons.len() + JETONS_MAX > CONTEXTE as usize {
            return Err(Erreur(format!("prompt de {} jetons", jetons.len())));
        }
        // Début commun avec ce qui est déjà en mémoire. Au moins un jeton est relu, pour avoir la suite.
        let commun = self.en_cache.iter().zip(&jetons).take_while(|(a, b)| a == b).count().min(jetons.len() - 1);
        self.ctx.clear_kv_cache_seq(Some(0), Some(commun as u32), None).map_err(erreur)?;
        self.en_cache.truncate(commun);

        let reste = &jetons[commun..];
        let mut lot = LlamaBatch::new(CONTEXTE as usize, 1);
        for (i, &j) in reste.iter().enumerate() {
            lot.add(j, (commun + i) as i32, &[0], i + 1 == reste.len()).map_err(erreur)?;
        }
        let depart = Instant::now();
        self.ctx.decode(&mut lot).map_err(erreur)?;
        let temps_lecture = depart.elapsed();
        self.en_cache.extend_from_slice(reste);

        let mut grammaire = LlamaSampler::grammar(self.modele, grammaire, "root").map_err(erreur)?;
        let (mut octets, mut ecrits, mut indice) = (Vec::new(), 0, lot.n_tokens() - 1);
        let (mut temps_calcul, mut temps_choix) = (Duration::ZERO, Duration::ZERO);
        while ecrits < JETONS_MAX {
            let depart = Instant::now();
            let j = choisir(self.ctx.get_logits_ith(indice), &mut grammaire);
            temps_choix += depart.elapsed();
            if vocab.is_eog(j) {
                break;
            }
            grammaire.try_accept(j).map_err(erreur)?;
            octets.extend(vocab.token_to_piece(j, false, None));
            ecrits += 1;
            lot.clear();
            lot.add(j, self.en_cache.len() as i32, &[0], true).map_err(erreur)?;
            let depart = Instant::now();
            self.ctx.decode(&mut lot).map_err(erreur)?;
            temps_calcul += depart.elapsed();
            self.en_cache.push(j);
            indice = 0;
        }
        Ok(Sortie {
            texte: String::from_utf8_lossy(&octets).into_owned(),
            jetons_lus: reste.len(),
            jetons_reutilises: commun,
            jetons_ecrits: ecrits,
            temps_lecture,
            temps_calcul,
            temps_choix,
        })
    }
}
