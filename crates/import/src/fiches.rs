//! Imports autres que les commandes (`base.py` de la maquette) : fiches clients, interlocuteurs, catalogue, arguments de vente,
//! encours, incidents, concurrence, visites, objectifs et conditions commerciales.
//! Chaque sorte a ses colonnes, sa façon de lire les cellules et sa façon d'écrire en base.
//! Un nom de client (ou de produit) écrit autrement que dans la base, « BOULANGERIE MARTIN », rejoint celui qui est connu.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use base::{Base, ToSql};
use chrono::NaiveDate;
use regex::Regex;

use crate::{Brut, Cellule, Choix, Colonne, Erreur, R, choisi, date_vide, lire_date, lire_nombre, normaliser};

macro_rules! colonne {
    ($nom:literal, $libelle:literal, $obligatoire:literal, [$($n:literal),* $(,)?]) => {
        Colonne { nom: $nom, libelle: $libelle, obligatoire: $obligatoire, noms: &[$($n),*] }
    };
}

/// Le client d'une ligne : interlocuteurs, encours, incidents, concurrence, visites.
const CLIENT: Colonne = colonne!("client", "Client", true, ["client", "nom client", "raison sociale", "nom du client", "compte", "enseigne"]);

pub const FICHE: &[Colonne] = &[
    colonne!("nom", "Client", true, ["client", "nom client", "raison sociale", "nom du client", "compte", "enseigne", "nom"]),
    colonne!("code", "Code client", false, ["code client", "code", "n client", "numero client", "code tiers"]),
    colonne!("type", "Type de client", false, ["type client", "type de client", "type", "activite", "segment", "categorie", "categorie client"]),
    colonne!("groupement", "Groupement", false, ["groupement", "nom groupement", "groupement d achat", "groupement d achats", "centrale",
        "centrale d achat", "centrale d achats", "reseau", "cooperative", "groupe"]),
    colonne!("adresse", "Adresse", false, ["adresse", "adresse 1", "rue"]),
    colonne!("code_postal", "Code postal", false, ["code postal", "cp"]),
    colonne!("ville", "Ville", false, ["ville", "commune", "localite"]),
    colonne!("latitude", "Latitude", false, ["latitude", "lat", "gps latitude", "latitude gps"]),
    colonne!("longitude", "Longitude", false, ["longitude", "lon", "lng", "long", "gps longitude", "longitude gps"]),
    colonne!("contact", "Contact", false, ["contact", "nom contact", "nom du contact", "interlocuteur"]),
    colonne!("fonction", "Fonction du contact", false, ["fonction", "fonction contact", "fonction du contact", "poste"]),
    colonne!("telephone", "Téléphone", false, ["telephone", "tel", "mobile", "portable", "n telephone", "numero de telephone"]),
    colonne!("email", "E-mail", false, ["email", "e mail", "mail", "courriel", "adresse mail", "adresse email"]),
    colonne!("potentiel", "Potentiel annuel HT", false, ["potentiel", "potentiel annuel", "potentiel ht", "potentiel annuel ht", "ca potentiel"]),
    colonne!("paiement", "Conditions de paiement", false, ["conditions de paiement", "condition de paiement", "paiement", "reglement",
        "mode de reglement", "conditions de reglement"]),
    colonne!("siret", "SIRET", false, ["siret", "n siret", "numero siret"]),
    colonne!("plafond", "Encours autorisé HT", false, ["encours autorise", "encours maximum", "encours max", "plafond", "plafond d encours",
        "limite de credit", "plafond de credit", "credit autorise"]),
    colonne!("commercial", "Commercial", false, ["commercial", "commerciale", "nom commercial", "nom du commercial", "vendeur", "representant",
        "attache commercial", "code commercial", "charge d affaires"]),
    colonne!("etape", "Étape du prospect", false, ["etape", "etape prospect", "etape du prospect", "etape de vente", "avancement",
        "statut prospect"]),
    colonne!("montant_offre", "Montant de l'offre HT", false, ["montant offre", "montant de l offre", "montant de l offre ht",
        "montant offre ht", "montant devis", "montant du devis", "devis ht", "offre ht"]),
    colonne!("notes", "Notes", false, ["notes", "note", "commentaire", "commentaires", "remarques", "observations"]),
];

pub const CONTACT: &[Colonne] = &[
    CLIENT,
    colonne!("nom", "Nom du contact", true, ["nom", "contact", "nom contact", "nom du contact", "interlocuteur", "prenom nom", "nom prenom"]),
    colonne!("fonction", "Fonction", false, ["fonction", "poste", "titre"]),
    colonne!("role", "Rôle dans l'achat", false, ["role", "role dans l achat", "role achat", "pouvoir de decision", "decision"]),
    colonne!("telephone", "Téléphone", false, ["telephone", "tel", "mobile", "portable", "n telephone", "numero de telephone"]),
    colonne!("email", "E-mail", false, ["email", "e mail", "mail", "courriel", "adresse mail", "adresse email"]),
];

pub const FACTURE: &[Colonne] = &[
    CLIENT,
    colonne!("numero", "N° de facture", false, ["numero facture", "numero de facture", "n facture", "n de facture", "facture", "piece",
        "n piece"]),
    colonne!("date_facture", "Date de facture", false, ["date facture", "date de facture", "date piece", "date"]),
    colonne!("echeance", "Échéance", true, ["echeance", "date echeance", "date d echeance", "echeance le", "date limite de paiement",
        "a payer le"]),
    colonne!("montant", "Reste dû", true, ["reste du", "reste a payer", "restant du", "solde", "solde du", "montant du", "montant restant",
        "montant ttc", "montant", "reste du ttc"]),
];

pub const INCIDENT: &[Colonne] = &[
    CLIENT,
    colonne!("date_incident", "Date", true, ["date", "date incident", "date de l incident", "date reclamation", "le"]),
    colonne!("type", "Type", false, ["type", "type incident", "nature", "motif", "categorie"]),
    colonne!("produit", "Produit", false, ["produit", "article", "designation"]),
    colonne!("description", "Description", false, ["description", "detail", "commentaire", "objet", "texte"]),
    colonne!("regle", "Réglé", false, ["regle", "reglee", "statut", "etat", "clos", "traite", "solde"]),
];

