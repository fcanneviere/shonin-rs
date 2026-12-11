//! Consigne du modèle et format de sa fiche. Comme `traduction.py` de la maquette, au caractère près :
//! le modèle reçoit exactement le texte qui a servi à son évaluation.
//!
//! Le modèle ne voit aucune donnée et ne produit aucun chiffre. Il remplit une fiche au format imposé :
//! l'analyse voulue, les noms cités et les conditions de la question. `reponse` contrôle cette fiche avant tout calcul.

use std::sync::LazyLock;

use calculs::outils::outil;
use serde_json::{Value, json};

/// Réponses du modèle qui ne sont pas des outils : le contrôle de la fiche les convertit ou refuse.
const SPECIALES: [(&str, &str); 3] = [
    ("commandes_a_livrer", "commandes que le client attend encore, pas encore livrées"),
    ("commandes_livrees_non_facturees", "commandes déjà livrées mais pas encore facturées"),
    ("aucune", "tout le reste : information absente, prévision, rédaction, conversation, sujet sans rapport"),
];

/// Ordre des analyses dans la consigne. Le changer change les réponses du modèle : relancer l'évaluation.
pub const ORDRE: [&str; 41] = ["chiffre_affaires", "evolution_mensuelle", "analyse_ventes", "comparer", "meilleurs_clients", "meilleurs_produits",
    "repartition_familles", "repartition_villes", "repartition_groupements", "repartition_commerciaux", "marges",
    "ventes_sous_plancher", "impayes", "bilan_operations", "quantites", "commandes", "nombre", "clients_en_baisse",
    "clients_en_hausse", "clients_inactifs", "clients_a_risque", "potentiel_clients", "cibler_clients", "produits_a_proposer",
    "portefeuille", "suivi_commandes", "commandes_a_livrer", "commandes_livrees_non_facturees", "remises", "remises_a_revoir",
    "fiche_client", "fiche_produit", "prospects", "segments_clients", "cohortes", "couverture_visites", "preparer_visite",
    "historique_visites", "clients_a_visiter", "suivi_objectifs", "aucune"];

/// Question, puis (noms, condition, analyse, par, ordre).
const EXEMPLES: [(&str, (&[&str], &str, &str, &str, &str)); 14] = [
    ("Combien a pris la pizzeria Roma au printemps dernier ?", (&["pizzeria Roma"], "", "chiffre_affaires", "", "")),
    ("Quels articles marchent le moins bien à Lyon ?", (&["Lyon"], "", "meilleurs_produits", "", "moins")),
    ("Mes clients qui ont dépensé entre 200 et 900 euros", (&[], "entre 200 et 900 euros", "meilleurs_clients", "", "")),
    ("Les ventes de vaisselle, sauf aux écoles", (&["vaisselle", "écoles"], "sauf aux écoles", "chiffre_affaires", "", "")),
    ("Trouve-moi du monde pour écouler les nappes", (&["nappes"], "", "cibler_clients", "", "")),
    ("Il pleut demain ?", (&[], "", "aucune", "", "")),
    ("Quelles gammes dégringolent ?", (&[], "", "clients_en_baisse", "famille", "")),
    ("Le numéro du directeur de la pizzeria Roma ?", (&["pizzeria Roma"], "", "fiche_client", "", "")),
    ("Je fais trop de cadeaux à Durand ?", (&["Durand"], "", "remises_a_revoir", "", "")),
    ("Combien je gagne sur chaque vente de savon ?", (&["savon"], "", "marges", "", "")),
    ("Qui traîne à me régler ?", (&[], "", "impayes", "", "")),
    ("Je vois le gérant de chez Durand ce soir, un topo ?", (&["Durand"], "", "preparer_visite", "", "")),
    ("Qu'est-ce que je dis pour vendre les nappes brodées ?", (&["nappes brodées"], "", "fiche_produit", "", "")),
    ("Mes pistes de nouveaux clients, ça avance ?", (&[], "", "prospects", "", "")),
];

/// Ce que l'analyse fait, avec les mots d'un commercial (`sens` du registre).
fn sens(nom: &str) -> &'static str {
    outil(nom).map(|o| o.sens).unwrap_or_else(|| SPECIALES.iter().find(|(n, _)| *n == nom).map(|(_, s)| *s).unwrap_or_default())
}

