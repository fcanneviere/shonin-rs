//! Lecture d'un fichier de commandes, et des cellules comme la maquette les lit (pandas et `base.py`).

use std::io::Cursor;
use std::sync::LazyLock;

use calamine::{Data, Reader, open_workbook_auto_from_rs};
use chrono::{NaiveDate, NaiveDateTime};
use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::canonical_combining_class;

use crate::{Erreur, R};

/// Une cellule lue. Un CSV ne donne que du texte ; un Excel donne aussi des nombres et des dates.
#[derive(Debug, Clone, PartialEq)]
pub enum Cellule {
    Vide,
    Texte(String),
    Nombre(f64),
    Booleen(bool),
    Date(NaiveDateTime),
}

impl Cellule {
    /// Le texte de la cellule, comme `str()` de Python.
    pub fn texte(&self) -> String {
        match self {
            Cellule::Vide => String::new(),
            Cellule::Texte(t) => t.clone(),
            Cellule::Nombre(x) if x.fract() == 0.0 && x.abs() < 1e15 => format!("{}", *x as i64),
            Cellule::Nombre(x) => format!("{x}"),
            Cellule::Booleen(b) => if *b { "True".into() } else { "False".into() },
            Cellule::Date(d) => d.format("%Y-%m-%d %H:%M:%S").to_string(),
        }
    }
}

/// Le fichier lu : en-têtes, lignes non vides, et rang de chacune dans le fichier (pour citer les lignes rejetées).
#[derive(Debug, Clone, PartialEq)]
pub struct Brut {
    pub entetes: Vec<String>,
    pub lignes: Vec<Vec<Cellule>>,
    pub rangs: Vec<usize>,
}

/// Valeurs que pandas lit comme vides.
const VIDES: &[&str] = &["", "#N/A", "#N/A N/A", "#NA", "-1.#IND", "-1.#QNAN", "-NaN", "-nan", "1.#IND", "1.#QNAN", "<NA>", "N/A", "NA",
                         "NULL", "NaN", "None", "n/a", "nan", "null"];

fn cellule_texte(t: &str) -> Cellule {
    if VIDES.contains(&t) { Cellule::Vide } else { Cellule::Texte(t.to_string()) }
}

/// En-têtes sans espaces autour ; un en-tête répété est numéroté (« Montant », « Montant.1 »), comme pandas.
fn entetes(bruts: Vec<String>) -> Vec<String> {
    let mut vus: Vec<String> = Vec::new();
    for (i, e) in bruts.into_iter().enumerate() {
        let e = e.trim().to_string();
        let mut nom = if e.is_empty() { format!("Unnamed: {i}") } else { e.clone() };
        let mut n = 0;
        while vus.contains(&nom) {
            n += 1;
            nom = format!("{e}.{n}");
        }
        vus.push(nom);
    }
    vus
}

/// Lignes entièrement vides retirées, comme `dropna(how="all")`.
fn sans_lignes_vides(entetes: Vec<String>, lignes: Vec<Vec<Cellule>>) -> Brut {
    let largeur = entetes.len();
    let mut brut = Brut { entetes, lignes: vec![], rangs: vec![] };
    for (rang, mut l) in lignes.into_iter().enumerate() {
        l.resize(largeur, Cellule::Vide);
        if l.iter().any(|c| *c != Cellule::Vide) {
            brut.lignes.push(l);
            brut.rangs.push(rang);
        }
    }
    brut
}

