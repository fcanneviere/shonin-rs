//! Import des commandes (`base.py` de la maquette) : lecture d'un CSV ou d'un Excel, colonnes reconnues d'après leurs en-têtes,
//! dates, montants et remises lus comme les écrivent les logiciels de gestion, puis remplacement des lignes en base.
//! Réimporter le même fichier ne double rien.

pub mod fiches;
pub mod lecture;

use std::collections::BTreeSet;

use base::{Base, ToSql};
use chrono::NaiveDate;

pub use lecture::{Brut, Cellule, date_vide, lire_date, lire_fichier, lire_nombre, normaliser};

#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    #[error("Fichier illisible : {0}")]
    Fichier(String),
    #[error("Aucune ligne valide à importer.")]
    Vide,
    #[error(transparent)]
    Base(#[from] base::Erreur),
}

pub type R<T> = Result<T, Erreur>;

/// Colonne de la table `lignes` : (nom, libellé, obligatoire, en-têtes reconnus, déjà normalisés).
pub struct Colonne {
    pub nom: &'static str,
    pub libelle: &'static str,
    pub obligatoire: bool,
    pub noms: &'static [&'static str],
}

/// Colonnes d'une ligne de commande, dans l'ordre où la maquette les cherche.
pub const COLONNES: &[Colonne] = &[
    Colonne { nom: "numero", libelle: "N° de commande", obligatoire: false, noms: &["numero commande", "numero de commande", "n commande",
        "n de commande", "no commande", "num commande", "n cde", "bon de commande", "commande"] },
    Colonne { nom: "date_commande", libelle: "Date de commande", obligatoire: false, noms: &["date commande", "date de commande", "date cde",
        "commande le"] },
    Colonne { nom: "date_livraison", libelle: "Date de livraison", obligatoire: false, noms: &["date livraison", "date de livraison", "date bl",
        "livre le"] },
    Colonne { nom: "date_facture", libelle: "Date de facture", obligatoire: true, noms: &["date facture", "date de facture", "date facturation",
        "date de facturation", "facture le", "date vente", "date piece", "date"] },
    Colonne { nom: "client", libelle: "Client", obligatoire: true, noms: &["client", "nom client", "raison sociale", "nom du client", "compte",
        "enseigne"] },
    Colonne { nom: "ville", libelle: "Ville", obligatoire: false, noms: &["ville", "ville client", "commune", "secteur", "localite"] },
    Colonne { nom: "produit", libelle: "Produit", obligatoire: true, noms: &["produit", "article", "designation", "libelle", "libelle article",
        "nom produit"] },
    Colonne { nom: "famille", libelle: "Famille", obligatoire: false, noms: &["famille", "gamme", "categorie", "famille article",
        "famille produit"] },
    Colonne { nom: "quantite", libelle: "Quantité", obligatoire: false, noms: &["quantite commandee", "qte commandee", "quantite", "qte",
        "qte facturee", "quantite vendue", "volume"] },
    Colonne { nom: "tarif", libelle: "Prix unitaire avant remise", obligatoire: false, noms: &["prix tarif", "tarif", "prix brut", "pu brut",
        "prix unitaire brut", "prix catalogue", "prix unitaire", "prix unitaire ht", "pu", "pu ht"] },
    Colonne { nom: "remise", libelle: "Remise %", obligatoire: false, noms: &["remise", "taux remise", "taux de remise", "remise en"] },
    Colonne { nom: "cout", libelle: "Coût unitaire HT", obligatoire: false, noms: &["cout unitaire", "cout unitaire ht", "cout", "cout ht",
        "prix de revient", "prix revient", "pru", "cout de revient", "prix d achat", "prix achat", "pa ht"] },
    Colonne { nom: "montant", libelle: "Montant HT, remise déduite", obligatoire: true, noms: &["montant net ht", "montant net", "net ht",
        "montant ht", "montant", "ca", "ca ht", "total ht", "chiffre d affaires", "prix total"] },
];

/// Colonne attendue → en-tête du fichier choisi (ou aucun).
pub type Choix = Vec<(&'static str, Option<String>)>;

pub(crate) fn choisi<'a>(choix: &'a Choix, colonne: &str) -> Option<&'a str> {
    choix.iter().find(|(c, _)| *c == colonne).and_then(|(_, e)| e.as_deref())
}

