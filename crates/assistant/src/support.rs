//! Plan du support de visite, réglé d'une phrase du commercial : « il est pressé, juste les nouveautés et le beurre ».
//!
//! Le modèle ne voit aucune donnée du client : il reçoit la phrase, et rend une fiche faite de choix fermés
//! (quels genres de diapositives montrer, retirer, mettre en premier) et des produits cités, recopiés.
//! Il n'écrit rien sur les diapositives. Rust contrôle la fiche, l'applique au plan, et le commercial confirme.
//! Dans le doute (demande hors sujet, contradictoire, ou qui ne change rien), Shonin demande au lieu de deviner.

use std::sync::LazyLock;

use serde_json::{Value, json};

use crate::comprehension::mots;
use crate::traduction::json_python;

/// Genres de diapositives, tels que le modèle les nomme, avec le genre du plan (`calculs::support::genre`) et leur sens.
pub const GENRES: [(&str, &str, &str); 6] = [
    ("produits_habituels", "habituels", "ce que le client commande d'habitude, et ce qu'il doit recommander (commander de nouveau, réassort)"),
    ("produits_a_proposer", "proposition", "les produits qu'il n'achète pas encore et qu'on lui propose, avec leurs arguments (nouveautés, découvertes). Pas ce qu'il recommande"),
    ("conditions", "conditions", "remises, gratuités (12+1), paliers de quantité ou de montant"),
    ("operations", "operations", "promotions et opérations commerciales en cours"),
    ("resume", "recapitulatif", "la diapositive qui récapitule ce qui est proposé, pour conclure"),
    ("achats_12_mois", "achats", "le graphique de ses commandes des 12 derniers mois, masqué d'habitude"),
];

fn noms_modele() -> Vec<&'static str> {
    GENRES.iter().map(|g| g.0).collect()
}

fn genre_du_plan(nom: &str) -> Option<&'static str> {
    GENRES.iter().find(|g| g.0 == nom).map(|g| g.1)
}

/// Phrase, puis fiche attendue : (demande, seulement, retirer, montrer, en_premier, produits, produits_retires).
type Exemple = (&'static str, (&'static str, &'static [&'static str], &'static [&'static str], &'static [&'static str], &'static str,
                               &'static [&'static str], &'static [&'static str]));

const EXEMPLES: [Exemple; 10] = [
    ("Enlève les conditions, il les connaît par cœur", ("plan", &[], &["conditions"], &[], "", &[], &[])),
    ("Il est pressé : juste les nouveautés", ("plan", &["produits_a_proposer"], &[], &[], "", &[], &[])),
    ("Commence par les promos du moment", ("plan", &[], &[], &[], "operations", &[], &[])),
    ("Ajoute le graphique de ses achats, il voudra voir ses chiffres", ("plan", &[], &[], &["achats_12_mois"], "", &[], &[])),
    ("Mets en avant le café en grains", ("plan", &[], &[], &[], "produits_a_proposer", &["café en grains"], &[])),
    ("Seulement la farine et les conditions", ("plan", &["produits_a_proposer", "conditions"], &[], &[], "", &["farine"], &[])),
    ("Pas de récap à la fin et pas ses produits habituels", ("plan", &[], &["resume", "produits_habituels"], &[], "", &[], &[])),
    ("Ne lui propose pas la limonade, il en a déjà", ("plan", &[], &[], &[], "", &[], &["limonade"])),
    ("Écris-lui un petit mot d'accueil sympa", ("autre", &[], &[], &[], "", &[], &[])),
    ("Fais-lui une remise de 10 % sur l'huile", ("autre", &[], &[], &[], "", &[], &[])),
];