/// Lit un CSV (UTF-8, sinon Windows ; séparateur deviné sur la première ligne) ou un Excel (.xlsx, .xlsm : première feuille).
pub fn lire_fichier(nom: &str, contenu: &[u8]) -> R<Brut> {
    let bas = nom.to_lowercase();
    if bas.ends_with(".xlsx") || bas.ends_with(".xlsm") {
        return lire_excel(contenu);
    }
    let texte = match std::str::from_utf8(contenu) {
        Ok(t) => t.strip_prefix('\u{feff}').unwrap_or(t).to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(contenu).0.into_owned(),
    };
    let entete = texte.split('\n').next().unwrap_or_default();
    // Le séparateur le plus présent dans la première ligne ; à égalité, le premier de la liste.
    let separateur = [';', '\t', ',', '|'].into_iter().rev().max_by_key(|s| entete.matches(*s).count()).unwrap_or(';');
    let mut lecteur = csv::ReaderBuilder::new().delimiter(separateur as u8).has_headers(false).flexible(true)
        .from_reader(texte.as_bytes());
    let mut enregistrements = Vec::new();
    for r in lecteur.records() {
        let r = r.map_err(|e| Erreur::Fichier(e.to_string()))?;
        if r.len() == 1 && r[0].trim().is_empty() {
            continue; // ligne blanche : pandas la saute
        }
        enregistrements.push(r.iter().map(String::from).collect::<Vec<_>>());
    }
    let mut lignes = enregistrements.into_iter();
    let tete = entetes(lignes.next().ok_or_else(|| Erreur::Fichier("le fichier est vide".into()))?);
    Ok(sans_lignes_vides(tete, lignes.map(|l| l.iter().map(|v| cellule_texte(v)).collect()).collect()))
}

fn lire_excel(contenu: &[u8]) -> R<Brut> {
    let mut classeur = open_workbook_auto_from_rs(Cursor::new(contenu.to_vec())).map_err(|e| Erreur::Fichier(e.to_string()))?;
    let feuille = classeur.worksheet_range_at(0).ok_or_else(|| Erreur::Fichier("aucune feuille".into()))?
        .map_err(|e| Erreur::Fichier(e.to_string()))?;
    let cellule = |d: &Data| match d {
        Data::Empty | Data::Error(_) => Cellule::Vide,
        Data::String(s) => cellule_texte(s),
        Data::Float(x) => Cellule::Nombre(*x),
        Data::Int(i) => Cellule::Nombre(*i as f64),
        Data::Bool(b) => Cellule::Booleen(*b),
        Data::DateTime(d) => d.as_datetime().map_or(Cellule::Vide, Cellule::Date),
        Data::DateTimeIso(s) => NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").map_or_else(|_| cellule_texte(s), Cellule::Date),
        Data::DurationIso(s) => cellule_texte(s),
    };
    let mut lignes = feuille.rows();
    let tete = entetes(lignes.next().ok_or_else(|| Erreur::Fichier("la feuille est vide".into()))?.iter().map(|d| cellule(d).texte()).collect());
    Ok(sans_lignes_vides(tete, lignes.map(|l| l.iter().map(cellule).collect()).collect()))
}

/// Minuscules, sans accent ni ponctuation : sert à toutes les comparaisons de texte.
pub fn normaliser(texte: &str) -> String {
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

/// Formats de date essayés, dans l'ordre de la maquette, avec les règles de `strptime` de Python
/// (jour et mois sur un ou deux chiffres, année sur quatre ou deux).
static FORMATS: LazyLock<Vec<(Regex, [char; 3])>> = LazyLock::new(|| {
    let (j, m, a4, a2) = ("(3[01]|[12]\\d|0[1-9]|[1-9]| [1-9])", "(1[0-2]|0[1-9]|[1-9])", "(\\d\\d\\d\\d)", "(\\d\\d)");
    [
        (format!("{j}/{m}/{a4}"), ['j', 'm', 'A']),
        (format!("{a4}-{m}-{j}"), ['A', 'm', 'j']),
        (format!("{j}/{m}/{a2}"), ['j', 'm', 'a']),
        (format!("{j}-{m}-{a4}"), ['j', 'm', 'A']),
        (format!("{j}\\.{m}\\.{a4}"), ['j', 'm', 'A']),
        (format!("{a4}/{m}/{j}"), ['A', 'm', 'j']),
        (format!("{a4}{m}{j}"), ['A', 'm', 'j']),
    ]
    .into_iter()
    .map(|(r, ordre)| (Regex::new(&format!("^(?:{r})$")).unwrap(), ordre))
    .collect()
});

fn date_texte(t: &str) -> Option<NaiveDate> {
    let t = t.trim().split([' ', 'T']).next().unwrap_or_default();
    FORMATS.iter().find_map(|(r, ordre)| {
        let c = r.captures(t)?;
        let (mut jour, mut mois, mut an) = (0, 0, 0);
        for (i, quoi) in ordre.iter().enumerate() {
            let v: i32 = c[i + 1].trim().parse().ok()?;
            match quoi {
                'j' => jour = v as u32,
                'm' => mois = v as u32,
                'A' => an = v,
                _ => an = if v < 69 { 2000 + v } else { 1900 + v },
            }
        }
        NaiveDate::from_ymd_opt(an, mois, jour)
    })
}

/// Une date, quelle que soit sa forme. `None` si illisible.
pub fn lire_date(c: &Cellule) -> Option<NaiveDate> {
    match c {
        Cellule::Vide => None,
        Cellule::Date(d) => Some(d.date()),
        autre => date_texte(&autre.texte()),
    }
}

static BOUCHE_TROU: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0\s/.:-]*$").unwrap());

