//! Tableau de résultat : des colonnes nommées et des lignes de valeurs JSON.
//!
//! Les valeurs sont celles que l'écran affiche : texte, nombre, date (« 2026-12-08 ») ou vide.

use chrono::{Duration, NaiveDate};
use duckdb::types::{TimeUnit, ValueRef};
use serde_json::{Number, Value};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tableau {
    pub colonnes: Vec<String>,
    pub lignes: Vec<Vec<Value>>,
}

/// Nombre JSON ; vide s'il n'est pas fini (division par zéro).
pub fn nombre(x: f64) -> Value {
    Number::from_f64(x).map_or(Value::Null, Value::Number)
}

pub fn date(d: NaiveDate) -> Value {
    Value::String(d.format("%Y-%m-%d").to_string())
}

/// Valeur d'une cellule en nombre ; `None` si elle est vide ou n'est pas un nombre.
pub fn reel(v: &Value) -> Option<f64> {
    v.as_f64()
}

impl Tableau {
    pub fn new(colonnes: &[&str]) -> Self {
        Tableau { colonnes: colonnes.iter().map(|c| c.to_string()).collect(), lignes: Vec::new() }
    }

    /// Le tableau en CSV, comme `en_csv` de la maquette : « ; » entre les colonnes, virgule décimale, UTF-8 avec BOM
    /// pour qu'Excel lise les accents. Un texte qui contient « ; », un guillemet ou un retour à la ligne est mis entre guillemets.
    pub fn en_csv(&self) -> String {
        fn cellule(v: &Value) -> String {
            let t = match v {
                Value::Null => String::new(),
                Value::Bool(b) => if *b { "True" } else { "False" }.into(),
                Value::Number(n) => n.to_string().replace('.', ","),
                Value::String(s) => s.clone(),
                autre => autre.to_string(),
            };
            if t.contains([';', '"', '\n', '\r']) { format!("\"{}\"", t.replace('"', "\"\"")) } else { t }
        }
        let entete: Vec<Value> = self.colonnes.iter().map(|c| Value::String(c.clone())).collect();
        let mut sortie = String::from("\u{feff}");
        for ligne in std::iter::once(&entete).chain(self.lignes.iter()) {
            sortie += &ligne.iter().map(cellule).collect::<Vec<_>>().join(";");
            sortie += "\n";
        }
        sortie
    }

    pub fn est_vide(&self) -> bool {
        self.lignes.is_empty()
    }

    pub fn len(&self) -> usize {
        self.lignes.len()
    }

    /// Rang d'une colonne. Une colonne absente est une erreur de programmation.
    pub fn col(&self, nom: &str) -> usize {
        self.colonnes.iter().position(|c| c == nom).unwrap_or_else(|| panic!("colonne absente : {nom}"))
    }

    pub fn a(&self, nom: &str) -> bool {
        self.colonnes.iter().any(|c| c == nom)
    }

    pub fn valeurs<'a>(&'a self, nom: &str) -> impl Iterator<Item = &'a Value> + 'a {
        let i = self.col(nom);
        self.lignes.iter().map(move |l| &l[i])
    }

    /// Somme d'une colonne, vides exclus.
    pub fn somme(&self, nom: &str) -> f64 {
        somme_exacte(self.valeurs(nom).filter_map(Value::as_f64))
    }

    pub fn tout_vide(&self, nom: &str) -> bool {
        self.valeurs(nom).all(Value::is_null)
    }

    pub fn retirer(&mut self, nom: &str) {
        let i = self.col(nom);
        self.colonnes.remove(i);
        for l in &mut self.lignes {
            l.remove(i);
        }
    }

    pub fn ajouter(&mut self, nom: &str, valeurs: Vec<Value>) {
        self.colonnes.push(nom.to_string());
        for (l, v) in self.lignes.iter_mut().zip(valeurs) {
            l.push(v);
        }
    }

    pub fn inserer(&mut self, rang: usize, nom: &str, valeurs: Vec<Value>) {
        self.colonnes.insert(rang, nom.to_string());
        for (l, v) in self.lignes.iter_mut().zip(valeurs) {
            l.insert(rang, v);
        }
    }

    /// Ne garde que ces colonnes, dans cet ordre.
    pub fn choisir(&mut self, noms: &[&str]) {
        let rangs: Vec<usize> = noms.iter().map(|n| self.col(n)).collect();
        self.colonnes = noms.iter().map(|n| n.to_string()).collect();
        for l in &mut self.lignes {
            *l = rangs.iter().map(|&i| l[i].clone()).collect();
        }
    }

    pub fn garder(&mut self, n: Option<usize>) {
        if let Some(n) = n {
            self.lignes.truncate(n);
        }
    }

    pub fn premiere(&self, nom: &str) -> &Value {
        &self.lignes[0][self.col(nom)]
    }
}

