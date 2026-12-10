//! Base DuckDB et premiers calculs. Même schéma et mêmes définitions que la maquette (`reference/`).
//!
//! « Aujourd'hui » n'est jamais lu dans l'horloge à l'intérieur d'un calcul : la date de référence
//! des analyses est la dernière date de commande ou de facture de la base (`bornes`).

mod format;
pub mod tableau;

use std::path::Path;

use chrono::{Datelike, Duration, NaiveDate};
use duckdb::{Connection, params_from_iter};

pub use duckdb::ToSql;
pub use format::{du_au, euros, jour, nb, pluriel, pourcent, taux, unites};
pub use tableau::Tableau;

#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    #[error("base : {0}")]
    Base(#[from] duckdb::Error),
    #[error("fichier : {0}")]
    Fichier(#[from] std::io::Error),
    #[error("la base ne contient aucune commande")]
    BaseVide,
}

pub type Resultat<T> = Result<T, Erreur>;

/// Ce qui restreint un calcul : une période et des noms par axe.
#[derive(Debug, Clone, PartialEq)]
pub struct Filtre {
    pub debut: NaiveDate,
    pub fin: NaiveDate,
    pub client: Vec<String>,
    pub ville: Vec<String>,
    pub famille: Vec<String>,
    pub produit: Vec<String>,
    pub groupement: Vec<String>,
    pub commercial: Vec<String>,
}

impl Filtre {
    pub fn periode(debut: NaiveDate, fin: NaiveDate) -> Self {
        Filtre { debut, fin, client: vec![], ville: vec![], famille: vec![], produit: vec![], groupement: vec![], commercial: vec![] }
    }

    /// Les axes dans l'ordre de la maquette : c'est aussi l'ordre d'affichage du périmètre.
    pub fn axes(&self) -> [(&'static str, &Vec<String>); 6] {
        [("client", &self.client), ("ville", &self.ville), ("famille", &self.famille), ("produit", &self.produit),
         ("groupement", &self.groupement), ("commercial", &self.commercial)]
    }

    /// Condition SQL et ses valeurs, sur les vues `ventes` ou `commandes`.
    pub fn sql(&self, avec_dates: bool) -> (String, Vec<Box<dyn ToSql>>) {
        let mut morceaux = vec!["true".to_string()];
        let mut valeurs: Vec<Box<dyn ToSql>> = vec![];
        if avec_dates {
            morceaux.push("date_vente BETWEEN ? AND ?".into());
            valeurs.push(Box::new(self.debut));
            valeurs.push(Box::new(self.fin));
        }
        for (colonne, choix) in self.axes() {
            if !choix.is_empty() {
                morceaux.push(format!("{colonne} IN ({})", vec!["?"; choix.len()].join(", ")));
                valeurs.extend(choix.iter().map(|n| Box::new(n.clone()) as Box<dyn ToSql>));
            }
        }
        (morceaux.join(" AND "), valeurs)
    }

    /// « — Boulangerie Moreau » ; rien si aucun nom n'est cité.
    pub fn perimetre(&self) -> String {
        let noms: Vec<&str> = self.axes().iter().flat_map(|(_, n)| n.iter().map(String::as_str)).collect();
        match noms.len() {
            0 => String::new(),
            1..=3 => format!(" — {}", noms.join(", ")),
            n => format!(" — {} et {} autres", noms[..3].join(", "), n - 3),
        }
    }
}

/// Indicateurs des ventes facturées d'un filtre.
#[derive(Debug, Clone, PartialEq)]
pub struct Indicateurs {
    pub ca: f64,
    pub clients: i64,
    pub produits: i64,
    pub lignes: i64,
    pub remise: Option<f64>,
    pub marge: Option<f64>,
    pub taux_marge: Option<f64>,
    pub part_marge: Option<f64>,
}

// Remise moyenne pondérée par les montants, sur les lignes dont le montant avant remise est connu.
const REMISE: &str = "(1 - sum(montant) FILTER (montant_brut IS NOT NULL)::DOUBLE / nullif(sum(montant_brut), 0)) * 100";
// Marge brute : montant net moins coût de revient, sur les lignes dont le coût est connu.
const MARGE: &str = "(sum(montant) FILTER (cout_revient IS NOT NULL)::DOUBLE - sum(cout_revient))";

pub struct Base {
    con: Connection,
}

impl Base {
    /// Base de référence exportée par la maquette (`reference/base`) : schéma, puis une table par fichier Parquet.
    pub fn ouvrir_reference(dossier: &Path) -> Resultat<Self> {
        let con = Connection::open_in_memory()?;
        con.execute_batch(&std::fs::read_to_string(dossier.join("schema.sql"))?)?;
        for entree in std::fs::read_dir(dossier)? {
            let chemin = entree?.path();
            if chemin.extension().is_some_and(|e| e == "parquet") {
                let table = chemin.file_stem().unwrap().to_string_lossy().to_string();
                let fichier = chemin.to_string_lossy().replace('\\', "/").replace('\'', "''");
                con.execute_batch(&format!("COPY {table} FROM '{fichier}' (FORMAT parquet)"))?;
            }
        }
        Ok(Base { con })
    }

    /// Résultat d'une requête, en tableau.
    pub fn requete(&self, sql: &str, valeurs: &[Box<dyn ToSql>]) -> Resultat<Tableau> {
        let mut req = self.con.prepare(sql)?;
        let mut lignes = Vec::new();
        let mut curseur = req.query(params_from_iter(valeurs.iter()))?;
        while let Some(r) = curseur.next()? {
            let n = r.as_ref().column_count();
            lignes.push((0..n).map(|i| tableau::valeur(r.get_ref_unwrap(i))).collect());
        }
        let colonnes = curseur.as_ref().map(|s| s.column_names()).unwrap_or_default();
        Ok(Tableau { colonnes, lignes })
    }

    /// Une seule ligne de résultat.
    pub fn ligne<T>(&self, sql: &str, valeurs: &[Box<dyn ToSql>], f: impl FnOnce(&duckdb::Row<'_>) -> duckdb::Result<T>) -> Resultat<T> {
        Ok(self.con.query_row(sql, params_from_iter(valeurs.iter()), f)?)
    }

    /// Première et dernière date de commande ou de facture. La dernière sert de « date du jour » aux analyses.
    pub fn bornes(&self) -> Resultat<(NaiveDate, NaiveDate)> {
        let (debut, fin): (Option<NaiveDate>, Option<NaiveDate>) = self.con.query_row(
            "SELECT min(least(date_commande, date_facture)), max(greatest(date_commande, date_facture)) FROM lignes", [],
            |r| Ok((r.get(0)?, r.get(1)?)))?;
        debut.zip(fin).ok_or(Erreur::BaseVide)
    }

    pub fn indicateurs(&self, f: &Filtre) -> Resultat<Indicateurs> {
        let (ou, v) = f.sql(true);
        let sql = format!(
            "SELECT coalesce(sum(montant), 0)::DOUBLE, count(DISTINCT client), count(DISTINCT produit), count(*), {REMISE}, {MARGE},
                    ({MARGE} / nullif(sum(montant) FILTER (cout_revient IS NOT NULL), 0)::DOUBLE * 100),
                    (sum(montant) FILTER (cout_revient IS NOT NULL)::DOUBLE / nullif(sum(montant), 0)::DOUBLE * 100)
             FROM ventes WHERE {ou}");
        Ok(self.con.query_row(&sql, params_from_iter(v.iter()), |r| Ok(Indicateurs {
            ca: r.get(0)?, clients: r.get(1)?, produits: r.get(2)?, lignes: r.get(3)?,
            remise: r.get(4)?, marge: r.get(5)?, taux_marge: r.get(6)?, part_marge: r.get(7)?,
        }))?)
    }

    /// Dernière commande passée jusqu'à la fin de la période, facturée ou non.
    pub fn derniere_commande(&self, f: &Filtre) -> Resultat<Option<NaiveDate>> {
        let depuis_toujours = Filtre { debut: NaiveDate::from_ymd_opt(1, 1, 1).unwrap(), ..f.clone() };
        let (ou, v) = depuis_toujours.sql(true);
        Ok(self.con.query_row(&format!("SELECT max(date_vente) FROM commandes WHERE {ou} AND montant > 0"),
                              params_from_iter(v.iter()), |r| r.get(0))?)
    }

    /// Carnet de commandes : commandé et non facturé, toutes dates de commande. (montant, lignes)
    pub fn carnet(&self, f: &Filtre) -> Resultat<(f64, i64)> {
        let (ou, v) = f.sql(false);
        Ok(self.con.query_row(
            &format!("SELECT coalesce(sum(montant), 0)::DOUBLE, count(*) FROM commandes WHERE {ou} AND date_facture IS NULL"),
            params_from_iter(v.iter()), |r| Ok((r.get(0)?, r.get(1)?)))?)
    }

    /// Même période un an plus tôt, ou rien si les factures en base ne la couvrent pas en entier.
    pub fn periode_precedente(&self, f: &Filtre) -> Resultat<Option<Filtre>> {
        let premiere: Option<NaiveDate> = self.con.query_row("SELECT min(date_facture) FROM lignes", [], |r| r.get(0))?;
        let Some(premiere) = premiere else { return Ok(None) };
        let fin = f.fin.min(self.bornes()?.1);
        let avant = Filtre { debut: il_y_a_un_an(f.debut), fin: il_y_a_un_an(fin), ..f.clone() };
        // Au-delà d'un an, les deux périodes se chevaucheraient. Tolérance d'un mois :
        // une base qui commence au 1er janvier a souvent sa première vente quelques jours après.
        if f.debut > fin || avant.fin >= f.debut || avant.debut < premiere - Duration::days(31) {
            return Ok(None);
        }
        Ok(Some(avant))
    }
}

pub fn il_y_a_un_an(jour: NaiveDate) -> NaiveDate {
    jour.with_year(jour.year() - 1).unwrap_or_else(|| NaiveDate::from_ymd_opt(jour.year() - 1, 2, 28).unwrap())
}
