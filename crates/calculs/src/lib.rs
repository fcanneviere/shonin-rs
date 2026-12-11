//! Calculs : les analyses que l'écran et l'assistant lancent. Mêmes définitions que la maquette.
//!
//! Chaque outil reçoit la base, un filtre (période et noms cités) et ses options, et rend un `Resultat` :
//! un titre, un texte, un tableau et le graphique à tracer. `lancer` ajoute la ligne « Calcul ».

pub mod analyses;
pub mod catalogue;
pub mod competences;
pub mod conditions;
pub mod ecrans;
pub mod outils;
pub mod pages;
pub mod saisies;
pub mod suivi;
pub mod support;
pub mod tournee;

use base::{Base, Filtre, Tableau, du_au, pluriel};
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::Value;

pub use outils::{OUTILS, Outil, outil};

#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    #[error(transparent)]
    Base(#[from] base::Erreur),
    #[error("outil inconnu : {0}")]
    Inconnu(String),
    #[error("pas encore porté de la maquette : {0}")]
    NonPorte(String),
    #[error("{0}")]
    Option(String),
}

pub type R<T> = Result<T, Erreur>;

/// Ce que l'écran et l'assistant affichent.
#[derive(Debug, Clone, PartialEq)]
pub struct Resultat {
    pub titre: String,
    pub texte: String,
    pub tableau: Option<Tableau>,
    /// `["barres", colonne libellé, colonne valeur]` ou `["mois"]`.
    pub graphique: Option<Vec<String>>,
}

impl Resultat {
    pub fn texte(titre: impl Into<String>, texte: impl Into<String>) -> Self {
        Resultat { titre: titre.into(), texte: texte.into(), tableau: None, graphique: None }
    }

    pub fn avec(titre: impl Into<String>, texte: impl Into<String>, tableau: Tableau, graphique: &[&str]) -> Self {
        let graphique = (!graphique.is_empty()).then(|| graphique.iter().map(|g| g.to_string()).collect());
        Resultat { titre: titre.into(), texte: texte.into(), tableau: Some(tableau), graphique }
    }
}

/// Options d'un outil. Une option absente prend la valeur par défaut propre à chaque outil.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// client, ville, famille, produit, groupement ou commercial.
    pub dimension: Option<String>,
    /// « moins » : les plus faibles d'abord.
    pub ordre: Option<String>,
    pub limite: Option<usize>,
    pub jours: Option<i64>,
    /// La période a été citée : elle s'applique même aux outils qui ont leurs propres dates.
    pub explicite: bool,
    /// État des commandes : « À livrer », « Livrée, à facturer » ou « Facturée ».
    pub etat: Option<String>,
    /// Deux périodes à comparer.
    pub periodes: Vec<(NaiveDate, NaiveDate)>,
    /// Période entière, quand la comparaison est faite à période égale.
    pub entiere: Option<(NaiveDate, NaiveDate)>,
    /// CA, Quantité ou Commandes.
    pub mesure: Option<String>,
    /// Éléments cités, pour les objectifs : axe au pluriel → noms.
    pub sur: Vec<(String, Vec<String>)>,
    /// Portées demandées pour les objectifs (« types », « familles »…) ; vide : les objectifs globaux ; `None` : tous.
    pub portee: Option<Vec<String>>,
    pub nom_operation: Option<String>,
    /// Numéro de l'opération choisie.
    pub operation: Option<i64>,
    /// « baisse » ou « hausse » : le sens que la question suppose.
    pub sens: Option<String>,
    /// Date du jour, pour les visites, les actions et les objectifs. Les ventes, elles, s'arrêtent à la dernière date de la base.
    pub aujourdhui: Option<NaiveDate>,
}

fn date_json(v: &Value) -> R<NaiveDate> {
    v.as_str()
        .and_then(|t| NaiveDate::parse_from_str(t, "%Y-%m-%d").ok())
        .ok_or_else(|| Erreur::Option(format!("date attendue : {v}")))
}