pub const CONCURRENT: &[Colonne] = &[
    CLIENT,
    colonne!("concurrent", "Concurrent", true, ["concurrent", "fournisseur", "nom concurrent", "fournisseur concurrent", "autre fournisseur"]),
    colonne!("gammes", "Produits achetés chez lui", false, ["gammes", "gamme", "familles", "famille", "produits", "ce qu il achete"]),
    colonne!("atout", "Son atout", false, ["atout", "atouts", "point fort", "points forts", "pourquoi", "avantage"]),
    colonne!("remarque", "Remarque", false, ["remarque", "remarques", "notes", "note", "commentaire"]),
];

pub const VISITE: &[Colonne] = &[
    CLIENT,
    colonne!("date_visite", "Date de la visite", true, ["visite du", "date visite", "date de visite", "date de la visite", "date", "le"]),
    colonne!("type", "Type", false, ["type", "type de visite", "nature"]),
    colonne!("contact", "Contact", false, ["contact", "contact rencontre", "interlocuteur"]),
    colonne!("compte_rendu", "Compte rendu", false, ["compte rendu", "cr", "commentaire", "commentaires", "notes"]),
    colonne!("action", "Action à suivre", false, ["action a suivre", "action", "prochaine etape", "suite a donner"]),
    colonne!("echeance", "Échéance", false, ["echeance", "date action", "pour le"]),
    colonne!("action_faite", "Action faite", false, ["action faite", "faite", "fait"]),
    colonne!("commercial", "Commercial", false, ["commercial", "commerciale", "vendeur", "auteur", "fait par"]),
];

pub const CONDITION: &[Colonne] = &[
    colonne!("libelle", "Condition", true, ["condition", "libelle", "nom", "intitule", "nom de la condition", "condition commerciale"]),
    colonne!("client", "Client", false, ["client", "nom client", "nom du client", "compte", "raison sociale"]),
    colonne!("groupement", "Groupement", false, ["groupement", "centrale", "centrale d achat", "centrale d achats", "reseau", "cooperative"]),
    colonne!("familles", "Familles", false, ["famille", "familles", "gamme", "gammes"]),
    colonne!("produits", "Produits", false, ["produit", "produits", "article", "articles"]),
    colonne!("genre", "Type", true, ["type", "type de condition", "nature", "mecanisme"]),
    // Obligatoire, mais vérifié après la lecture du « 12+1 », qui peut le donner.
    colonne!("seuil", "Seuil", true, ["seuil", "a partir de", "des", "minimum", "palier", "quantite minimum", "montant minimum", "achetes"]),
    colonne!("remise", "Remise %", false, ["remise", "remise %", "remise en", "taux", "taux de remise"]),
    colonne!("offerts", "Unités offertes", false, ["offerts", "offert", "gratuit", "gratuits", "gratuites", "unites offertes",
        "unites gratuites"]),
    colonne!("debut", "Début", false, ["debut", "date debut", "date de debut", "du", "valable du"]),
    colonne!("fin", "Fin", false, ["fin", "date fin", "date de fin", "au", "valable jusqu au", "jusqu au"]),
    colonne!("remarque", "Remarque", false, ["remarque", "remarques", "commentaire", "notes", "note"]),
];

pub const OBJECTIF: &[Colonne] = &[
    colonne!("libelle", "Objectif", true, ["objectif", "libelle", "nom", "intitule", "nom de l objectif"]),
    colonne!("debut", "Début", true, ["debut", "date debut", "date de debut", "du"]),
    colonne!("fin", "Fin", true, ["fin", "date fin", "date de fin", "au"]),
    colonne!("mesure", "Mesure", true, ["mesure", "indicateur", "type", "unite"]),
    colonne!("cible", "Cible", true, ["cible", "objectif chiffre", "valeur", "montant", "quantite", "target"]),
    colonne!("commerciaux", "Commercial", false, ["commercial", "commerciaux", "vendeur", "representant"]),
    colonne!("types", "Types de client", false, ["type de client", "types de client", "type client", "types"]),
    colonne!("groupements", "Groupements", false, ["groupement", "groupements", "centrale"]),
    colonne!("familles", "Familles", false, ["famille", "familles", "gamme", "gammes"]),
    colonne!("produits", "Produits", false, ["produit", "produits", "article", "articles"]),
    colonne!("villes", "Villes", false, ["ville", "villes", "secteur"]),
    colonne!("clients", "Clients", false, ["client", "clients"]),
];

const PRODUIT_NOM: Colonne = colonne!("produit", "Produit", true, ["produit", "article", "designation", "libelle", "libelle article",
    "nom produit", "nom du produit", "nom"]);

pub const PRODUIT: &[Colonne] = &[
    PRODUIT_NOM,
    colonne!("reference", "Référence", false, ["reference", "ref", "code article", "code produit", "code", "sku", "ean", "gencod"]),
    colonne!("famille", "Famille", false, ["famille", "gamme", "categorie", "rayon"]),
    colonne!("conditionnement", "Conditionnement", false, ["conditionnement", "colisage", "format", "unite de vente", "contenance", "poids"]),
    colonne!("prix", "Prix tarif HT", false, ["prix", "tarif", "prix tarif", "prix ht", "prix tarif ht", "prix unitaire", "pu ht",
        "prix de vente"]),
    colonne!("plancher", "Prix plancher HT", false, ["prix plancher", "plancher", "prix minimum", "prix mini", "prix minimal",
        "prix net minimum", "prix limite"]),
    colonne!("cout", "Coût unitaire HT", false, ["cout", "cout unitaire", "cout unitaire ht", "cout ht", "prix de revient", "prix revient",
        "pru", "cout de revient", "prix d achat", "prix achat", "pa ht"]),
    colonne!("rupture", "En rupture jusqu'au", false, ["en rupture jusqu au", "rupture jusqu au", "rupture", "indisponible jusqu au",
        "disponible le", "retour en stock", "date de retour", "date de disponibilite"]),
    colonne!("origine", "Origine", false, ["origine", "provenance", "pays d origine", "fabrication"]),
    colonne!("conservation", "Conservation", false, ["conservation", "stockage", "dlc", "dluo", "temperature"]),
    colonne!("allergenes", "Allergènes", false, ["allergenes", "allergene", "allergies"]),
    colonne!("labels", "Labels", false, ["labels", "label", "certification", "certifications", "signes de qualite"]),
    colonne!("presentation", "Présentation", false, ["presentation", "description", "descriptif", "accroche", "resume"]),
    colonne!("caracteristiques", "Caractéristiques", false, ["caracteristiques", "caracteristique", "fiche technique", "specifications",
        "details techniques"]),
];