pub static CONSIGNE: LazyLock<String> = LazyLock::new(|| {
    let genres: Vec<String> = GENRES.iter().map(|(n, _, sens)| format!("- {n} : {sens}")).collect();
    let exemples: Vec<String> = EXEMPLES.iter().map(|(phrase, (d, s, r, m, p, pr, prr))| {
        let fiche = json!({"demande": d, "seulement": s, "retirer": r, "montrer": m, "en_premier": p, "produits": pr, "produits_retires": prr});
        format!("Demande : {phrase}\nFiche : {}", json_python(&fiche))
    }).collect();
    format!(
        "Un commercial prépare la présentation qu'il montrera à un client. Tu traduis sa demande en une fiche JSON \
         qui choisit les diapositives. Tu ne réponds jamais à la demande et tu n'écris aucun texte pour les diapositives.\n\n\
         Diapositives :\n{}\n\n\
         Champs :\n\
         - demande : « plan » si la demande choisit, retire, ajoute ou ordonne des diapositives ; « autre » pour tout le reste \
         (écrire un texte, changer un prix ou une remise, un chiffre, une question sans rapport).\n\
         - seulement : les diapositives à montrer, si le commercial ne veut QUE celles-là (juste, seulement, uniquement, rien que). Sinon vide.\n\
         - retirer : seulement les diapositives qu'il demande d'enlever (enlève, retire, sans, pas de). Rien d'autre.\n\
         - montrer : les diapositives à ajouter ou à remettre (ajoute, remets, rajoute, montre aussi). achats_12_mois est masquée d'habitude.\n\
         - en_premier : la diapositive à montrer tout de suite après la couverture, s'il le demande. Sinon vide.\n\
         - produits : les produits cités à montrer ou à mettre en avant, recopiés mot pour mot, sans article, dans l'ordre cité. Sinon vide.\n\
         - produits_retires : les produits cités à ne pas proposer, recopiés mot pour mot, sans article. Sinon vide.\n\n\
         Exemples :\n{}",
        genres.join("\n"), exemples.join("\n"))
});

/// Format imposé à la fiche : la grammaire du modèle en est tirée.
pub static FORMAT: LazyLock<Value> = LazyLock::new(|| {
    let genres = noms_modele();
    let liste = json!({"type": "array", "maxItems": 6, "items": {"enum": genres}});
    let mut premier = vec![""];
    premier.extend(noms_modele());
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["demande", "seulement", "retirer", "montrer", "en_premier", "produits", "produits_retires"],
        "properties": {
            "demande": {"enum": ["plan", "autre"]},
            "seulement": liste, "retirer": liste, "montrer": liste,
            "en_premier": {"enum": premier},
            "produits": {"type": "array", "maxItems": 3, "items": {"type": "string", "maxLength": 60}},
            "produits_retires": {"type": "array", "maxItems": 3, "items": {"type": "string", "maxLength": 60}},
        },
    })
});

/// Mise en forme du modèle (Ministral 3), comme `traduction::prompt`.
pub fn prompt(demande: &str) -> String {
    let demande: String = demande.chars().take(300).collect();
    format!("[SYSTEM_PROMPT]{}[/SYSTEM_PROMPT][INST]Demande : {demande}\nFiche :[/INST]", *CONSIGNE)
}

/// Début commun à tous les prompts : sa lecture est gardée sur disque.
pub fn debut_prompt() -> String {
    format!("[SYSTEM_PROMPT]{}[/SYSTEM_PROMPT][INST]Demande :", *CONSIGNE)
}

/// La fiche est-elle complète, avec des valeurs connues ? Sinon, la raison.
pub fn verifier(fiche: &Value) -> Result<(), String> {
    let o = fiche.as_object().ok_or_else(|| format!("Fiche inattendue : {fiche}"))?;
    let connu = |v: &Value| v.as_str().is_some_and(|s| genre_du_plan(s).is_some());
    let liste = |c: &str| o.get(c).and_then(Value::as_array).is_some_and(|l| l.iter().all(connu));
    let textes = |c: &str| o.get(c).and_then(Value::as_array).is_some_and(|l| l.iter().all(Value::is_string));
    let ok = o.len() == 7
        && matches!(o.get("demande").and_then(Value::as_str), Some("plan" | "autre"))
        && ["seulement", "retirer", "montrer"].iter().all(|c| liste(c))
        && o.get("en_premier").is_some_and(|v| v == "" || connu(v))
        && textes("produits") && textes("produits_retires");
    if ok { Ok(()) } else { Err(format!("Fiche inattendue : {fiche}")) }
}

