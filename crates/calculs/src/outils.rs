//! Registre des outils : libellé affiché sur la ligne « Calcul », et axes du filtre dont chacun tient compte.
//! Même registre que la maquette (`outils.py`). Les contraintes lues par l'assistant viendront avec lui.

/// Axes du filtre, sans le produit ni la famille.
pub const SANS_ARTICLES: &[&str] = &["client", "ville", "groupement", "commercial"];

pub struct Outil {
    pub nom: &'static str,
    pub libelle: &'static str,
    /// Axes du filtre qui jouent dans le calcul ; `None` : tous.
    pub garde: Option<&'static [&'static str]>,
}

const fn o(nom: &'static str, libelle: &'static str, garde: Option<&'static [&'static str]>) -> Outil {
    Outil { nom, libelle, garde }
}

/// Dans l'ordre du choix à la main.
pub const OUTILS: &[Outil] = &[
    o("chiffre_affaires", "Chiffre d'affaires", None),
    o("analyse_ventes", "Analyse des ventes", None),
    o("preparer_visite", "Préparer une visite", Some(&["client"])),
    o("cibler_clients", "Clients à cibler", None),
    o("clients_a_risque", "Clients à risque", None),
    o("suivi_objectifs", "Objectifs", Some(&[])),
    o("historique_visites", "Historique des visites", Some(SANS_ARTICLES)),
    o("clients_a_visiter", "Clients sans visite récente", Some(SANS_ARTICLES)),
    o("evolution_mensuelle", "Évolution mensuelle", None),
    o("meilleurs_clients", "Classement des clients", None),
    o("meilleurs_produits", "Classement des produits", None),
    o("repartition_familles", "Ventes par famille", None),
    o("repartition_villes", "Ventes par ville", None),
    o("clients_en_baisse", "En baisse sur un an", None),
    o("clients_en_hausse", "En hausse sur un an", None),
    o("clients_inactifs", "Sans commande récente", None),
    o("produits_a_proposer", "Produits à proposer", None),
    o("portefeuille", "Carnet de commandes", None),
    o("suivi_commandes", "Suivi des commandes", None),
    o("remises", "Remises accordées", None),
    o("remises_a_revoir", "Remises à revoir", None),
    o("fiche_client", "Fiche client", Some(&["client"])),
    o("fiche_produit", "Fiche produit", Some(&["produit"])),
    o("prospects", "Prospects", Some(&["ville", "groupement"])),
    o("segments_clients", "Segments de clients", Some(SANS_ARTICLES)),
    o("cohortes", "Fidélité de la clientèle", None),
    o("couverture_visites", "Couverture des gros clients", Some(SANS_ARTICLES)),
    o("potentiel_clients", "Potentiel des clients", Some(SANS_ARTICLES)),
    o("commandes", "Commandes et panier moyen", None),
    o("quantites", "Quantités vendues", None),
    o("nombre", "Comptage", None),
    o("comparer", "Comparaison", None),
    o("marges", "Marges", None),
    o("ventes_sous_plancher", "Ventes sous le prix plancher", None),
    o("impayes", "Impayés", Some(SANS_ARTICLES)),
    o("bilan_operations", "Bilan d'opération", None),
    o("repartition_commerciaux", "Ventes par commercial", None),
    o("repartition_groupements", "Ventes par groupement", None),
];

pub fn outil(nom: &str) -> Option<&'static Outil> {
    OUTILS.iter().find(|o| o.nom == nom)
}