pub const ARGUMENT: &[Colonne] = &[
    PRODUIT_NOM,
    colonne!("levier", "Levier", false, ["levier", "motivation", "soncase", "soncas", "mobile", "ressort"]),
    colonne!("caracteristique", "Caractéristique", false, ["caracteristique", "caracteristiques", "fait", "atout"]),
    colonne!("avantage", "Avantage pour le client", true, ["avantage", "avantages", "avantage client", "argument", "benefice", "interet"]),
    colonne!("preuve", "Preuve", false, ["preuve", "preuves", "exemple", "justification", "reference client"]),
];

pub const ETAPES: &[&str] = &["À contacter", "Contacté", "Rendez-vous", "Offre faite", "Perdu"];
pub const ROLES: &[&str] = &["Décideur", "Acheteur", "Utilisateur", "Autre"];
pub const LEVIERS: &[&str] = &["Sécurité", "Orgueil", "Nouveauté", "Confort", "Argent", "Sympathie", "Écologie"];
pub const TYPES_INCIDENT: &[&str] = &["Réclamation", "Litige", "Retard de livraison", "Erreur de livraison", "Qualité", "Rupture", "Autre"];
pub const TYPES_VISITE: &[&str] = &["Visite", "Appel", "Visioconférence", "Salon"];

/// Ce que contient le fichier importé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sorte {
    Clients,
    Contacts,
    Produits,
    Arguments,
    Factures,
    Incidents,
    Concurrence,
    Visites,
    Objectifs,
    Conditions,
}

impl Sorte {
    pub const TOUTES: [Sorte; 10] = [Sorte::Clients, Sorte::Contacts, Sorte::Produits, Sorte::Arguments, Sorte::Factures, Sorte::Incidents,
                                     Sorte::Concurrence, Sorte::Visites, Sorte::Objectifs, Sorte::Conditions];

    pub fn nom(self) -> &'static str {
        match self {
            Sorte::Clients => "clients",
            Sorte::Contacts => "contacts",
            Sorte::Produits => "produits",
            Sorte::Arguments => "arguments",
            Sorte::Factures => "factures",
            Sorte::Incidents => "incidents",
            Sorte::Concurrence => "concurrence",
            Sorte::Visites => "visites",
            Sorte::Objectifs => "objectifs",
            Sorte::Conditions => "conditions",
        }
    }

    pub fn depuis(nom: &str) -> Option<Sorte> {
        Sorte::TOUTES.into_iter().find(|s| s.nom() == nom)
    }

    pub fn colonnes(self) -> &'static [Colonne] {
        match self {
            Sorte::Clients => FICHE,
            Sorte::Contacts => CONTACT,
            Sorte::Produits => PRODUIT,
            Sorte::Arguments => ARGUMENT,
            Sorte::Factures => FACTURE,
            Sorte::Incidents => INCIDENT,
            Sorte::Concurrence => CONCURRENT,
            Sorte::Visites => VISITE,
            Sorte::Objectifs => OBJECTIF,
            Sorte::Conditions => CONDITION,
        }
    }
}

/// Une cellule lue et convertie.
#[derive(Debug, Clone, PartialEq)]
pub enum Valeur {
    Texte(String),
    Nombre(f64),
    Date(NaiveDate),
    Oui(bool),
    Liste(Vec<String>),
}

/// Lignes prêtes à importer, une valeur par colonne de la sorte (dans l'ordre de `sorte.colonnes()`),
/// et rangs dans le fichier des lignes ignorées (colonne obligatoire vide ou illisible) et écartées (valeurs incohérentes).
#[derive(Debug, Clone)]
pub struct Pretes {
    pub sorte: Sorte,
    pub lignes: Vec<Vec<Option<Valeur>>>,
    pub ignorees: Vec<usize>,
    pub ecartees: Vec<usize>,
}

fn rang(colonnes: &[Colonne], nom: &str) -> usize {
    colonnes.iter().position(|c| c.nom == nom).unwrap_or_else(|| panic!("colonne inconnue : {nom}"))
}

/// Lecture d'une ligne par nom de colonne.
pub struct Vue<'a> {
    colonnes: &'static [Colonne],
    ligne: &'a [Option<Valeur>],
}

impl<'a> Vue<'a> {
    pub fn de(sorte: Sorte, ligne: &'a [Option<Valeur>]) -> Self {
        Vue { colonnes: sorte.colonnes(), ligne }
    }
    pub fn valeur(&self, nom: &str) -> Option<&'a Valeur> {
        self.ligne[rang(self.colonnes, nom)].as_ref()
    }
    pub fn texte(&self, nom: &str) -> Option<&'a str> {
        match self.valeur(nom) {
            Some(Valeur::Texte(t)) => Some(t),
            _ => None,
        }
    }
    pub fn nombre(&self, nom: &str) -> Option<f64> {
        match self.valeur(nom) {
            Some(Valeur::Nombre(x)) => Some(*x),
            _ => None,
        }
    }
    pub fn date(&self, nom: &str) -> Option<NaiveDate> {
        match self.valeur(nom) {
            Some(Valeur::Date(d)) => Some(*d),
            _ => None,
        }
    }
    pub fn oui(&self, nom: &str) -> bool {
        matches!(self.valeur(nom), Some(Valeur::Oui(true)))
    }
    pub fn liste(&self, nom: &str) -> Vec<String> {
        match self.valeur(nom) {
            Some(Valeur::Liste(l)) => l.clone(),
            _ => vec![],
        }
    }
}

// --- Lecture des cellules ---------------------------------------------------------------------------

static ENTIER_POINT_ZERO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)\.0$").unwrap());
static TELEPHONE_SANS_ZERO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[1-9]\d{8}$").unwrap());
static DOUZE_PLUS_UN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(\d+)\s*\+\s*(\d+)\s*$").unwrap());
static SEPARATEURS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[;|\n]").unwrap());