/// Associe chaque colonne d'une ligne de commande à l'en-tête du fichier qui lui ressemble.
pub fn deviner_colonnes(entetes: &[String]) -> Choix {
    deviner(entetes, COLONNES)
}

/// Associe chaque colonne attendue à l'en-tête du fichier qui lui ressemble.
pub fn deviner(entetes: &[String], colonnes: &'static [Colonne]) -> Choix {
    let normes: Vec<String> = entetes.iter().map(|e| normaliser(e)).collect();
    let mut choix: Choix = Vec::new();
    for c in colonnes {
        let pris: BTreeSet<&str> = choix.iter().filter_map(|(_, e)| e.as_deref()).collect();
        let trouve = c.noms.iter().find_map(|nom| {
            entetes.iter().zip(&normes).find(|(e, n)| !pris.contains(e.as_str()) && n == nom).map(|(e, _)| e.clone())
        });
        choix.push((c.nom, trouve));
    }
    // Sans colonne de remise, un « prix unitaire » est peut-être déjà remisé : en déduire 0 % de remise serait faux.
    if let Some(tarif) = choisi(&choix, "tarif").map(String::from) {
        let norme = normaliser(&tarif);
        if choisi(&choix, "remise").is_none() && !["brut", "tarif", "catalogue"].iter().any(|m| norme.contains(m)) {
            choix.iter_mut().find(|(c, _)| *c == "tarif").unwrap().1 = None;
        }
    }
    choix
}

/// Une ligne prête à importer, comme la table `lignes`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ligne {
    pub numero: Option<String>,
    pub date_commande: Option<NaiveDate>,
    pub date_livraison: Option<NaiveDate>,
    pub date_facture: Option<NaiveDate>,
    pub client: String,
    pub ville: String,
    pub produit: String,
    pub famille: String,
    pub quantite: Option<f64>,
    pub tarif: Option<f64>,
    pub remise: Option<f64>,
    pub montant_brut: Option<f64>,
    pub montant: f64,
    pub cout: Option<f64>,
}

impl Ligne {
    /// Date de commande, ou de facture si le fichier ne donne pas la première.
    pub fn date_de_reference(&self) -> Option<NaiveDate> {
        self.date_commande.or(self.date_facture)
    }
}

/// Remises en %. Une cellule Excel au format pourcentage arrive en fraction : 0,1 pour 10 %. Au-delà de 100 % : illisible.
fn lire_remises(cellules: &[&Cellule]) -> Vec<Option<f64>> {
    let avec_signe = cellules.iter().any(|c| matches!(c, Cellule::Texte(t) if t.contains('%')));
    let taux: Vec<Option<f64>> = cellules
        .iter()
        .map(|c| match c {
            Cellule::Texte(t) => lire_nombre(&Cellule::Texte(t.replace('%', ""))),
            autre => lire_nombre(autre),
        })
        .collect();
    let max = taux.iter().flatten().map(|t| t.abs()).fold(None, |m: Option<f64>, t| Some(m.map_or(t, |m| m.max(t))));
    let fois = if !avec_signe && max.is_some_and(|m| 0.0 < m && m <= 1.0) { 100.0 } else { 1.0 };
    taux.into_iter().map(|t| t.map(|t| t * fois).filter(|t| *t <= 100.0)).collect()
}

/// Arrondi de pandas (`round(2)`) : au pair, sur la valeur multipliée.
fn deux_decimales(x: f64) -> f64 {
    (x * 100.0).round_ties_even() / 100.0
}

