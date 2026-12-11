//! Mise en forme des nombres et des dates, au caractère près comme la maquette.
//! Séparateur de milliers : espace fine insécable (U+202F). Avant € et % : espace insécable (U+00A0).

use chrono::NaiveDate;

/// Chiffres groupés par trois : « 278 332 ». Arrondi à l'entier, moitié au pair comme Python.
pub fn milliers(valeur: f64) -> String {
    let brut = format!("{valeur:.0}");
    let (signe, chiffres) = brut.strip_prefix('-').map_or(("", brut.as_str()), |c| ("-", c));
    let mut groupes = Vec::new();
    let mut reste = chiffres;
    while reste.len() > 3 {
        let (tete, queue) = reste.split_at(reste.len() - 3);
        groupes.push(queue);
        reste = tete;
    }
    groupes.push(reste);
    groupes.reverse();
    format!("{signe}{}", groupes.join("\u{202f}"))
}

/// « 278 332 € » ; « 0 € » plutôt que « -0 € ».
pub fn euros(montant: f64) -> String {
    let texte = format!("{}\u{a0}€", milliers(montant));
    texte.replace("-0\u{a0}", "0\u{a0}")
}

/// « 1 234 unités »
pub fn unites(valeur: f64) -> String {
    format!("{} unités", milliers(valeur))
}

/// « +4,0 % »
pub fn pourcent(valeur: f64) -> String {
    format!("{valeur:+.1}\u{a0}%").replace('.', ",")
}

/// « 25,0 % »
pub fn taux(valeur: f64) -> String {
    format!("{valeur:.1}\u{a0}%").replace('.', ",")
}

pub fn jour(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

pub fn du_au(debut: NaiveDate, fin: NaiveDate) -> String {
    format!("du {} au {}", jour(debut), jour(fin))
}

/// client actif → clients actifs ; commercial → commerciaux
pub fn pluriel(nom: &str) -> String {
    nom.split(' ')
        .map(|m| m.strip_suffix("al").map_or(format!("{m}s"), |r| format!("{r}aux")))
        .collect::<Vec<_>>()
        .join(" ")
}

/// nb(1, "client actif") → 1 client actif ; nb(3, …) → 3 clients actifs
pub fn nb(n: i64, nom: &str) -> String {
    if n < 2 { format!("{n} {nom}") } else { format!("{n} {}", pluriel(nom)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comme_la_maquette() {
        assert_eq!(euros(278332.4), "278\u{202f}332\u{a0}€");
        assert_eq!(euros(-0.4), "0\u{a0}€");
        assert_eq!(euros(-1234.0), "-1\u{202f}234\u{a0}€");
        assert_eq!(euros(999.0), "999\u{a0}€");
        assert_eq!(pourcent(-0.8), "-0,8\u{a0}%");
        assert_eq!(pourcent(4.0), "+4,0\u{a0}%");
        assert_eq!(nb(1, "client actif"), "1 client actif");
        assert_eq!(nb(3, "commercial"), "3 commerciaux");
    }
}

/// Minuscules, sans accent ni ponctuation : sert à toutes les comparaisons de texte. Comme `base.normaliser` de la maquette.
pub fn normaliser(texte: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    use unicode_normalization::char::canonical_combining_class;
    let bas = texte.to_lowercase().replace('œ', "oe").replace('æ', "ae");
    let sans_accents: String = bas.nfkd().filter(|c| canonical_combining_class(*c) == 0).collect();
    let mut sortie = String::new();
    for c in sans_accents.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            sortie.push(c);
        } else if !sortie.ends_with(' ') {
            sortie.push(' ');
        }
    }
    sortie.trim().to_string()
}