fn espaces(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn sans_point_zero(t: &str) -> String {
    ENTIER_POINT_ZERO.replace(t, "$1").into_owned()
}

/// Texte nettoyé : espaces réduits, « 12345.0 » → « 12345 ». Vide : aucun.
fn texte(c: &Cellule) -> Option<String> {
    if *c == Cellule::Vide {
        return None;
    }
    Some(sans_point_zero(&espaces(&c.texte()))).filter(|t| !t.is_empty())
}

fn date(c: &Cellule) -> Option<NaiveDate> {
    if date_vide(c) { None } else { lire_date(c) }
}

fn correspondance(mots: &str, table: &[(&str, &'static str)], avec_espace: bool) -> Option<&'static str> {
    table.iter().find(|(cle, _)| *cle == mots).or_else(|| {
        table.iter().find(|(cle, _)| if avec_espace { mots.starts_with(&format!("{cle} ")) } else { mots.starts_with(cle) })
    }).map(|(_, v)| *v)
}

/// Dans l'ordre du dictionnaire de la maquette : les étapes elles-mêmes d'abord.
const ETAPES_LUES: &[(&str, &str)] = &[
    ("a contacter", "À contacter"), ("contacte", "Contacté"), ("rendez vous", "Rendez-vous"), ("offre faite", "Offre faite"), ("perdu", "Perdu"),
    ("suspect", "À contacter"), ("nouveau", "À contacter"), ("prospect", "Contacté"), ("premier contact", "Contacté"), ("rdv", "Rendez-vous"),
    ("rdv pris", "Rendez-vous"), ("analyse", "Rendez-vous"), ("decouverte", "Rendez-vous"), ("offre", "Offre faite"),
    ("proposition", "Offre faite"), ("devis", "Offre faite"), ("negociation", "Offre faite"), ("abandonne", "Perdu"), ("sans suite", "Perdu"),
];

/// « RDV », « devis envoyé »… ramenés à l'une des ETAPES. Aucune si le texte n'en est aucune.
pub fn lire_etape(texte: &str) -> Option<&'static str> {
    correspondance(&normaliser(texte), ETAPES_LUES, true)
}

const ROLES_LUS: &[(&str, &str)] = &[
    ("decideur", "Décideur"), ("decide", "Décideur"), ("decision", "Décideur"), ("dirigeant", "Décideur"), ("patron", "Décideur"),
    ("acheteur", "Acheteur"), ("achats", "Acheteur"), ("achat", "Acheteur"), ("utilisateur", "Utilisateur"), ("utilise", "Utilisateur"),
    ("autre", "Autre"), ("conseil", "Autre"), ("prescripteur", "Autre"), ("influence", "Autre"),
];

/// « décide », « achats »… ramenés à l'un des ROLES.
pub fn lire_role(texte: &str) -> Option<&'static str> {
    correspondance(&normaliser(texte), ROLES_LUS, true)
}

const LEVIERS_LUS: &[(&str, &str)] = &[
    ("securite", "Sécurité"), ("fiabilite", "Sécurité"), ("garantie", "Sécurité"), ("orgueil", "Orgueil"), ("prestige", "Orgueil"),
    ("image", "Orgueil"), ("nouveaute", "Nouveauté"), ("innovation", "Nouveauté"), ("confort", "Confort"), ("simplicite", "Confort"),
    ("praticite", "Confort"), ("argent", "Argent"), ("prix", "Argent"), ("economie", "Argent"), ("rentabilite", "Argent"),
    ("sympathie", "Sympathie"), ("relation", "Sympathie"), ("service", "Sympathie"), ("ecologie", "Écologie"),
    ("environnement", "Écologie"), ("rse", "Écologie"), ("durabilite", "Écologie"),
];

/// « S », « sécurité », « prix »… ramenés à l'un des LEVIERS. « S » est ambigu (Sécurité, Sympathie).
pub fn lire_levier(texte: &str) -> Option<&'static str> {
    let mots = normaliser(texte);
    if mots.chars().count() == 1 {
        return LEVIERS.iter().find(|l| normaliser(l).starts_with(&mots) && mots != "s").copied();
    }
    correspondance(&mots, LEVIERS_LUS, false)
}

const OUI: &[&str] = &["oui", "o", "x", "1", "vrai", "true", "yes", "regle", "reglee", "clos", "close", "cloture", "ferme", "fermee", "traite",
                       "traitee", "solde", "soldee", "fait", "faite", "termine", "terminee"];

/// « Oui », « X », « réglé », « clos »… : vrai. Tout le reste, vide compris : faux.
pub fn lire_oui(c: &Cellule) -> bool {
    match c {
        Cellule::Vide => false,
        Cellule::Booleen(b) => *b,
        autre => OUI.contains(&normaliser(&autre.texte()).as_str()),
    }
}

/// Le type de la liste qui commence comme la cellule (« appel téléphonique » → « Appel »), sinon `defaut`.
pub fn lire_type(c: &Cellule, types: &[&'static str], defaut: &'static str) -> &'static str {
    let mots = if *c == Cellule::Vide { String::new() } else { normaliser(&c.texte()) };
    types.iter().find(|t| !mots.is_empty() && (mots.starts_with(&normaliser(t)) || normaliser(t).starts_with(&mots))).copied().unwrap_or(defaut)
}

/// Mesure d'un objectif : « ca », « quantite », « clients » ou « visites ».
pub fn lire_mesure(c: &Cellule) -> Option<&'static str> {
    let mots = if *c == Cellule::Vide { String::new() } else { normaliser(&c.texte()) };
    let commence = |p: &[&str]| p.iter().any(|x| mots.starts_with(x));
    if commence(&["ca", "chiffre", "montant", "euro"]) {
        Some("ca")
    } else if commence(&["quantite", "qte", "volume", "unite"]) {
        Some("quantite")
    } else if commence(&["client", "nombre de client", "diffusion"]) {
        Some("clients")
    } else if commence(&["visite", "nombre de visite", "rdv", "rendez"]) {
        Some("visites")
    } else {
        None
    }
}

/// « Surgelés ; Boissons » → deux valeurs. La virgule n'est pas un séparateur : « Fruits rouges 2,5 kg ».
pub fn lire_liste(c: &Cellule) -> Vec<String> {
    if *c == Cellule::Vide {
        return vec![];
    }
    SEPARATEURS.split(&c.texte()).map(espaces).filter(|x| !x.is_empty()).collect()
}

/// « Remise quantité », « remise sur montant », « 12+1 », « gratuité »… : « quantite », « montant » ou « gratuite ».
pub fn lire_genre(texte: &str) -> Option<&'static str> {
    let normes = normaliser(texte);
    let mots: BTreeSet<&str> = normes.split(' ').collect();
    let un = |l: &[&str]| l.iter().any(|m| mots.contains(m));
    if DOUZE_PLUS_UN.is_match(texte) || un(&["gratuit", "gratuits", "gratuite", "gratuites", "offert", "offerts"]) {
        Some("gratuite")
    } else if un(&["montant", "chiffre", "panier", "euros", "ca"]) {
        Some("montant")
    } else if un(&["quantite", "quantites", "qte", "volume", "unites", "colis", "cartons"]) {
        Some("quantite")
    } else {
        None
    }
}