/// Ce que Shonin propose au commercial, à confirmer : le nouveau plan, ce qui change, et ce qui n'a pas pu être fait.
#[derive(Debug, PartialEq)]
pub struct Proposition {
    /// Chaque diapositive, dans l'ordre, et si elle est montrée.
    pub choix: Vec<(String, bool)>,
    pub changements: Vec<String>,
    pub remarques: Vec<String>,
}

/// Mots d'un nom de produit, sans les petits mots.
fn mots_utiles(texte: &str) -> Vec<String> {
    const PETITS: [&str; 12] = ["l", "le", "la", "les", "un", "une", "des", "du", "de", "d", "en", "a"];
    mots(texte).into_iter().filter(|m| !PETITS.contains(&m.as_str())).collect()
}

/// Le produit cité désigne-t-il ce titre ? Tous ses mots utiles s'y trouvent (au singulier, sans accent).
fn designe(cite: &str, titre: &str) -> bool {
    let c = mots_utiles(cite);
    let t = mots_utiles(titre);
    !c.is_empty() && c.iter().all(|m| t.contains(m))
}

/// Mots qui désignent chaque genre de diapositive dans la phrase du commercial (début de mot, sans accent).
/// Les produits à proposer sont aussi désignés par les produits cités à montrer.
const MOTS_GENRES: [(&str, &[&str]); 6] = [
    ("habituels", &["habitu", "recommand", "reassort", "regulier"]),
    ("proposition", &["propos", "nouveau", "nouvel", "nouveaut", "decouv", "suggest"]),
    ("conditions", &["condition", "remise", "gratuit", "palier", "12 1", "13 12", "ristourne"]),
    ("operations", &["operation", "promo", "en ce moment", "du moment", "offre"]),
    ("recapitulatif", &["recap", "resum", "conclu", "synthes", "bilan"]),
    ("achats", &["achat", "commande", "graphique", "chiffre", "historique", "evolution", "courbe"]),
];
/// Mots de retrait : sans eux, le modèle ne retire rien.
const MOTS_RETRAIT: [&str; 16] = ["enleve", "enlever", "retire", "retirer", "sans", "pas", "vire", "supprime", "saute", "tomber", "sauf", "ni",
                                  "oublie", "zappe", "evite", "inutile"];
/// Mots de « seulement » : sans eux, le modèle ne cache pas le reste.
const MOTS_SEULEMENT: [&str; 8] = ["juste", "seulement", "uniquement", "que", "sauf", "essentiel", "court", "seul"];

/// La phrase parle-t-elle de ce genre de diapositive ?
fn parle_de(phrase: &str, genre: &str, produits_vises: bool) -> bool {
    let n = format!(" {} ", crate::texte::normaliser(phrase));
    let mots = MOTS_GENRES.iter().find(|g| g.0 == genre).map(|g| g.1).unwrap_or(&[]);
    mots.iter().any(|m| n.contains(&format!(" {m}"))) || (genre == "proposition" && produits_vises)
}

fn contient_mot(phrase: &str, mots: &[&str]) -> bool {
    let n = crate::texte::normaliser(phrase);
    n.split_whitespace().any(|m| mots.contains(&m))
}

