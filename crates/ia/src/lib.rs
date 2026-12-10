//! Moteur d'inférence, dans le programme : llama.cpp sur le processeur.
//!
//! Le modèle traduit une question en fiche JSON. Il ne voit aucune donnée, ne reçoit pas la conversation
//! et ne produit aucun chiffre. La grammaire tirée du format JSON l'empêche d'écrire autre chose qu'une fiche.

use std::num::NonZeroU32;
use std::path::Path;

use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;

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
pub fn fils_par_defaut() -> i32 {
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
}

impl Session<'_> {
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
        self.ctx.decode(&mut lot).map_err(erreur)?;
        self.en_cache.extend_from_slice(reste);

        // `sample` applique la grammaire, choisit le plus probable et l'enregistre dans la grammaire.
        let mut choix = LlamaSampler::chain_simple([
            LlamaSampler::grammar(self.modele, grammaire, "root").map_err(erreur)?,
            LlamaSampler::greedy(),
        ]);
        let (mut octets, mut ecrits, mut indice) = (Vec::new(), 0, lot.n_tokens() - 1);
        for _ in 0..JETONS_MAX {
            let j = choix.sample(&self.ctx, indice);
            if vocab.is_eog(j) {
                break;
            }
            octets.extend(vocab.token_to_piece(j, false, None));
            ecrits += 1;
            lot.clear();
            lot.add(j, self.en_cache.len() as i32, &[0], true).map_err(erreur)?;
            self.ctx.decode(&mut lot).map_err(erreur)?;
            self.en_cache.push(j);
            indice = 0;
        }
        Ok(Sortie {
            texte: String::from_utf8_lossy(&octets).into_owned(),
            jetons_lus: reste.len(),
            jetons_reutilises: commun,
            jetons_ecrits: ecrits,
        })
    }
}