fn position_valide(latitude: Option<f64>, longitude: Option<f64>) -> bool {
    matches!((latitude, longitude), (Some(la), Some(lo)) if (-90.0..=90.0).contains(&la) && (-180.0..=180.0).contains(&lo))
}

/// Une cellule, comme la lit la maquette pour cette sorte et cette colonne.
fn lire(sorte: Sorte, colonne: &str, c: &Cellule) -> Option<Valeur> {
    let t = |x: Option<String>| x.map(Valeur::Texte);
    let n = |c: &Cellule| lire_nombre(c).map(Valeur::Nombre);
    let d = |c: &Cellule| date(c).map(Valeur::Date);
    let s = |x: Option<&'static str>| x.map(|x| Valeur::Texte(x.into()));
    match (sorte, colonne) {
        (Sorte::Clients, "potentiel" | "latitude" | "longitude" | "montant_offre" | "plafond") => n(c),
        (Sorte::Clients, "etape") => if *c == Cellule::Vide { None } else { s(lire_etape(&c.texte())) },
        (Sorte::Clients | Sorte::Contacts, "telephone") => {
            let x = texte(c)?;
            // Excel enlève le zéro de tête des nombres.
            Some(Valeur::Texte(if TELEPHONE_SANS_ZERO.is_match(&x) { format!("0{x}") } else { x }))
        }
        (Sorte::Clients, "code_postal") => {
            let x = texte(c)?;
            let manque = if matches!(c, Cellule::Texte(_)) { 0 } else { 5usize.saturating_sub(x.chars().count()) };
            Some(Valeur::Texte(format!("{}{x}", "0".repeat(manque))))
        }
        (Sorte::Clients, "groupement") => {
            let x = texte(c)?;
            // « Indépendant » est noté par un texte vide : contrairement à une cellule vide, il retire l'ancien groupement.
            let independant = ["independant", "independante", "independants", "aucun", "sans", "non"].contains(&normaliser(&x).as_str());
            Some(Valeur::Texte(if independant { String::new() } else { x }))
        }
        (Sorte::Contacts, "role") => if *c == Cellule::Vide { None } else { s(lire_role(&c.texte())) },
        (Sorte::Produits, "prix" | "plancher" | "cout") => n(c),
        (Sorte::Produits, "rupture") => if *c == Cellule::Vide { None } else { d(c) },
        (Sorte::Arguments, "levier") => if *c == Cellule::Vide { None } else { s(lire_levier(&c.texte())) },
        (Sorte::Produits, "presentation" | "caracteristiques") => {
            if *c == Cellule::Vide {
                return None;
            }
            t(Some(sans_point_zero(c.texte().trim())).filter(|x| !x.is_empty()))
        }
        (Sorte::Factures, "date_facture" | "echeance") | (Sorte::Incidents, "date_incident") | (Sorte::Visites, "date_visite" | "echeance")
        | (Sorte::Objectifs, "debut" | "fin") | (Sorte::Conditions, "debut" | "fin") => d(c),
        (Sorte::Factures, "montant") | (Sorte::Objectifs, "cible") | (Sorte::Conditions, "seuil" | "offerts") => n(c),
        (Sorte::Incidents, "type") => s(Some(lire_type(c, TYPES_INCIDENT, "Autre"))),
        (Sorte::Incidents, "regle") | (Sorte::Visites, "action_faite") => Some(Valeur::Oui(lire_oui(c))),
        (Sorte::Visites, "type") => s(Some(lire_type(c, TYPES_VISITE, "Visite"))),
        (Sorte::Objectifs, "mesure") => s(lire_mesure(c)),
        (Sorte::Objectifs, "commerciaux" | "types" | "groupements" | "familles" | "produits" | "villes" | "clients")
        | (Sorte::Conditions, "familles" | "produits") => Some(Valeur::Liste(lire_liste(c))),
        // Le type d'une condition est lu plus tard, après le « 12+1 ».
        (Sorte::Conditions, "genre") => if *c == Cellule::Vide { None } else { Some(Valeur::Texte(c.texte().trim().to_string())) },
        (Sorte::Conditions, "remise") => match c {
            Cellule::Texte(x) => lire_nombre(&Cellule::Texte(x.replace('%', ""))).map(Valeur::Nombre),
            autre => n(autre),
        },
        _ => t(texte(c)),
    }
}

/// Nom connu de la base qui s'écrit pareil, à la casse et aux accents près ; sinon le nom tel quel.
fn rapprocheur(base: &Base, sql: &str) -> R<impl Fn(&str) -> String> {
    let mut connus: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for l in base.requete(sql, &[])?.lignes {
        if let Some(nom) = l[0].as_str() {
            connus.entry(normaliser(nom)).or_default().insert(nom.to_string());
        }
    }
    Ok(move |nom: &str| match connus.get(&normaliser(nom)) {
        Some(p) if p.len() == 1 => p.iter().next().unwrap().clone(),
        _ => nom.to_string(),
    })
}

const CLIENTS_CONNUS: &str = "SELECT client FROM lignes UNION SELECT nom FROM clients";