impl Options {
    /// Options écrites en JSON, comme la maquette les enregistre.
    pub fn depuis_json(v: &Value) -> R<Options> {
        let texte = |k: &str| v.get(k).and_then(Value::as_str).map(String::from);
        let paire = |p: &Value| -> R<(NaiveDate, NaiveDate)> { Ok((date_json(&p[0])?, date_json(&p[1])?)) };
        Ok(Options {
            dimension: texte("dimension"),
            ordre: texte("ordre"),
            limite: v.get("limite").and_then(Value::as_u64).map(|n| n as usize),
            jours: v.get("jours").and_then(Value::as_i64),
            explicite: v.get("explicite").and_then(Value::as_bool).unwrap_or(false),
            etat: texte("etat"),
            periodes: v.get("periodes").and_then(Value::as_array).map_or(Ok(vec![]), |l| l.iter().map(paire).collect())?,
            entiere: v.get("entiere").filter(|e| !e.is_null()).map(paire).transpose()?,
            mesure: texte("mesure"),
            sur: v.get("sur").and_then(Value::as_object).map_or(vec![], |o| {
                o.iter()
                    .map(|(k, l)| (k.clone(), l.as_array().map_or(vec![], |l| l.iter().filter_map(|n| n.as_str().map(String::from)).collect())))
                    .collect()
            }),
            portee: v.get("portee").and_then(Value::as_array)
                .map(|l| l.iter().filter_map(|n| n.as_str().map(String::from)).collect()),
            nom_operation: texte("nom_operation"),
            operation: v.get("operation").and_then(Value::as_i64),
            sens: texte("sens"),
            aujourdhui: v.get("aujourdhui").filter(|d| !d.is_null()).map(date_json).transpose()?,
        })
    }

    /// La date du jour donnée, sinon celle de l'horloge : lue ici, une seule fois, jamais au milieu d'un calcul.
    pub fn aujourdhui(&self) -> NaiveDate {
        self.aujourdhui.unwrap_or_else(|| chrono::Local::now().date_naive())
    }

    pub fn moins(&self) -> bool {
        self.ordre.as_deref() == Some("moins")
    }
}

/// Réponse d'un outil lancé : son résultat et la ligne « Calcul ».
#[derive(Debug, Clone, PartialEq)]
pub struct Reponse {
    pub resultat: Resultat,
    pub calcul: String,
    pub filtre: Filtre,
    pub options: Options,
}

/// Seuls les axes du filtre dont l'outil tient compte : une fiche vaut pour tout le client.
pub fn filtre_utile(o: &Outil, f: &Filtre) -> Filtre {
    let Some(garde) = o.garde else { return f.clone() };
    let mut g = Filtre::periode(f.debut, f.fin);
    for &axe in garde {
        let noms = f.axes().iter().find(|(a, _)| *a == axe).map(|(_, n)| (*n).clone()).unwrap_or_default();
        match axe {
            "client" => g.client = noms,
            "ville" => g.ville = noms,
            "famille" => g.famille = noms,
            "produit" => g.produit = noms,
            "groupement" => g.groupement = noms,
            "commercial" => g.commercial = noms,
            _ => {}
        }
    }
    g
}

/// Lance un outil, comme `assistant.lancer` de la maquette.
pub fn lancer(base: &Base, nom: &str, filtre: &Filtre, options: &Options) -> R<Reponse> {
    let o = outil(nom).ok_or_else(|| Erreur::Inconnu(nom.into()))?;
    let mut options = options.clone();
    if !options.periodes.is_empty() {
        let (periodes, entiere) = analyses::a_periode_egale(base, &options.periodes)?;
        options.periodes = periodes;
        options.entiere = entiere;
    }
    let f = filtre_utile(o, filtre);
    let resultat = analyses::calculer(base, nom, &f, &options)?;
    let calcul = decrire(o, &f, &options);
    Ok(Reponse { resultat, calcul, filtre: f, options })
}

const SANS_VISITE: i64 = 90;
const RELANCE_PROSPECT: i64 = 30;
const COUVERTURE: i64 = 60;