/// Garde-fous, sans le modèle : la fiche ne touche qu'aux diapositives dont la phrase parle ; elle ne retire rien sans mot
/// de retrait, ne cache pas le reste sans « juste » ou « seulement ». Et si la phrase parle d'une diapositive que la fiche
/// ne traite pas, c'est que le modèle n'a pas tout compris : Shonin demande.
pub fn garde_fous(demande: &str, plan: &[Value], fiche: &Value) -> Result<Value, String> {
    let mut f = fiche.clone();
    if f["demande"] != "plan" {
        return Ok(f);
    }
    let cites: Vec<String> = f["produits"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
    let vises = cites.iter().any(|c| plan.iter().any(|d| d["genre"] == "proposition" && designe(c, d["titre"].as_str().unwrap_or_default())));
    let garder = |v: &Value| v.as_str().and_then(genre_du_plan).is_some_and(|g| parle_de(demande, g, vises));
    for champ in ["seulement", "retirer", "montrer"] {
        let permis = match champ {
            "retirer" => contient_mot(demande, &MOTS_RETRAIT),
            "seulement" => contient_mot(demande, &MOTS_SEULEMENT) || crate::texte::normaliser(demande).contains("rien que"),
            _ => true,
        };
        let gardes: Vec<Value> = if permis { f[champ].as_array().into_iter().flatten().filter(|v| garder(v)).cloned().collect() } else { vec![] };
        f[champ] = Value::Array(gardes);
    }
    if !f["en_premier"].as_str().is_some_and(|p| p.is_empty()) && !garder(&f["en_premier"]) {
        f["en_premier"] = Value::String(String::new());
    }
    // Ce dont la phrase parle doit être traité par la fiche.
    let traites: Vec<&str> = ["seulement", "retirer", "montrer"].iter()
        .flat_map(|c| f[*c].as_array().cloned().unwrap_or_default())
        .chain(std::iter::once(f["en_premier"].clone()))
        .filter_map(|v| v.as_str().and_then(genre_du_plan)).collect();
    let produits_traites = !cites.is_empty() || f["produits_retires"].as_array().is_some_and(|l| !l.is_empty());
    for (g, _) in MOTS_GENRES {
        let parle = parle_de(demande, g, false);
        if parle && !traites.contains(&g) && !(g == "proposition" && produits_traites) && plan.iter().any(|d| d["genre"] == g) {
            return Err(format!("Je n'ai pas compris ce qu'il faut faire des {} : pouvez-vous reformuler ? \
                                Par exemple « ajoute les {} », « enlève les {} » ou « commence par les {} ».", libelle(g), libelle(g), libelle(g),
                                libelle(g)));
        }
    }
    Ok(f)
}

/// Applique une fiche contrôlée au plan actuel (`calculs::support::plan`). `Err` : ce qu'il faut dire au commercial,
/// sans rien changer (demande hors sujet, contradictoire, ou qui ne change rien).
pub fn appliquer(plan: &[Value], fiche: &Value, demande: &str) -> Result<Proposition, String> {
    verifier(fiche)?;
    let fiche = &garde_fous(demande, plan, fiche)?;
    if fiche["demande"] == "autre" {
        return Err("Je peux seulement choisir et ordonner les diapositives du support : pas écrire de texte, ni changer un prix, \
                    une remise ou un chiffre. Dites par exemple « enlève les conditions » ou « juste les nouveautés ».".into());
    }
    let genres = |champ: &str| -> Vec<&'static str> {
        fiche[champ].as_array().into_iter().flatten().filter_map(|v| v.as_str().and_then(genre_du_plan)).collect()
    };
    let (seulement, retirer, montrer) = (genres("seulement"), genres("retirer"), genres("montrer"));
    let premier = fiche["en_premier"].as_str().and_then(genre_du_plan);
    let gardes: Vec<&str> = seulement.iter().chain(&montrer).copied().chain(premier).collect();
    if let Some(g) = retirer.iter().find(|g| gardes.contains(g)) {
        return Err(format!("La demande retire et garde à la fois « {} » : pouvez-vous préciser ?", libelle(g)));
    }

    let titre = |d: &Value| d["titre"].as_str().unwrap_or_default().to_string();
    let genre = |d: &Value| d["genre"].as_str().unwrap_or_default().to_string();
    let mut lignes: Vec<(String, String, String, bool)> = plan.iter()
        .map(|d| (d["id"].as_str().unwrap_or_default().to_string(), genre(d), titre(d), d["montree"].as_bool().unwrap_or(true))).collect();
    let mut remarques = Vec::new();
    let presents = |g: &str| lignes.iter().any(|l| l.1 == g);
    for g in seulement.iter().chain(&retirer).chain(&montrer).chain(premier.as_ref()) {
        if !presents(g) {
            let r = format!("Ce support n'a pas de diapositive « {} ».", libelle(g));
            if !remarques.contains(&r) {
                remarques.push(r);
            }
        }
    }

    // Produits cités : rapprochés des produits à proposer. Ceux qui ne correspondent à rien sont signalés.
    let cites: Vec<String> = fiche["produits"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
    let mut vises: Vec<String> = Vec::new();
    for c in &cites {
        let trouves: Vec<String> = lignes.iter().filter(|l| l.1 == "proposition" && designe(c, &l.2)).map(|l| l.0.clone()).collect();
        if trouves.is_empty() {
            remarques.push(format!("Pas de diapositive pour « {c} » parmi les produits à proposer."));
        }
        vises.extend(trouves);
    }

    let retires_cites: Vec<String> = fiche["produits_retires"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
    let mut retires: Vec<String> = Vec::new();
    for c in &retires_cites {
        let trouves: Vec<String> = lignes.iter().filter(|l| l.1 == "proposition" && designe(c, &l.2)).map(|l| l.0.clone()).collect();
        if trouves.is_empty() {
            remarques.push(format!("Pas de diapositive pour « {c} » parmi les produits à proposer."));
        }
        if let Some(t) = trouves.iter().find(|t| vises.contains(t)) {
            let nom = lignes.iter().find(|l| &l.0 == t).map(|l| l.2.clone()).unwrap_or_default();
            return Err(format!("La demande retire et garde à la fois « {nom} » : pouvez-vous préciser ?"));
        }
        retires.extend(trouves);
    }

    let avant: Vec<(String, bool)> = lignes.iter().map(|l| (l.0.clone(), l.3)).collect();
    for l in lignes.iter_mut().filter(|l| l.1 != "couverture") {
        let g = l.1.as_str();
        if !seulement.is_empty() && g != "ajoutee" {
            l.3 = seulement.contains(&g);
        }
        if retirer.contains(&g) {
            l.3 = false;
        }
        if montrer.contains(&g) || premier == Some(g) {
            l.3 = true;
        }
        if g == "proposition" && !vises.is_empty() {
            // Un produit cité est montré ; les autres sont retirés seulement si le commercial ne veut « que » ceux-là.
            if vises.contains(&l.0) {
                l.3 = true;
            } else if !seulement.is_empty() {
                l.3 = false;
            }
        }
        if retires.contains(&l.0) {
            l.3 = false;
        }
    }
    // Ordre : la couverture, puis ce qui est demandé en premier, puis le reste dans l'ordre actuel (tri stable).
    lignes.sort_by_key(|l| if l.1 == "couverture" { 0 } else if Some(l.1.as_str()) == premier { 1 } else { 2 });
    // Produits cités en tête des produits à proposer, même sans « en premier ».
    if !vises.is_empty() {
        let positions: Vec<usize> = lignes.iter().enumerate().filter(|(_, l)| l.1 == "proposition").map(|(i, _)| i).collect();
        let mut props: Vec<(String, String, String, bool)> = positions.iter().map(|&i| lignes[i].clone()).collect();
        // Dans l'ordre où le commercial les a cités, puis les autres dans l'ordre actuel.
        props.sort_by_key(|l| vises.iter().position(|v| *v == l.0).unwrap_or(usize::MAX));
        for (&i, l) in positions.iter().zip(props) {
            lignes[i] = l;
        }
    }

    let choix: Vec<(String, bool)> = lignes.iter().map(|l| (l.0.clone(), l.3)).collect();
    let mut changements = Vec::new();
    for l in &lignes {
        if let Some((_, avant_montree)) = avant.iter().find(|a| a.0 == l.0) {
            if *avant_montree && !l.3 {
                changements.push(format!("Retirée : {}", l.2));
            } else if !avant_montree && l.3 {
                changements.push(format!("Montrée : {}", l.2));
            }
        }
    }
    let ordre_avant: Vec<&String> = avant.iter().filter(|a| choix.iter().any(|c| c.0 == *a.0 && c.1)).map(|a| &a.0).collect();
    let ordre_apres: Vec<&String> = choix.iter().filter(|c| c.1).map(|c| &c.0).collect();
    if ordre_avant != ordre_apres {
        if let Some(l) = lignes.iter().find(|l| l.3 && l.1 != "couverture") {
            changements.push(format!("En premier après la couverture : {}", l.2));
        }
    }
    if changements.is_empty() {
        return Err(if remarques.is_empty() {
            "Cette demande ne change rien au plan. Dites par exemple « enlève les conditions » ou « commence par les promos ».".into()
        } else {
            format!("{} Rien n'a été changé.", remarques.join(" "))
        });
    }
    Ok(Proposition { choix, changements, remarques })
}

/// Nom d'un genre de diapositive pour le commercial.
fn libelle(genre: &str) -> &'static str {
    match genre {
        "habituels" => "produits habituels",
        "proposition" => "produits à proposer",
        "conditions" => "conditions",
        "operations" => "opérations en cours",
        "recapitulatif" => "récapitulatif",
        "achats" => "commandes sur 12 mois",
        _ => "diapositive",
    }
}

/// Le plan d'un support type, pour les tests et l'évaluation : celui de la Boulangerie des Halles, avec une diapositive d'opérations.
pub fn plan_type() -> Vec<Value> {
    [("couverture", "couverture", "Couverture : Boulangerie des Halles", true), ("habituels", "habituels", "Vos produits habituels", true),
     ("proposition0", "proposition", "À proposer : Huile d'olive 5 L", true), ("proposition1", "proposition", "À proposer : Sucre en poudre 10 kg", true),
     ("proposition2", "proposition", "À proposer : Pâte feuilletée x20", true), ("conditions", "conditions", "Vos conditions", true),
     ("operations", "operations", "En ce moment", true), ("recapitulatif", "recapitulatif", "Pour résumer", true),
     ("achats", "achats", "Vos commandes sur 12 mois (si le client le demande)", false)]
        .iter().map(|(id, g, t, m)| json!({"id": id, "genre": g, "titre": t, "montree": m})).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::plan_type;

    fn fiche(d: &str, s: &[&str], r: &[&str], m: &[&str], p: &str, pr: &[&str]) -> Value {
        json!({"demande": d, "seulement": s, "retirer": r, "montrer": m, "en_premier": p, "produits": pr, "produits_retires": []})
    }

    fn montrees(p: &Proposition) -> Vec<&str> {
        p.choix.iter().filter(|c| c.1).map(|c| c.0.as_str()).collect()
    }

    #[test]
    fn le_format_et_la_consigne_tiennent() {
        for (_, (d, s, r, m, p, pr, prr)) in EXEMPLES {
            let mut f = fiche(d, s, r, m, p, pr);
            f["produits_retires"] = json!(prr);
            verifier(&f).unwrap();
        }
        assert!(CONSIGNE.contains("produits_a_proposer"));
        assert!(verifier(&json!({"demande": "plan"})).is_err());
        assert!(verifier(&fiche("plan", &["inconnu"], &[], &[], "", &[])).is_err());
    }

    #[test]
    fn retirer_seulement_et_ordre() {
        let p = appliquer(&plan_type(), &fiche("plan", &[], &["conditions"], &[], "", &[]), "Enlève les conditions").unwrap();
        assert_eq!(montrees(&p), ["couverture", "habituels", "proposition0", "proposition1", "proposition2", "operations", "recapitulatif"]);
        assert_eq!(p.changements, ["Retirée : Vos conditions"]);

        let p = appliquer(&plan_type(), &fiche("plan", &["produits_a_proposer"], &[], &[], "", &[]), "Juste les nouveautés").unwrap();
        assert_eq!(montrees(&p), ["couverture", "proposition0", "proposition1", "proposition2"]);

        let p = appliquer(&plan_type(), &fiche("plan", &[], &[], &["achats_12_mois"], "operations", &[]), "Commence par les promos et ajoute ses achats").unwrap();
        assert_eq!(montrees(&p), ["couverture", "operations", "habituels", "proposition0", "proposition1", "proposition2", "conditions",
                                  "recapitulatif", "achats"]);
        assert!(p.changements.contains(&"En premier après la couverture : En ce moment".to_string()));
    }

    #[test]
    fn produits_cites() {
        // « Juste la pâte feuilletée et les conditions » : les autres produits sont retirés.
        let p = appliquer(&plan_type(), &fiche("plan", &["produits_a_proposer", "conditions"], &[], &[], "", &["pâtes feuilletées"]),
                          "Juste la pâte feuilletée et les conditions").unwrap();
        assert_eq!(montrees(&p), ["couverture", "proposition2", "conditions"]);
        // « Mets en avant le sucre » : il passe en premier, les autres restent.
        let p = appliquer(&plan_type(), &fiche("plan", &[], &[], &[], "produits_a_proposer", &["sucre"]), "Mets en avant le sucre").unwrap();
        assert_eq!(montrees(&p), ["couverture", "proposition1", "proposition0", "proposition2", "habituels", "conditions", "operations",
                                  "recapitulatif"]);
        // « Commence par le sucre puis l'huile » : l'ordre cité.
        let p = appliquer(&plan_type(), &fiche("plan", &[], &[], &[], "produits_a_proposer", &["sucre", "huile"]), "Commence par le sucre puis l'huile").unwrap();
        assert_eq!(&montrees(&p)[..4], ["couverture", "proposition1", "proposition0", "proposition2"]);
        // « Pas le sucre » : seul le sucre est retiré.
        let mut f = fiche("plan", &[], &[], &[], "", &[]);
        f["produits_retires"] = json!(["sucre"]);
        let p = appliquer(&plan_type(), &f, "Pas le sucre").unwrap();
        assert_eq!(montrees(&p), ["couverture", "habituels", "proposition0", "proposition2", "conditions", "operations", "recapitulatif"]);
        // Un produit qui n'a pas de diapositive est signalé, jamais inventé.
        let p = appliquer(&plan_type(), &fiche("plan", &[], &["resume"], &[], "", &["beurre"]), "Sans le récap, montre le beurre").unwrap();
        assert_eq!(p.remarques, ["Pas de diapositive pour « beurre » parmi les produits à proposer."]);
    }

    #[test]
    fn dans_le_doute_on_demande() {
        assert!(appliquer(&plan_type(), &fiche("autre", &[], &[], &[], "", &[]), "Quel temps fait-il ?").unwrap_err().starts_with("Je peux seulement"));
        assert!(appliquer(&plan_type(), &fiche("plan", &[], &["conditions"], &["conditions"], "", &[]), "Pas de conditions, remets les conditions").unwrap_err().contains("préciser"));
        assert!(appliquer(&plan_type(), &fiche("plan", &[], &[], &[], "", &[]), "Il est pressé").unwrap_err().contains("ne change rien"));
        assert!(appliquer(&plan_type(), &fiche("plan", &[], &[], &[], "", &["beurre"]), "Montre le beurre").unwrap_err().contains("Rien n'a été changé"));
    }

    #[test]
    fn garde_fous_sans_le_modele() {
        // Le modèle retire de lui-même ce dont la phrase ne parle pas : ignoré.
        let mut f = fiche("plan", &[], &["produits_habituels", "produits_a_proposer"], &[], "", &[]);
        f["produits_retires"] = json!(["huile", "sucre"]);
        let p = appliquer(&plan_type(), &f, "Enlève l'huile et le sucre").unwrap();
        assert_eq!(montrees(&p), ["couverture", "habituels", "proposition2", "conditions", "operations", "recapitulatif"]);
        // « Remets » n'est pas un mot de retrait.
        assert!(appliquer(&plan_type(), &fiche("plan", &[], &["resume"], &[], "", &[]), "Remets le récap").is_err());
        // Pas de « seulement » sans « juste » ou « seulement ».
        assert!(appliquer(&plan_type(), &fiche("plan", &["produits_a_proposer"], &[], &[], "", &[]), "Il est pressé").is_err());
        // La phrase parle des habituels, la fiche des propositions : Shonin demande.
        let e = appliquer(&plan_type(), &fiche("plan", &["produits_a_proposer"], &[], &[], "", &[]),
                          "Montre seulement ce qu'il doit recommander").unwrap_err();
        assert!(e.contains("reformuler"), "{e}");
    }
}