/// Lignes du fichier prêtes à importer. `qui` : auteur des visites quand le fichier n'a pas de colonne Commercial
/// (vide : chaque visite compte pour le commercial du client).
pub fn preparer(base: &Base, sorte: Sorte, brut: &Brut, choix: &Choix, qui: Option<&str>) -> R<Pretes> {
    let colonnes = sorte.colonnes();
    let rangs: Vec<Option<usize>> =
        colonnes.iter().map(|c| choisi(choix, c.nom).and_then(|e| brut.entetes.iter().position(|x| x == e))).collect();
    let mut lignes: Vec<(usize, Vec<Option<Valeur>>)> = Vec::new();
    let mut ignorees = Vec::new();
    for (i, l) in brut.lignes.iter().enumerate() {
        let ligne: Vec<Option<Valeur>> = colonnes
            .iter()
            .zip(&rangs)
            .map(|(c, r)| {
                let cellule = r.and_then(|r| l.get(r)).cloned().unwrap_or(Cellule::Vide);
                // Colonne absente du fichier : la lecture d'une cellule vide (type par défaut, « non », liste vide).
                lire(sorte, c.nom, &cellule)
            })
            .collect();
        let manque = colonnes.iter().zip(&ligne).any(|(c, v)| {
            let obligatoire = c.obligatoire && !(sorte == Sorte::Conditions && c.nom == "seuil");
            obligatoire && match v {
                None => true,
                Some(Valeur::Liste(l)) => l.is_empty(),
                _ => false,
            }
        });
        if manque { ignorees.push(brut.rangs[i]) } else { lignes.push((brut.rangs[i], ligne)) }
    }
    let mut pretes = Pretes { sorte, lignes: vec![], ignorees, ecartees: vec![] };
    match sorte {
        Sorte::Clients => {
            let (la, lo) = (rang(colonnes, "latitude"), rang(colonnes, "longitude"));
            for (_, l) in &mut lignes {
                let nombre = |v: &Option<Valeur>| if let Some(Valeur::Nombre(x)) = v { Some(*x) } else { None };
                // Une position hors du globe, ou dont il manque une moitié, n'est pas gardée.
                if !position_valide(nombre(&l[la]), nombre(&l[lo])) {
                    l[la] = None;
                    l[lo] = None;
                }
            }
        }
        Sorte::Conditions => lignes = conditions(colonnes, brut, choix, lignes, &mut pretes.ignorees),
        Sorte::Visites if choisi(choix, "commercial").is_none() => {
            let qui = qui.map(str::trim).filter(|q| !q.is_empty()).map(|q| Valeur::Texte(q.into()));
            let r = rang(colonnes, "commercial");
            for (_, l) in &mut lignes {
                l[r] = qui.clone();
            }
        }
        _ => {}
    }
    // « BOULANGERIE MARTIN » rejoint « Boulangerie Martin », déjà présent dans les commandes ou les fiches.
    let (cle, sql) = match sorte {
        Sorte::Clients => ("nom", CLIENTS_CONNUS),
        Sorte::Produits | Sorte::Arguments => ("produit", "SELECT produit FROM lignes UNION SELECT produit FROM catalogue"),
        Sorte::Objectifs => ("", ""),
        _ => ("client", CLIENTS_CONNUS),
    };
    if !cle.is_empty() {
        let rapprocher = rapprocheur(base, sql)?;
        let r = rang(colonnes, cle);
        for (_, l) in &mut lignes {
            if let Some(Valeur::Texte(nom)) = &l[r] {
                l[r] = Some(Valeur::Texte(rapprocher(nom)));
            }
        }
    }
    // Objectifs et conditions : des valeurs lisibles, mais qui ne tiennent pas ensemble.
    for (r, l) in lignes {
        let v = Vue::de(sorte, &l);
        let mauvaise = match sorte {
            Sorte::Objectifs => {
                v.texte("mesure").is_none() || !v.nombre("cible").is_some_and(|c| c > 0.0) || v.date("debut") > v.date("fin")
            }
            Sorte::Conditions => condition_invalide(&v),
            _ => false,
        };
        if mauvaise { pretes.ecartees.push(r) } else { pretes.lignes.push(l) }
    }
    Ok(pretes)
}

/// Conditions : « 12+1 » dans la colonne Type donne le seuil et les unités offertes s'ils manquent ; « Tous » en groupement :
/// tous les clients ; une remise en fraction (0,05) est en pourcentage. Sans type reconnu ni seuil, la ligne est ignorée.
fn conditions(colonnes: &[Colonne], brut: &Brut, choix: &Choix, lignes: Vec<(usize, Vec<Option<Valeur>>)>, ignorees: &mut Vec<usize>)
              -> Vec<(usize, Vec<Option<Valeur>>)> {
    let (genre, seuil, offerts, groupement, remise) =
        (rang(colonnes, "genre"), rang(colonnes, "seuil"), rang(colonnes, "offerts"), rang(colonnes, "groupement"), rang(colonnes, "remise"));
    let mut lignes = lignes;
    for (_, l) in &mut lignes {
        let texte_genre = if let Some(Valeur::Texte(g)) = &l[genre] { g.clone() } else { String::new() };
        if let Some(m) = DOUZE_PLUS_UN.captures(&texte_genre) {
            let ou = |v: &Option<Valeur>, x: f64| match v {
                Some(Valeur::Nombre(n)) if *n != 0.0 => Some(Valeur::Nombre(*n)),
                _ => Some(Valeur::Nombre(x)),
            };
            l[seuil] = ou(&l[seuil], m[1].parse().unwrap_or(0.0));
            l[offerts] = ou(&l[offerts], m[2].parse().unwrap_or(0.0));
        }
        l[genre] = lire_genre(&texte_genre).map(|g| Valeur::Texte(g.into()));
        if let Some(Valeur::Texte(g)) = &l[groupement]
            && ["tous", "tous les clients", "tout", "general", "generale"].contains(&normaliser(g).as_str())
        {
            l[groupement] = None;
        }
    }
    let remises: Vec<f64> = lignes.iter().filter_map(|(_, l)| if let Some(Valeur::Nombre(r)) = l[remise] { Some(r) } else { None }).collect();
    let pourcent = choisi(choix, "remise").and_then(|e| brut.entetes.iter().position(|x| x == e)).is_some_and(|i| {
        brut.lignes.iter().any(|l| l.get(i).is_some_and(|c| c.texte().contains('%')))
    });
    if !remises.is_empty() && remises.iter().copied().fold(f64::MIN, f64::max) <= 1.0 && !pourcent {
        for (_, l) in &mut lignes {
            if let Some(Valeur::Nombre(r)) = &mut l[remise] {
                *r *= 100.0;
            }
        }
    }
    let (gardees, sans): (Vec<_>, Vec<_>) = lignes.into_iter().partition(|(_, l)| l[genre].is_some() && l[seuil].is_some());
    ignorees.extend(sans.into_iter().map(|(r, _)| r));
    gardees
}

/// Seuil nul, remise hors de 0 à 100 %, unités offertes absentes, client et groupement à la fois, dates à l'envers.
fn condition_invalide(v: &Vue) -> bool {
    let rempli = |nom| v.texte(nom).is_some_and(|t| !t.is_empty());
    if !v.nombre("seuil").is_some_and(|s| s > 0.0) || (rempli("client") && rempli("groupement")) {
        return true;
    }
    if let (Some(d), Some(f)) = (v.date("debut"), v.date("fin"))
        && d > f
    {
        return true;
    }
    if v.texte("genre") == Some("gratuite") {
        return !v.nombre("offerts").is_some_and(|o| o > 0.0);
    }
    !v.nombre("remise").is_some_and(|r| 0.0 < r && r < 100.0)
}

// --- Écriture en base -------------------------------------------------------------------------------

/// Une valeur pour la base. Une liste passe en texte séparé par le caractère 31, que `LISTE` redécoupe.
fn sql(v: Option<&Valeur>) -> Box<dyn ToSql> {
    match v {
        None => Box::new(None::<String>),
        Some(Valeur::Texte(t)) => Box::new(t.clone()),
        Some(Valeur::Nombre(x)) => Box::new(*x),
        Some(Valeur::Date(d)) => Box::new(*d),
        Some(Valeur::Oui(b)) => Box::new(*b),
        Some(Valeur::Liste(l)) => Box::new(l.join("\u{1f}")),
    }
}