/// Cellule vide, ou date bouche-trou des logiciels de gestion (00/00/0000, 01/01/1900).
pub fn date_vide(c: &Cellule) -> bool {
    if *c == Cellule::Vide || BOUCHE_TROU.is_match(&c.texte()) {
        return true;
    }
    lire_date(c).is_some_and(|d| d.format("%Y").to_string().parse::<i32>().unwrap_or(0) <= 1900)
}

static NOMBRE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:\d+(?:\.\d*)?|\.\d+)$").unwrap());
static BLANCS_EUROS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\s€]|EUR").unwrap());

/// Comprend « 1 234,56 € », « 1.234,56 », « 12,50- » et « (12,50) ».
pub fn lire_nombre(c: &Cellule) -> Option<f64> {
    let texte = match c {
        Cellule::Vide => return None,
        Cellule::Nombre(x) => return Some(*x),
        Cellule::Booleen(b) => return Some(if *b { 1.0 } else { 0.0 }),
        autre => autre.texte(),
    };
    let texte = BLANCS_EUROS.replace_all(&texte, "").to_string();
    let negatif = texte.starts_with(['-', '(']) || texte.ends_with('-');
    let mut texte = texte.trim_matches(['-', '(', ')', '+']).to_string();
    if texte.contains(',') && texte.contains('.') {
        let milliers = if texte.rfind(',') > texte.rfind('.') { "." } else { "," };
        texte = texte.replace(milliers, "");
    }
    let texte = texte.replace(',', ".");
    if !NOMBRE.is_match(&texte) {
        return None;
    }
    let x: f64 = texte.parse().ok()?;
    Some(if negatif { -x } else { x })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Cellule {
        Cellule::Texte(s.into())
    }

    #[test]
    fn nombres_comme_la_maquette() {
        for (texte, attendu) in [("1 234,56 €", Some(1234.56)), ("1.234,56", Some(1234.56)), ("1,234.56", Some(1234.56)),
                                 ("12,50-", Some(-12.5)), ("(12,50)", Some(-12.5)), ("+3", Some(3.0)), ("abc", None), (".5", Some(0.5)),
                                 ("12.", Some(12.0)), ("1 500 EUR", Some(1500.0)), ("", None)] {
            assert_eq!(lire_nombre(&t(texte)), attendu, "« {texte} »");
        }
    }

    #[test]
    fn dates_comme_la_maquette() {
        let d = |a, m, j| NaiveDate::from_ymd_opt(a, m, j);
        for (texte, attendu) in [("03/11/2026", d(2026, 11, 3)), ("3/1/2026", d(2026, 1, 3)), ("2026-11-02 08:00:00", d(2026, 11, 2)),
                                 ("2026-12-01T10:30:00", d(2026, 12, 1)), ("06/10/26", d(2026, 10, 6)), ("06/10/75", d(1975, 10, 6)),
                                 ("20261203", d(2026, 12, 3)), ("31/02/2026", None), ("03.11.2026", d(2026, 11, 3)),
                                 ("2026/11/03", d(2026, 11, 3)), ("03-11-2026", d(2026, 11, 3))] {
            assert_eq!(lire_date(&t(texte)), attendu, "« {texte} »");
        }
        assert!(date_vide(&t("00/00/0000")) && date_vide(&t("01/01/1900")) && date_vide(&Cellule::Vide) && !date_vide(&t("31/02/2026")));
    }

    #[test]
    fn normaliser_comme_la_maquette() {
        assert_eq!(normaliser("N° commande"), "n commande");
        assert_eq!(normaliser("  Qté  facturée "), "qte facturee");
        assert_eq!(normaliser("Cœur d'Œuf"), "coeur d oeuf");
    }
}
