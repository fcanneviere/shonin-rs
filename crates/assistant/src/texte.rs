//! Outils de texte : mise à plat des mots, ressemblance de deux mots, expressions régulières gardées en mémoire.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use fancy_regex::{Captures, Regex};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Minuscules, sans accent ni ponctuation : sert à toutes les comparaisons de texte. Comme `base.normaliser` de la maquette.
pub fn normaliser(texte: &str) -> String {
    let bas = texte.to_lowercase().replace('œ', "oe").replace('æ', "ae");
    let sans_accents: String = bas.nfkd().filter(|c| !is_combining_mark(*c)).collect();
    let mut sortie = String::with_capacity(sans_accents.len());
    let mut blanc = false;
    for c in sans_accents.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if blanc && !sortie.is_empty() {
                sortie.push(' ');
            }
            blanc = false;
            sortie.push(c);
        } else {
            blanc = true;
        }
    }
    sortie
}

/// Les mots séparés par des blancs, comme `str.split()`.
pub fn espaces(texte: &str) -> String {
    texte.split_whitespace().collect::<Vec<_>>().join(" ")
}

static CACHE: LazyLock<Mutex<HashMap<String, &'static Regex>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Expression régulière compilée une fois. Une expression fausse est une erreur de programmation.
pub fn rx(motif: &str) -> &'static Regex {
    let mut cache = CACHE.lock().unwrap();
    if let Some(r) = cache.get(motif) {
        return r;
    }
    let r: &'static Regex = Box::leak(Box::new(Regex::new(motif).unwrap_or_else(|e| panic!("motif {motif:?} : {e}"))));
    cache.insert(motif.to_string(), r);
    r
}

/// `re.search`
pub fn cherche<'t>(motif: &str, texte: &'t str) -> Option<Captures<'t>> {
    rx(motif).captures(texte).ok().flatten()
}

pub fn trouve(motif: &str, texte: &str) -> bool {
    rx(motif).is_match(texte).unwrap_or(false)
}

/// `re.match` : au début du texte.
pub fn au_debut(motif: &str, texte: &str) -> bool {
    trouve(&format!("^(?:{motif})"), texte)
}

/// `re.fullmatch`
pub fn entier(motif: &str, texte: &str) -> bool {
    trouve(&format!("^(?:{motif})$"), texte)
}

/// `re.sub` : remplace toutes les occurrences. Les groupes s'écrivent `${1}`.
pub fn remplace(motif: &str, par: &str, texte: &str) -> String {
    rx(motif).replace_all(texte, par).into_owned()
}

/// `re.subn` : remplace et compte.
pub fn remplace_compte(motif: &str, par: &str, texte: &str) -> (String, usize) {
    let n = rx(motif).find_iter(texte).filter(|m| m.is_ok()).count();
    (remplace(motif, par, texte), n)
}

/// Groupe d'une correspondance, vide s'il n'a pas participé.
pub fn groupe<'t>(c: &Captures<'t>, i: usize) -> Option<&'t str> {
    c.get(i).map(|m| m.as_str())
}

/// Ressemblance de deux textes, comme `difflib.SequenceMatcher(None, a, b).ratio()` : 2 × caractères communs / longueur totale.
pub fn ratio(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let total = a.len() + b.len();
    if total == 0 {
        return 1.0;
    }
    2.0 * communs(&a, &b) as f64 / total as f64
}

/// Somme des blocs communs, trouvés comme difflib : le plus long d'abord, puis de part et d'autre.
fn communs(a: &[char], b: &[char]) -> usize {
    let mut pile = vec![(0, a.len(), 0, b.len())];
    let mut n = 0;
    while let Some((alo, ahi, blo, bhi)) = pile.pop() {
        let (i, j, k) = plus_long(a, b, alo, ahi, blo, bhi);
        if k > 0 {
            n += k;
            if alo < i && blo < j {
                pile.push((alo, i, blo, j));
            }
            if i + k < ahi && j + k < bhi {
                pile.push((i + k, ahi, j + k, bhi));
            }
        }
    }
    n
}

/// `find_longest_match` sans éléments ignorés : le bloc le plus long, le plus tôt dans `a`, puis dans `b`.
fn plus_long(a: &[char], b: &[char], alo: usize, ahi: usize, blo: usize, bhi: usize) -> (usize, usize, usize) {
    let (mut mi, mut mj, mut mk) = (alo, blo, 0);
    let mut longueurs: HashMap<usize, usize> = HashMap::new();
    for i in alo..ahi {
        let mut nouvelles = HashMap::new();
        for j in blo..bhi {
            if a[i] == b[j] {
                let k = if j > 0 { longueurs.get(&(j - 1)).copied().unwrap_or(0) } else { 0 } + 1;
                nouvelles.insert(j, k);
                if k > mk {
                    (mi, mj, mk) = (i + 1 - k, j + 1 - k, k);
                }
            }
        }
        longueurs = nouvelles;
    }
    (mi, mj, mk)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn mise_a_plat() {
        assert_eq!(normaliser("  Œufs plein-air x180 ! Café"), "oeufs plein air x180 cafe");
        assert_eq!(normaliser("L'Hôtel du Port"), "l hotel du port");
    }

    #[test]
    fn ressemblance_comme_difflib() {
        assert!((ratio("chifre", "chiffre") - 12.0 / 13.0).abs() < 1e-12);
        assert!((ratio("abcd", "bcda") - 0.75).abs() < 1e-12);
        assert_eq!(ratio("", ""), 1.0);
    }
}