/// Paramètre d'une colonne liste (VARCHAR[]).
const LISTE: &str = "list_filter(string_split(?, chr(31)), lambda x: x <> '')";

/// Texte sans espaces autour ; vide : aucun.
fn net(v: Option<&str>) -> Option<Valeur> {
    v.map(str::trim).filter(|t| !t.is_empty()).map(|t| Valeur::Texte(t.into()))
}

fn transaction<T>(base: &Base, f: impl FnOnce() -> R<T>) -> R<T> {
    base.executer("BEGIN TRANSACTION", &[])?;
    match f() {
        Ok(x) => {
            base.executer("COMMIT", &[])?;
            Ok(x)
        }
        Err(e) => {
            let _ = base.executer("ROLLBACK", &[]);
            Err(e)
        }
    }
}

/// Lignes regroupées par la valeur d'une colonne, dans l'ordre de première apparition.
fn par<'a>(pretes: &'a Pretes, colonne: &str) -> Vec<(String, Vec<&'a [Option<Valeur>]>)> {
    let mut groupes: Vec<(String, Vec<&[Option<Valeur>]>)> = Vec::new();
    for l in &pretes.lignes {
        let cle = Vue::de(pretes.sorte, l).texte(colonne).unwrap_or_default().to_string();
        match groupes.iter_mut().find(|(c, _)| *c == cle) {
            Some((_, g)) => g.push(l),
            None => groupes.push((cle, vec![l])),
        }
    }
    groupes
}

/// Crée ou met à jour des fiches repérées par `cle`. Une valeur vide garde l'ancienne.
fn enregistrer_fiches(base: &Base, table: &str, pretes: &Pretes) -> R<usize> {
    let colonnes = pretes.sorte.colonnes();
    let champs: Vec<String> = colonnes.iter().map(|c| format!("\"{}\"", c.nom)).collect();
    let maj = champs[1..].iter().map(|c| format!("{c} = coalesce(excluded.{c}, {table}.{c})")).collect::<Vec<_>>().join(", ");
    let requete = format!("INSERT INTO {table} ({}) VALUES ({}) ON CONFLICT ({}) DO UPDATE SET {maj}", champs.join(", "),
                          vec!["?"; champs.len()].join(", "), champs[0]);
    let mut cles = BTreeSet::new();
    for l in &pretes.lignes {
        base.executer(&requete, &l.iter().map(|v| sql(v.as_ref())).collect::<Vec<_>>())?;
        if let Some(Valeur::Texte(c)) = &l[0] {
            cles.insert(c.clone());
        }
    }
    Ok(cles.len())
}

fn etapes(base: &Base) -> R<BTreeMap<String, Option<String>>> {
    Ok(base.requete("SELECT nom, etape FROM clients", &[])?.lignes.into_iter()
        .map(|l| (l[0].as_str().unwrap_or_default().to_string(), l[1].as_str().map(String::from))).collect())
}

