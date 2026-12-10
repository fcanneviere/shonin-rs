//! Registre des outils : chaque analyse est déclarée une seule fois ici. Même registre que la maquette (`outils.py`).
//!
//! Pour chaque outil : son libellé, ce qu'il fait (pour l'utilisateur et pour le modèle) et ce qu'il accepte.
//! Les règles de l'assistant et le contrôle de la fiche du modèle lisent les mêmes contraintes :
//! une analyse qui ne sait pas tenir compte d'un élément cité n'est jamais lancée.

/// Axes du filtre, sans le produit ni la famille : pour les analyses qui portent sur les clients, tous produits confondus.
pub const SANS_ARTICLES: &[&str] = &["client", "ville", "groupement", "commercial"];

pub const TOUS_LES_CLIENTS: &str =
    "Cette analyse porte sur tous les clients, sur ses propres périodes : elle ne se fait pas pour un client ni pour une période choisie.";
pub const SANS_ARTICLE: &str = "Cette analyse ne se fait pas pour un produit ou une famille.";

pub struct Outil {
    pub nom: &'static str,
    /// Affiché sur la ligne « Calcul » et les boutons.
    pub libelle: &'static str,
    /// Ce que fait l'outil, pour l'utilisateur.
    pub aide: &'static str,
    /// Ce que fait l'outil, avec les mots d'un commercial : lu par le modèle.
    pub sens: &'static str,
    /// Tient compte d'un groupement ou d'un commercial cité.
    pub equipe: bool,
    /// « un » : exactement un client cité ; « aucun » : pas de client cité ; « libre ».
    pub client: &'static str,
    /// « requis » : un produit ou une famille ; « produit » : un produit ; « aucun » : ni l'un ni l'autre ; « libre ».
    pub articles: &'static str,
    /// Accepte une période choisie. Sinon l'outil a ses propres dates.
    pub periode: bool,
    /// Sans période, mais lit la situation du jour : « en ce moment » lui convient.
    pub en_ce_moment: bool,
    /// Accepte une ville citée.
    pub ville: bool,
    /// Axes du filtre qui jouent dans le calcul ; `None` : tous.
    pub garde: Option<&'static [&'static str]>,
    /// Raison donnée quand un élément cité n'est pas accepté.
    pub refus: &'static str,
}

const DEFAUT: Outil = Outil {
    nom: "", libelle: "", aide: "", sens: "", equipe: false, client: "libre", articles: "libre", periode: true, en_ce_moment: false,
    ville: true, garde: None, refus: "",
};