/// Ce qui est vraiment calculé : outil, période et filtres. Affiché sous chaque réponse.
pub fn decrire(o: &Outil, filtre: &Filtre, options: &Options) -> String {
    let f = filtre_utile(o, filtre);
    let nom = o.nom;
    let suivi_sans_periode = analyses::suivi_sans_periode(options);
    let mut periode = match nom {
        "fiche_client" => "informations de la fiche".to_string(),
        "fiche_produit" => "fiche du catalogue et ventes des 12 derniers mois de la base".into(),
        "prospects" => format!("à relancer sans contact depuis {} jours", options.jours.unwrap_or(RELANCE_PROSPECT)),
        "impayes" => "factures non réglées de l'échéancier importé".into(),
        "bilan_operations" => "dates de l'opération, comparées à la même période un an plus tôt".into(),
        "preparer_visite" | "clients_a_risque" => "situation à la dernière date de la base".into(),
        "suivi_objectifs" => {
            let periode = if options.explicite { format!("qui commencent {}", du_au(f.debut, f.fin)) } else { "en cours".into() };
            let noms: Vec<&str> = options.sur.iter().flat_map(|(_, l)| l.iter().map(String::as_str)).collect();
            let cites = if noms.is_empty() {
                "tous".to_string()
            } else {
                noms[..noms.len().min(3)].join(", ") + &if noms.len() > 3 { format!(" et {} autres", noms.len() - 3) } else { String::new() }
            };
            return format!("{} · {periode} · {cites}", o.libelle);
        }
        "historique_visites" if !options.explicite => "toutes dates".into(),
        "clients_a_visiter" => format!("sans visite depuis {} jours", options.jours.unwrap_or(SANS_VISITE)),
        "couverture_visites" => {
            format!("gros clients vus depuis {} jours, ventes des 12 derniers mois", options.jours.unwrap_or(COUVERTURE))
        }
        "segments_clients" => "dernière commande, et commandes et CA des 12 derniers mois".into(),
        "cohortes" => "tout l'historique, CA conservé sur les 12 derniers mois".into(),
        "clients_inactifs" if !options.explicite => "tout l'historique".into(),
        "produits_a_proposer" | "potentiel_clients" | "cibler_clients" => "12 derniers mois de la base".into(),
        "portefeuille" if !options.explicite => "toutes dates de commande".into(),
        "suivi_commandes" if suivi_sans_periode => "toutes dates de commande".into(),
        "portefeuille" | "suivi_commandes" | "commandes" => format!("commandes passées {}", du_au(f.debut, f.fin)),
        _ if !options.periodes.is_empty() => {
            options.periodes.iter().map(|(a, b)| du_au(*a, *b)).collect::<Vec<_>>().join(" et ")
        }
        _ => du_au(f.debut, f.fin),
    };
    if matches!(nom, "portefeuille" | "suivi_commandes") {
        if let Some(j) = options.jours.filter(|j| *j != 0) {
            periode += &format!(", plus de {j} jours");
        }
    }
    let mut libelle = o.libelle.to_string();
    if nom == "suivi_commandes" {
        if let Some(etat) = options.etat.as_deref().filter(|e| !e.is_empty()) {
            libelle += &format!(" ({})", etat.to_lowercase());
        }
    }
    if let Some(op) = options.nom_operation.as_deref().filter(|n| !n.is_empty()) {
        libelle += &format!(" : {op}");
    }
    if let Some(d) = options.dimension.as_deref().filter(|d| !d.is_empty()) {
        let mut l = libelle.chars();
        let premiere = l.next().map(|c| c.to_lowercase().to_string()).unwrap_or_default();
        libelle = format!("{}, {premiere}{}", pluriel(analyses::nom_axe(d)), l.as_str());
    }
    if options.moins() {
        libelle += ", les plus faibles d'abord";
    }
    if let Some(n) = options.limite.filter(|n| *n > 0) {
        libelle += &format!(" ({n} au plus)");
    }
    let tout = match nom {
        "historique_visites" | "clients_a_visiter" | "clients_a_risque" | "potentiel_clients" | "segments_clients" | "cohortes"
        | "couverture_visites" | "impayes" => "tous les clients",
        "bilan_operations" if options.nom_operation.as_deref().is_none_or(str::is_empty) => "toutes les opérations",
        "bilan_operations" => "produits de l'opération",
        "prospects" => "tous les prospects",
        "fiche_produit" => "aucun produit cité",
        _ => "toutes les ventes",
    };
    let cites = f.perimetre();
    format!("{libelle} · {periode} · {}", cites.strip_prefix(" — ").unwrap_or(tout))
}

/// Même jour un an plus tôt ; le 29 février devient le 28.
pub fn il_y_a_un_an(jour: NaiveDate) -> NaiveDate {
    base::il_y_a_un_an(jour)
}

/// Premier jour du mois suivant.
pub fn mois_suivant(d: NaiveDate) -> NaiveDate {
    let d = d.with_day(1).unwrap() + Duration::days(32);
    d.with_day(1).unwrap()
}