/// Importe les lignes prêtes. `jour` : date d'un changement d'étape, et situation de l'encours importé.
/// Rend le nombre de fiches, d'interlocuteurs, de factures… importés.
pub fn importer(base: &Base, pretes: &Pretes, jour: NaiveDate) -> R<usize> {
    if pretes.lignes.is_empty() {
        return Err(Erreur::Vide);
    }
    let sorte = pretes.sorte;
    transaction(base, || match sorte {
        Sorte::Clients => {
            // Un changement d'étape est daté du jour dans la table `etapes`.
            let avant = etapes(base)?;
            let n = enregistrer_fiches(base, "clients", pretes)?;
            let apres = etapes(base)?;
            for (nom, _) in par(pretes, "nom") {
                if let Some(Some(e)) = apres.get(&nom)
                    && !e.is_empty()
                    && avant.get(&nom).cloned().flatten().as_ref() != Some(e)
                {
                    base.executer("INSERT INTO etapes (client, etape, date_etape) VALUES (?, ?, ?)",
                                  &[Box::new(nom.clone()), Box::new(e.clone()), Box::new(jour)])?;
                }
            }
            Ok(n)
        }
        Sorte::Produits => enregistrer_fiches(base, "catalogue", pretes),
        Sorte::Contacts | Sorte::Arguments => {
            // Pour chaque client (ou produit) du fichier, ces lignes remplacent les siennes.
            let (cle, table, champs) = if sorte == Sorte::Contacts {
                ("client", "contacts", ["nom", "fonction", "role", "telephone", "email"])
            } else {
                ("produit", "arguments", ["levier", "caracteristique", "avantage", "preuve", ""])
            };
            let champs: Vec<&str> = champs.into_iter().filter(|c| !c.is_empty()).collect();
            let mut n = 0;
            for (qui, groupe) in par(pretes, cle) {
                base.executer(&format!("DELETE FROM {table} WHERE {cle} = ?"), &[Box::new(qui.clone())])?;
                let requete = format!("INSERT INTO {table} ({cle}, rang, {}) VALUES (?, ?, {})", champs.join(", "),
                                      vec!["?"; champs.len()].join(", "));
                for (rang, l) in groupe.iter().enumerate() {
                    let v = Vue::de(sorte, l);
                    let mut valeurs: Vec<Box<dyn ToSql>> = vec![Box::new(qui.clone()), Box::new(rang as i64 + 1)];
                    valeurs.extend(champs.iter().map(|c| sql(net(v.texte(c)).as_ref())));
                    base.executer(&requete, &valeurs)?;
                }
                n += groupe.len();
            }
            Ok(n)
        }
        Sorte::Factures => {
            // L'échéancier remplace le précédent : c'est la situation des comptes au `jour`.
            base.executer("DELETE FROM factures", &[])?;
            for l in &pretes.lignes {
                let v = Vue::de(sorte, l);
                base.executer("INSERT INTO factures (client, numero, date_facture, echeance, montant) VALUES (?, ?, ?, ?, ?)",
                              &[sql(v.valeur("client")), sql(v.valeur("numero")), sql(v.valeur("date_facture")), sql(v.valeur("echeance")),
                                sql(v.valeur("montant"))])?;
            }
            base.executer("DELETE FROM parametres WHERE cle = 'encours_au'", &[])?;
            base.executer("INSERT INTO parametres VALUES ('encours_au', ?)", &[Box::new(jour.to_string())])?;
            Ok(pretes.lignes.len())
        }
        Sorte::Incidents | Sorte::Concurrence => {
            let (table, champs, avec_rang): (&str, &[&str], bool) = if sorte == Sorte::Incidents {
                ("incidents", &["date_incident", "type", "produit", "description", "regle"], false)
            } else {
                ("concurrence", &["concurrent", "gammes", "atout", "remarque"], true)
            };
            for (qui, groupe) in par(pretes, "client") {
                base.executer(&format!("DELETE FROM {table} WHERE client = ?"), &[Box::new(qui.clone())])?;
                let noms = [&["client"][..], if avec_rang { &["rang"] } else { &[] }, champs].concat();
                let requete = format!("INSERT INTO {table} ({}) VALUES ({})", noms.join(", "), vec!["?"; noms.len()].join(", "));
                for (rang, l) in groupe.iter().enumerate() {
                    let v = Vue::de(sorte, l);
                    let mut valeurs: Vec<Box<dyn ToSql>> = vec![Box::new(qui.clone())];
                    if avec_rang {
                        valeurs.push(Box::new(rang as i64 + 1));
                    }
                    for c in champs {
                        valeurs.push(match v.valeur(c) {
                            Some(Valeur::Texte(t)) => sql(net(Some(t)).as_ref()),
                            autre => sql(autre),
                        });
                    }
                    base.executer(&requete, &valeurs)?;
                }
            }
            Ok(pretes.lignes.len())
        }
        Sorte::Visites => {
            // Une visite déjà en base, même client, même jour, même type et même commercial, est remplacée.
            for l in &pretes.lignes {
                let v = Vue::de(sorte, l);
                let commercial = v.texte("commercial").filter(|c| !c.trim().is_empty());
                base.executer("DELETE FROM visites WHERE client = ? AND date_visite = ? AND type = ? AND coalesce(commercial, '') = ?",
                              &[sql(v.valeur("client")), sql(v.valeur("date_visite")), sql(v.valeur("type")),
                                Box::new(commercial.unwrap_or_default().to_string())])?;
                let action = v.texte("action");
                base.executer("INSERT INTO visites (client, date_visite, type, contact, compte_rendu, action, echeance, action_faite, commercial) \
                               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                              &[sql(v.valeur("client")), sql(v.valeur("date_visite")), sql(v.valeur("type")), sql(v.valeur("contact")),
                                sql(v.valeur("compte_rendu")), Box::new(action.map(String::from)),
                                if action.is_some() { sql(v.valeur("echeance")) } else { Box::new(None::<NaiveDate>) },
                                Box::new(action.is_some_and(|a| !a.is_empty()) && v.oui("action_faite")),
                                Box::new(commercial.map(String::from))])?;
            }
            Ok(pretes.lignes.len())
        }
        Sorte::Objectifs => {
            // Un objectif déjà en base avec le même nom, les mêmes dates et le même commercial est remplacé.
            const PORTEES: [&str; 7] = ["commerciaux", "types", "groupements", "familles", "produits", "villes", "clients"];
            let existants = base.requete("SELECT id, libelle, debut, fin, commerciaux FROM objectifs", &[])?.lignes;
            let requete = format!("INSERT INTO objectifs (libelle, debut, fin, mesure, cible, {}) VALUES (?, ?, ?, ?, ?, {})",
                                  PORTEES.join(", "), vec![LISTE; PORTEES.len()].join(", "));
            for l in &pretes.lignes {
                let v = Vue::de(sorte, l);
                let mut commerciaux = v.liste("commerciaux");
                commerciaux.sort();
                let cle = (normaliser(v.texte("libelle").unwrap_or_default()), v.date("debut").map(|d| d.to_string()),
                           v.date("fin").map(|d| d.to_string()), commerciaux);
                for e in &existants {
                    let mut theirs: Vec<String> =
                        e[4].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                    theirs.sort();
                    let leur = (normaliser(e[1].as_str().unwrap_or_default()), e[2].as_str().map(String::from), e[3].as_str().map(String::from),
                                theirs);
                    if leur == cle {
                        base.executer("DELETE FROM objectifs WHERE id = ?", &[Box::new(e[0].as_i64())])?;
                    }
                }
                let mut valeurs: Vec<Box<dyn ToSql>> = ["libelle", "debut", "fin", "mesure", "cible"].iter().map(|c| sql(v.valeur(c))).collect();
                valeurs.extend(PORTEES.iter().map(|c| sql(v.valeur(c))));
                base.executer(&requete, &valeurs)?;
            }
            Ok(pretes.lignes.len())
        }
        Sorte::Conditions => {
            // Une condition déjà en base avec le même nom, pour le même client ou le même groupement, est remplacée.
            let existants = base.requete("SELECT id, libelle, client, groupement FROM conditions", &[])?.lignes;
            let champs = ["libelle", "client", "groupement", "familles", "produits", "genre", "seuil", "remise", "offerts", "debut", "fin",
                          "remarque"];
            let marques: Vec<&str> = champs.iter().map(|c| if matches!(*c, "familles" | "produits") { LISTE } else { "?" }).collect();
            let requete = format!("INSERT INTO conditions ({}) VALUES ({})", champs.join(", "), marques.join(", "));
            for l in &pretes.lignes {
                let v = Vue::de(sorte, l);
                let cle = (normaliser(v.texte("libelle").unwrap_or_default()), v.texte("client").unwrap_or_default().to_string(),
                           v.texte("groupement").unwrap_or_default().to_string());
                for e in &existants {
                    let leur = (normaliser(e[1].as_str().unwrap_or_default()), e[2].as_str().unwrap_or_default().to_string(),
                                e[3].as_str().unwrap_or_default().to_string());
                    if leur == cle {
                        base.executer("DELETE FROM conditions WHERE id = ?", &[Box::new(e[0].as_i64())])?;
                    }
                }
                let gratuite = v.texte("genre") == Some("gratuite");
                let valeurs: Vec<Box<dyn ToSql>> = champs
                    .iter()
                    .map(|c| match *c {
                        "remise" if gratuite => Box::new(None::<f64>) as Box<dyn ToSql>,
                        "offerts" if !gratuite => Box::new(None::<f64>),
                        "familles" | "produits" => Box::new(v.liste(c).join("\u{1f}")),
                        _ => sql(v.valeur(c)),
                    })
                    .collect();
                base.executer(&requete, &valeurs)?;
            }
            Ok(pretes.lignes.len())
        }
    })
}