/// Lignes prêtes à importer, et rangs (dans le fichier lu) des lignes rejetées.
/// `aujourdhui` : une livraison à venir est une prévision, la ligne reste à livrer.
pub fn preparer(brut: &Brut, choix: &Choix, aujourdhui: NaiveDate) -> (Vec<Ligne>, Vec<usize>) {
    let rang = |colonne: &str| choisi(choix, colonne).and_then(|e| brut.entetes.iter().position(|x| x == e));
    let rangs: Vec<(&str, Option<usize>)> = COLONNES.iter().map(|c| (c.nom, rang(c.nom))).collect();
    let cellule = |l: &[Cellule], colonne: &str| -> Cellule {
        rangs.iter().find(|(c, _)| *c == colonne).and_then(|(_, i)| *i).and_then(|i| l.get(i)).cloned().unwrap_or(Cellule::Vide)
    };
    let texte = |l: &[Cellule], colonne: &str, defaut: &str| {
        let t = cellule(l, colonne).texte().split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() { defaut.to_string() } else { t }
    };
    let remises: Vec<Option<f64>> = if choisi(choix, "remise").is_some() {
        let cellules: Vec<Cellule> = brut.lignes.iter().map(|l| cellule(l, "remise")).collect();
        lire_remises(&cellules.iter().collect::<Vec<_>>())
    } else {
        vec![None; brut.lignes.len()]
    };
    let (mut pretes, mut rejetees) = (Vec::new(), Vec::new());
    for (i, l) in brut.lignes.iter().enumerate() {
        let mut lisible = true;
        let mut date = |colonne: &str| {
            let c = cellule(l, colonne);
            let d = if date_vide(&c) { None } else { lire_date(&c) };
            // Une date illisible ne doit pas faire passer une vente en portefeuille : la ligne est rejetée.
            lisible &= d.is_some() || date_vide(&c);
            d
        };
        let (date_commande, date_livraison, date_facture) = (date("date_commande"), date("date_livraison"), date("date_facture"));
        let date_livraison = date_livraison.filter(|d| *d <= aujourdhui);
        let nombre = |colonne: &str| lire_nombre(&cellule(l, colonne));
        let (quantite, tarif, montant, cout) = (nombre("quantite"), nombre("tarif"), nombre("montant"), nombre("cout"));
        let numero = texte(l, "numero", "");
        let numero = regex_numero(&numero);
        let (client, produit) = (texte(l, "client", ""), texte(l, "produit", ""));
        let valide = lisible && (date_commande.is_some() || date_facture.is_some()) && !client.is_empty() && !produit.is_empty();
        let Some(montant) = montant.filter(|_| valide) else {
            rejetees.push(brut.rangs[i]);
            continue;
        };
        // Montant avant remise : quantité × tarif, sinon retrouvé à partir du montant et de la remise.
        // Il prend le signe du montant, car certains logiciels notent les avoirs avec une quantité positive.
        let signe = if montant < 0.0 { -1.0 } else { 1.0 };
        let au_tarif = quantite.zip(tarif).map(|(q, t)| (q * t).abs() * signe).filter(|x| *x != 0.0);
        let remise = remises[i];
        let montant_brut = au_tarif.or_else(|| remise.filter(|r| *r < 100.0).map(|r| montant / (1.0 - r / 100.0)));
        let remise = remise.or_else(|| au_tarif.map(|a| (1.0 - montant / a) * 100.0)).map(deux_decimales);
        pretes.push(Ligne {
            numero, date_commande, date_livraison, date_facture, client, ville: texte(l, "ville", "Non renseigné"), produit,
            famille: texte(l, "famille", "Non renseigné"), quantite, tarif, remise, montant_brut, montant, cout,
        });
    }
    (pretes, rejetees)
}

/// « 12345.0 » → « 12345 » ; vide → aucun.
fn regex_numero(t: &str) -> Option<String> {
    let t = t.strip_suffix(".0").filter(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit())).unwrap_or(t);
    (!t.is_empty()).then(|| t.to_string())
}

/// Lignes où quantité × prix − remise ne redonne pas le montant, à 1 % près : souvent une colonne mal choisie.
pub fn remises_incoherentes(lignes: &[Ligne]) -> usize {
    lignes
        .iter()
        .filter(|l| match (l.montant_brut, l.remise) {
            (Some(b), Some(r)) => {
                let ecart = (b * (1.0 - r / 100.0) - l.montant).abs();
                ecart > 0.05 && ecart > b.abs() * 0.01
            }
            _ => false,
        })
        .count()
}

/// Façons d'importer sans compter deux fois une ligne, la plus sûre d'abord : « commandes », « periode », « tout ».
pub fn modes_possibles(base: &Base, lignes: &[Ligne]) -> R<Vec<&'static str>> {
    let t = base.requete("SELECT count(*) FILTER (numero IS NULL), count(*) FILTER (date_commande IS NULL) FROM lignes", &[])?;
    let (sans_numero, sans_commande) = (t.lignes[0][0].as_i64().unwrap_or(0), t.lignes[0][1].as_i64().unwrap_or(0));
    if (sans_commande > 0) != lignes.iter().any(|l| l.date_commande.is_none()) {
        return Ok(vec!["tout", "periode"]); // dates de commande d'un seul côté : les périodes ne se correspondent pas
    }
    if sans_numero == 0 && lignes.iter().all(|l| l.numero.is_some()) {
        return Ok(vec!["commandes", "periode", "tout"]);
    }
    Ok(vec!["periode", "tout"])
}