/// Dans l'ordre du choix à la main.
pub const OUTILS: &[Outil] = &[
    Outil { nom: "chiffre_affaires", libelle: "Chiffre d'affaires", aide: "Donne le chiffre d'affaires total, le nombre de clients et la comparaison avec l'an dernier.", sens: "montant total des ventes, d'un client, d'un produit ou d'une période", equipe: true, ..DEFAUT },
    Outil { nom: "analyse_ventes", libelle: "Analyse des ventes", aide: "Analyse les ventes et explique d'où vient une baisse ou une hausse du chiffre d'affaires.", sens: "bilan et explication : pourquoi les ventes montent ou baissent, ce qui ne va pas", equipe: true, ..DEFAUT },
    Outil { nom: "preparer_visite", libelle: "Préparer une visite", aide: "Prépare la visite ou le rendez-vous chez un client : situation, points à aborder, produits à proposer.", sens: "préparer un rendez-vous, un repas ou une rencontre à venir avec un client cité : tout ce qu'il faut savoir avant", client: "un", articles: "aucun", periode: false, en_ce_moment: true, garde: Some(&["client"]), refus: "La préparation d'une visite se fait sur la situation du client à la dernière date de la base, tous produits confondus.", ..DEFAUT },
    Outil { nom: "cibler_clients", libelle: "Clients à cibler", aide: "Trouve les clients à qui proposer un produit, une famille ou une promotion.", sens: "à quels clients vendre un produit ou une famille cités : offre, promotion, lancement, noms de clients pour écouler un stock", client: "aucun", articles: "requis", periode: false, en_ce_moment: true, refus: "Le ciblage porte sur les 12 derniers mois, pour tous les clients : il ne se fait pas pour un client ni pour une période.", ..DEFAUT },
    Outil { nom: "clients_a_risque", libelle: "Clients à risque", aide: "Détecte les clients à risque : rythme rompu, commandes en chute, produits abandonnés.", sens: "clients qui risquent de partir, qui inquiètent, à traiter en priorité", periode: false, en_ce_moment: true, refus: "Les clients à risque se lisent à la dernière date de la base : sans période choisie.", ..DEFAUT },
    Outil { nom: "suivi_objectifs", libelle: "Objectifs", aide: "Donne l'avancement des objectifs du commercial : atteint, en retard, reste à faire.", sens: "objectifs du commercial, en tout ou pour une famille : avance, retard, dans les temps ou non, ce qu'il manque", equipe: true, garde: Some(&[]), ..DEFAUT },
    Outil { nom: "historique_visites", libelle: "Historique des visites", aide: "Liste les visites passées et leurs comptes rendus.", sens: "visites passées et comptes rendus : ce qui a été dit, quand le client a été vu", equipe: true, articles: "aucun", garde: Some(SANS_ARTICLES), refus: SANS_ARTICLE, ..DEFAUT },
    Outil { nom: "clients_a_visiter", libelle: "Clients sans visite récente", aide: "Liste les clients qui n'ont pas été visités depuis longtemps.", sens: "clients que le commercial n'a pas visités depuis longtemps", equipe: true, articles: "aucun", periode: false, en_ce_moment: true, garde: Some(SANS_ARTICLES), refus: "Les clients sans visite se comptent en jours depuis la dernière visite, tous produits confondus : citez une durée (« depuis 3 mois »), pas une période ni un produit.", ..DEFAUT },
    Outil { nom: "evolution_mensuelle", libelle: "Évolution mensuelle", aide: "Montre l'évolution des ventes mois par mois (tendance, courbe, saisonnalité).", sens: "ventes mois par mois : tendance, saison, meilleurs et moins bons mois", equipe: true, ..DEFAUT },
    Outil { nom: "meilleurs_clients", libelle: "Classement des clients", aide: "Classement des plus gros clients, ceux qui achètent le plus.", sens: "classement des clients selon leurs achats", equipe: true, ..DEFAUT },
    Outil { nom: "meilleurs_produits", libelle: "Classement des produits", aide: "Classe les produits les plus vendus.", sens: "produits qui se vendent le plus ou le moins, ou produits qu'un client achète d'habitude", equipe: true, ..DEFAUT },
    Outil { nom: "repartition_familles", libelle: "Ventes par famille", aide: "Répartit les ventes par famille de produits.", sens: "ventes par famille (gamme) de produits", equipe: true, ..DEFAUT },
    Outil { nom: "repartition_villes", libelle: "Ventes par ville", aide: "Répartit les ventes par ville ou secteur géographique.", sens: "ventes par ville (secteur)", equipe: true, ..DEFAUT },
    Outil { nom: "clients_en_baisse", libelle: "En baisse sur un an", aide: "Liste les clients qui achètent moins que l'an dernier : baisse, recul, perte.", sens: "clients, produits, familles ou villes qui vendent moins que l'an dernier : comparaison sur un an", equipe: true, ..DEFAUT },
    Outil { nom: "clients_en_hausse", libelle: "En hausse sur un an", aide: "Liste les clients qui achètent plus que l'an dernier : hausse, progression, croissance.", sens: "clients, produits, familles ou villes qui progressent par rapport à l'an dernier", equipe: true, ..DEFAUT },
    Outil { nom: "clients_inactifs", libelle: "Sans commande récente", aide: "Liste les clients qui ne commandent plus, à relancer, rappeler ou visiter.", sens: "clients qui n'ont plus commandé depuis un certain temps", equipe: true, ..DEFAUT },
    Outil { nom: "produits_a_proposer", libelle: "Produits à proposer", aide: "Suggère à un client des produits qu'il n'achète pas encore (opportunités).", sens: "quels nouveaux produits vendre ou caser chez un client cité", client: "un", ..DEFAUT },
    Outil { nom: "portefeuille", libelle: "Carnet de commandes", aide: "Donne le carnet de commandes : ce qui est commandé mais pas encore facturé.", sens: "commandes passées mais pas encore facturées : montant en attente", equipe: true, ..DEFAUT },
    Outil { nom: "suivi_commandes", libelle: "Suivi des commandes", aide: "Détaille les commandes : produits, quantités, remises, dates de commande, de livraison et de facture.", sens: "détail des commandes : ce qu'un client a commandé, pris ou reçu, dernières commandes, livré ou pas, dates de livraison et de facture", equipe: true, ..DEFAUT },
    Outil { nom: "remises", libelle: "Remises accordées", aide: "Donne le niveau de remise par client ou par produit.", sens: "niveau des remises accordées", equipe: true, ..DEFAUT },
    Outil { nom: "remises_a_revoir", libelle: "Remises à revoir", aide: "Repère les remises plus fortes que celles des clients comparables, sur le même produit.", sens: "remises trop fortes par rapport aux clients comparables : trop de cadeaux, prix bradés, gestes à revoir", ..DEFAUT },
    Outil { nom: "fiche_client", libelle: "Fiche client", aide: "Donne l'adresse, le contact, le téléphone, l'e-mail et le type d'un client.", sens: "coordonnées d'un client cité : adresse, téléphone, e-mail, contact. Pas ce qu'il achète", client: "un", articles: "aucun", periode: false, en_ce_moment: true, garde: Some(&["client"]), refus: "La fiche d'un client ne se fait pas pour un produit ni pour une période.", ..DEFAUT },
    Outil { nom: "fiche_produit", libelle: "Fiche produit", aide: "Présente un produit : description, caractéristiques, allergènes, prix tarif, argumentaire et ventes.", sens: "présenter un produit cité : description, caractéristiques, allergènes, prix tarif, arguments pour le vendre", client: "aucun", articles: "produit", periode: false, ville: false, garde: Some(&["produit"]), refus: "La fiche produit ne se fait pas pour un client, une ville ni pour une période.", ..DEFAUT },
    Outil { nom: "prospects", libelle: "Prospects", aide: "Liste les prospects par étape et ceux à relancer, avec le taux de transformation et la durée du cycle de vente.", sens: "prospects, pas encore clients : où en est chaque démarche, lesquels relancer, taux de gain, durée pour les gagner", client: "aucun", articles: "aucun", periode: false, garde: Some(&["ville", "groupement"]), refus: "La liste des prospects ne se fait pas pour un client, un produit ou une période.", ..DEFAUT },
    Outil { nom: "segments_clients", libelle: "Segments de clients", aide: "Classe les clients par récence, fréquence et montant : piliers, à reconquérir, réguliers…", sens: "ranger tous les clients en groupes selon leur dernière commande, leur fréquence d'achat et leur CA : piliers, à reconquérir…", client: "aucun", articles: "aucun", periode: false, garde: Some(SANS_ARTICLES), refus: TOUS_LES_CLIENTS, ..DEFAUT },
    Outil { nom: "cohortes", libelle: "Fidélité de la clientèle", aide: "Clients gardés, perdus et nouveaux d'une année sur l'autre, et part du CA conservée.", sens: "fidélité de la clientèle d'une année sur l'autre : clients gardés, perdus, nouveaux, part du CA conservée", client: "aucun", periode: false, refus: TOUS_LES_CLIENTS, ..DEFAUT },
    Outil { nom: "couverture_visites", libelle: "Couverture des gros clients", aide: "Dit si les gros clients sont visités, et compare les ventes des clients visités et des autres.", sens: "les gros clients sont-ils bien visités, et les clients visités achètent-ils plus que les autres", client: "aucun", articles: "aucun", periode: false, garde: Some(SANS_ARTICLES), refus: TOUS_LES_CLIENTS, ..DEFAUT },
    Outil { nom: "potentiel_clients", libelle: "Potentiel des clients", aide: "Classe les clients selon leur potentiel restant à prendre.", sens: "clients chez qui on pourrait vendre beaucoup plus, tous produits confondus : argent laissé sur la table", articles: "aucun", periode: false, en_ce_moment: true, garde: Some(SANS_ARTICLES), refus: "Le potentiel se calcule sur les 12 derniers mois, tous produits confondus : sans période ni produit.", ..DEFAUT },
    Outil { nom: "commandes", libelle: "Commandes et panier moyen", aide: "Compte les commandes et calcule le panier moyen.", sens: "nombre de commandes et montant moyen d'une commande", equipe: true, ..DEFAUT },
    Outil { nom: "quantites", libelle: "Quantités vendues", aide: "Donne les quantités vendues, en unités.", sens: "nombre d'unités vendues d'un produit", equipe: true, ..DEFAUT },
    Outil { nom: "nombre", libelle: "Comptage", aide: "Compte les clients, produits, familles ou villes.", sens: "compter les clients, les produits, les familles ou les villes", equipe: true, ..DEFAUT },
    Outil { nom: "comparer", libelle: "Comparaison", aide: "Compare deux périodes, ou plusieurs clients, villes, familles ou produits.", sens: "comparer deux périodes citées, ou plusieurs clients, villes, familles ou produits cités", equipe: true, ..DEFAUT },
    Outil { nom: "marges", libelle: "Marges", aide: "Donne la marge brute (CA moins coût de revient) et le taux de marge, par client, produit, famille…", sens: "marge brute, rentabilité : ce que rapportent les ventes une fois le coût d'achat déduit", equipe: true, ..DEFAUT },
    Outil { nom: "ventes_sous_plancher", libelle: "Ventes sous le prix plancher", aide: "Liste les ventes faites sous le prix plancher du catalogue.", sens: "ventes faites en dessous du prix plancher, prix trop bas", equipe: true, ..DEFAUT },
    Outil { nom: "impayes", libelle: "Impayés", aide: "Donne les factures échues non réglées et les encours au-delà de l'autorisé.", sens: "factures échues non réglées, clients qui doivent de l'argent ou paient en retard, encours dépassé", equipe: true, articles: "aucun", periode: false, garde: Some(SANS_ARTICLES), refus: "Les impayés se lisent à la date de l'échéancier importé, tous produits confondus : sans période ni produit.", ..DEFAUT },
    Outil { nom: "bilan_operations", libelle: "Bilan d'opération", aide: "Donne le bilan d'une opération commerciale enregistrée : promotion, quinzaine, lancement.", sens: "résultat d'une promotion ou d'une opération commerciale passée : a-t-elle marché, combien a-t-elle rapporté", client: "aucun", periode: false, ville: false, refus: "Le bilan d'une opération se fait sur ses propres dates, pour tous les clients et toutes les villes.", ..DEFAUT },
    Outil { nom: "repartition_commerciaux", libelle: "Ventes par commercial", aide: "Répartit les ventes par commercial.", sens: "ventes par commercial de l'équipe", equipe: true, ..DEFAUT },
    Outil { nom: "repartition_groupements", libelle: "Ventes par groupement", aide: "Répartit les ventes par groupement ou centrale d'achat.", sens: "ventes par groupement (centrale d'achat, coopérative)", equipe: true, ..DEFAUT },
];

pub fn outil(nom: &str) -> Option<&'static Outil> {
    OUTILS.iter().find(|o| o.nom == nom)
}