/// Somme compensée (Neumaier) : sans l'erreur d'arrondi qui s'accumule dans une addition simple.
/// 23 834,50 € reste 23 834,50, et l'arrondi au pair donne 23 834 comme la maquette.
pub fn somme_exacte(valeurs: impl Iterator<Item = f64>) -> f64 {
    let (mut s, mut c) = (0.0_f64, 0.0_f64);
    for x in valeurs {
        let t = s + x;
        c += if s.abs() >= x.abs() { (s - t) + x } else { (x - t) + s };
        s = t;
    }
    s + c
}

/// Valeur DuckDB en valeur JSON.
pub fn valeur(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Boolean(b) => Value::Bool(b),
        ValueRef::TinyInt(i) => i.into(),
        ValueRef::SmallInt(i) => i.into(),
        ValueRef::Int(i) => i.into(),
        ValueRef::BigInt(i) => i.into(),
        ValueRef::HugeInt(i) => i64::try_from(i).map_or_else(|_| nombre(i as f64), Value::from),
        ValueRef::UTinyInt(i) => i.into(),
        ValueRef::USmallInt(i) => i.into(),
        ValueRef::UInt(i) => i.into(),
        ValueRef::UBigInt(i) => i.into(),
        ValueRef::Float(x) => nombre(x as f64),
        ValueRef::Double(x) => nombre(x),
        ValueRef::Decimal(d) => nombre(d.to_string().parse().unwrap_or(f64::NAN)),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Date32(j) => date(NaiveDate::from_ymd_opt(1970, 1, 1).unwrap() + Duration::days(j as i64)),
        ValueRef::Timestamp(unite, t) => {
            let micro = match unite {
                TimeUnit::Second => t * 1_000_000,
                TimeUnit::Millisecond => t * 1_000,
                TimeUnit::Microsecond => t,
                TimeUnit::Nanosecond => t / 1_000,
            };
            let instant = chrono::DateTime::from_timestamp_micros(micro).map(|d| d.naive_utc());
            match instant {
                Some(i) if i.time() == chrono::NaiveTime::MIN => date(i.date()),
                Some(i) => Value::String(i.format("%Y-%m-%dT%H:%M:%S").to_string()),
                None => Value::Null,
            }
        }
        ValueRef::List(..) | ValueRef::Array(..) => {
            // Listes : lues par `to_owned`, puis converties.
            liste(v.to_owned())
        }
        autre => Value::String(format!("{:?}", autre.to_owned())),
    }
}

fn liste(v: duckdb::types::Value) -> Value {
    use duckdb::types::Value as V;
    match v {
        V::List(l) | V::Array(l) => Value::Array(l.into_iter().map(liste).collect()),
        V::Null => Value::Null,
        V::Text(t) => Value::String(t),
        V::Double(x) => nombre(x),
        V::BigInt(i) => i.into(),
        V::Int(i) => i.into(),
        autre => Value::String(format!("{autre:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn csv_comme_la_maquette() {
        let mut t = Tableau::new(&["Client", "Montant", "Nb", "Actif"]);
        t.lignes.push(vec![json!("Café; bar"), json!(1234.5), json!(3), json!(true)]);
        t.lignes.push(vec![json!("Dit \"Le\""), json!(10.0), Value::Null, json!(false)]);
        assert_eq!(
            t.en_csv(),
            "\u{feff}Client;Montant;Nb;Actif\n\"Café; bar\";1234,5;3;True\n\"Dit \"\"Le\"\"\";10,0;;False\n"
        );
    }
}