/// Texte JSON écrit comme `json.dumps(…, ensure_ascii=False)` : « , » et « : » suivis d'une espace.
pub fn json_python(v: &Value) -> String {
    match v {
        Value::Array(l) => format!("[{}]", l.iter().map(json_python).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("{}: {}", Value::String(k.clone()), json_python(v))).collect::<Vec<_>>().join(", ")),
        autre => autre.to_string(),
    }
}

pub static CONSIGNE: LazyLock<String> = LazyLock::new(|| {
    let analyses: Vec<String> = ORDRE.iter().map(|n| format!("- {n} : {}", sens(n))).collect();
    let exemples: Vec<String> = EXEMPLES.iter().map(|(q, (noms, condition, analyse, par, ordre))| {
        let fiche = json!({"noms": noms, "condition": condition, "analyse": analyse, "par": par, "ordre": ordre});
        format!("Question : {q}\nFiche : {}", json_python(&fiche))
    }).collect();
    format!(
        "Tu traduis la question d'un commercial en une fiche JSON. Tu ne réponds jamais à la question.\n\n\
         Champs :\n\
         - noms : clients, villes, produits, familles de produits, groupements ou commerciaux cités, recopiés mot pour mot. Pas les périodes, ni les personnes par leur fonction (patron, chef), \
         ni les mots généraux (client, produit, gamme, commande, colis).\n\
         - condition : ce qui restreint le résultat et qui n'est ni un nom, ni une période, ni un nombre de résultats : seuil de montant, exclusion \
         (sauf, sans, hors), jour de la semaine, combinaison (achète ceci mais pas cela). Recopie les mots. Vide s'il n'y en a pas.\n\
         - analyse : l'analyse qui répond à la question.\n\
         - par : client, produit, famille, ville, groupement ou commercial, si la question demande un détail par l'un d'eux. Sinon vide.\n\
         - ordre : « moins » si la question cherche les plus faibles, sinon vide.\n\n\
         Données disponibles : ventes, commandes, livraisons, factures, remises, marges, fiches des clients et des prospects (interlocuteurs, étape, \
         montant de l'offre, groupement, commercial, concurrents), factures non réglées, visites, objectifs, opérations commerciales, \
         catalogue des produits (description, caractéristiques, prix tarif, prix plancher, arguments de vente). \
         La marge est le prix de vente moins le coût d'achat : les autres frais n'y sont pas. \
         Rien sur les stocks, les commissions, les prix des concurrents ni l'avenir : dans ces cas, analyse = aucune.\n\n\
         Analyses :\n{}\n\nExemples :\n{}",
        analyses.join("\n"), exemples.join("\n"))
});

/// Format imposé à la fiche, en schéma JSON : la grammaire du modèle en est tirée.
pub static FORMAT: LazyLock<Value> = LazyLock::new(|| json!({
    "type": "object", "additionalProperties": false, "required": ["noms", "condition", "analyse", "par", "ordre"],
    "properties": {
        "noms": {"type": "array", "maxItems": 5, "items": {"type": "string", "maxLength": 60}},
        "condition": {"type": "string", "maxLength": 80},
        "analyse": {"enum": ORDRE.as_slice()},
        "par": {"enum": ["", "client", "produit", "famille", "ville", "groupement", "commercial"]},
        "ordre": {"enum": ["", "moins"]},
    },
}));

/// Mise en forme du modèle (Ministral 3), relevée sur llama-server : voir `reference/modele`.
pub fn prompt(question: &str) -> String {
    let question: String = question.chars().take(500).collect();
    format!("[SYSTEM_PROMPT]{}[/SYSTEM_PROMPT][INST]Question : {question}\nFiche :[/INST]", *CONSIGNE)
}

/// Début commun à tous les prompts : sa lecture est gardée sur disque.
pub fn debut_prompt() -> String {
    format!("[SYSTEM_PROMPT]{}[/SYSTEM_PROMPT][INST]Question :", *CONSIGNE)
}

/// La fiche rendue est-elle complète et l'analyse connue ? Sinon, la raison.
pub fn verifier(fiche: &Value) -> Result<(), String> {
    let champs = ["noms", "condition", "analyse", "par", "ordre"];
    let o = fiche.as_object().ok_or_else(|| format!("Fiche inattendue : {fiche}"))?;
    if o.len() != champs.len() || !champs.iter().all(|c| o.contains_key(*c))
        || !o["analyse"].as_str().is_some_and(|a| ORDRE.contains(&a))
    {
        return Err(format!("Fiche inattendue : {fiche}"));
    }
    Ok(())
}