fn a_remplacer(lignes: &[Ligne], mode: &str) -> (String, Vec<Box<dyn ToSql>>) {
    match mode {
        "commandes" => {
            let numeros: BTreeSet<String> = lignes.iter().filter_map(|l| l.numero.clone()).collect();
            let marques = vec!["?"; numeros.len().max(1)].join(", ");
            let mut valeurs: Vec<Box<dyn ToSql>> = numeros.into_iter().map(|n| Box::new(n) as Box<dyn ToSql>).collect();
            if valeurs.is_empty() {
                valeurs.push(Box::new(None::<String>));
            }
            (format!("numero IN ({marques})"), valeurs)
        }
        "periode" => {
            let dates: Vec<NaiveDate> = lignes.iter().filter_map(Ligne::date_de_reference).collect();
            let (debut, fin) = (dates.iter().min().copied(), dates.iter().max().copied());
            ("coalesce(date_commande, date_facture) BETWEEN ? AND ?".into(), vec![Box::new(debut), Box::new(fin)])
        }
        _ => ("true".into(), vec![]),
    }
}

/// Lignes de la base que l'import remplacera.
pub fn lignes_remplacees(base: &Base, lignes: &[Ligne], mode: &str) -> R<i64> {
    let (ou, valeurs) = a_remplacer(lignes, mode);
    Ok(base.requete(&format!("SELECT count(*) FROM lignes WHERE {ou}"), &valeurs)?.lignes[0][0].as_i64().unwrap_or(0))
}

/// Tables effacées au premier vrai import : leurs données étaient fictives.
const FICTIVES: &[&str] = &["clients", "visites", "objectifs", "catalogue", "arguments", "contacts", "etapes", "operations", "factures",
                            "incidents", "concurrence", "conditions"];

pub fn est_demo(base: &Base) -> R<bool> {
    Ok(base.parametre("demo")?.is_some())
}

/// Importe les lignes. `mode` : remplace la « periode » du fichier, ses « commandes » (par numéro) ou « tout ».
/// Dans une base de démonstration, tout est remplacé et les données fictives sont effacées (la date figée aussi).
pub fn importer(base: &Base, lignes: &[Ligne], mode: &str) -> R<usize> {
    if lignes.is_empty() {
        return Err(Erreur::Vide);
    }
    base.executer("BEGIN TRANSACTION", &[])?;
    let resultat = (|| -> R<()> {
        let demo = est_demo(base)?;
        let (ou, valeurs) = a_remplacer(lignes, if demo { "tout" } else { mode });
        base.executer(&format!("DELETE FROM lignes WHERE {ou}"), &valeurs)?;
        if demo {
            for table in FICTIVES {
                base.executer(&format!("DELETE FROM {table}"), &[])?;
            }
            base.executer("DELETE FROM parametres WHERE cle IN ('encours_au', 'jour_demo')", &[])?;
        }
        for l in lignes {
            let v: Vec<Box<dyn ToSql>> = vec![
                Box::new(l.numero.clone()), Box::new(l.date_commande), Box::new(l.date_livraison), Box::new(l.date_facture),
                Box::new(l.client.clone()), Box::new(l.ville.clone()), Box::new(l.produit.clone()), Box::new(l.famille.clone()),
                Box::new(l.quantite), Box::new(l.tarif), Box::new(l.remise), Box::new(l.montant_brut), Box::new(l.montant),
                Box::new(l.cout),
            ];
            base.executer("INSERT INTO lignes (numero, date_commande, date_livraison, date_facture, client, ville, produit, famille,
                           quantite, tarif, remise, montant_brut, montant, cout) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)", &v)?;
        }
        base.executer("DELETE FROM parametres WHERE cle = 'demo'", &[])?;
        Ok(())
    })();
    match resultat {
        Ok(()) => {
            base.executer("COMMIT", &[])?;
            Ok(lignes.len())
        }
        Err(e) => {
            let _ = base.executer("ROLLBACK", &[]);
            Err(e)
        }
    }
}
