//! Conditions commerciales (`conditions.py` de la maquette) : remise sur quantité, remise sur montant, unités gratuites (12+1).
//!
//! Une condition vaut pour un client, pour les clients d'un groupement, ou pour tous. Elle porte sur des familles ou des produits,
//! sinon sur toute la gamme. Le seuil se compte sur une commande : les produits du périmètre s'y cumulent.
//!
//! Rien n'est appliqué aux ventes. L'application compare seulement les commandes passées au seuil, pour dire au commercial
//! si le client l'atteint, s'en approche, ou en est loin.

use std::collections::BTreeMap;

use base::{Base, ToSql, euros, jour, nb, taux};
use chrono::NaiveDate;
use serde_json::Value;

use crate::R;
use crate::analyses::{date_de, douze_mois, infos_client, sans_markdown, texte_de};
use crate::catalogue::prix;

/// Commande habituelle d'au moins 60 % du seuil : le palier est à portée.
pub const PROCHE: f64 = 0.6;
/// Seuil atteint dans au moins la moitié des commandes : le client en profite déjà.
pub const SOUVENT: f64 = 0.5;

#[derive(Debug, Clone)]
pub struct Condition {
    pub id: i64,
    pub libelle: String,
    pub client: Option<String>,
    pub groupement: Option<String>,
    pub familles: Vec<String>,
    pub produits: Vec<String>,
    /// quantite, montant ou gratuite.
    pub genre: String,
    pub seuil: f64,
    pub remise: f64,
    pub offerts: f64,
    pub debut: Option<NaiveDate>,
    pub fin: Option<NaiveDate>,
    pub remarque: Option<String>,
}

fn texte_ou_rien(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(String::from)
}

fn liste_de(v: &Value) -> Vec<String> {
    v.as_array().map_or(vec![], |l| l.iter().map(texte_de).collect())
}

/// Toutes les conditions : tous les clients d'abord, puis groupements, puis clients.
pub fn liste(base: &Base) -> R<Vec<Condition>> {
    let t = base.requete("SELECT id, libelle, client, groupement, familles, produits, genre, seuil, remise, offerts, debut, fin, remarque
                          FROM conditions ORDER BY client IS NOT NULL, groupement IS NOT NULL, groupement, client, libelle, id", &[])?;
    Ok(t.lignes.iter().map(|l| Condition {
        id: l[0].as_i64().unwrap_or(0), libelle: texte_de(&l[1]), client: texte_ou_rien(&l[2]), groupement: texte_ou_rien(&l[3]),
        familles: liste_de(&l[4]), produits: liste_de(&l[5]), genre: texte_de(&l[6]), seuil: l[7].as_f64().unwrap_or(0.0),
        remise: l[8].as_f64().unwrap_or(0.0), offerts: l[9].as_f64().unwrap_or(0.0), debut: date_de(&l[10]), fin: date_de(&l[11]),
        remarque: texte_ou_rien(&l[12]),
    }).collect())
}

pub fn etat(c: &Condition, aujourdhui: NaiveDate) -> &'static str {
    if c.fin.is_some_and(|f| f < aujourdhui) {
        "Terminée"
    } else if c.debut.is_some_and(|d| d > aujourdhui) {
        "À venir"
    } else {
        "En cours"
    }
}

/// Conditions du client, de son groupement et de tous les clients, en cours ou à venir.
pub fn applicables(base: &Base, client: &str, aujourdhui: NaiveDate) -> R<Vec<Condition>> {
    let groupement = texte_ou_rien(&infos_client(base, client)?["groupement"]);
    Ok(liste(base)?.into_iter().filter(|c| etat(c, aujourdhui) != "Terminée" && (c.client.as_deref() == Some(client)
        || (c.groupement.is_some() && c.groupement == groupement) || (c.client.is_none() && c.groupement.is_none()))).collect())
}

// --- Textes -------------------------------------------------------------------------------

/// 1 000 ; 12,5 : sans zéros inutiles.
pub fn nombre(x: f64) -> String {
    let texte = format!("{:.2}", x.abs());
    let (entier, decimales) = texte.split_once('.').unwrap();
    let chiffres: Vec<char> = entier.chars().collect();
    let mut groupes: Vec<String> = chiffres.rchunks(3).map(|g| g.iter().collect()).collect();
    groupes.reverse();
    let decimales = decimales.trim_end_matches('0');
    let signe = if x < 0.0 && texte != "0.00" { "-" } else { "" };
    format!("{signe}{}{}", groupes.join("\u{202f}"), if decimales.is_empty() { String::new() } else { format!(",{decimales}") })
}

pub fn quantite(x: f64) -> String {
    format!("{} unité{}", nombre(x), if x >= 2.0 { "s" } else { "" })
}

/// En %, au seuil : 12+1 vaut 1 / 13 = 7,7 % de remise.
pub fn remise_equivalente(c: &Condition) -> f64 {
    if c.genre == "gratuite" { c.offerts / (c.seuil + c.offerts) * 100.0 } else { c.remise }
}

pub fn avantage(c: &Condition) -> String {
    if c.genre == "gratuite" {
        return format!("{} offert{} pour {} achetés ({}+{}, soit {} de remise)", nombre(c.offerts), if c.offerts >= 2.0 { "s" } else { "" },
                       nombre(c.seuil), nombre(c.seuil), nombre(c.offerts), taux(remise_equivalente(c)));
    }
    let seuil = if c.genre == "montant" { format!("{} HT", euros(c.seuil)) } else { quantite(c.seuil) };
    format!("{}\u{a0}% de remise dès {seuil} par commande", nombre(c.remise))
}

pub fn perimetre(c: &Condition) -> String {
    let morceaux: Vec<String> = c.familles.iter().map(|x| format!("famille {x}")).chain(c.produits.iter().cloned()).collect();
    if morceaux.is_empty() { "toute la gamme".into() } else { morceaux.join(", ") }
}

pub fn pour_qui(c: &Condition) -> String {
    match (&c.client, &c.groupement) {
        (Some(x), _) => format!("client {x}"),
        (None, Some(g)) => format!("groupement {g}"),
        _ => "tous les clients".into(),
    }
}

pub fn validite(c: &Condition) -> String {
    match (c.debut, c.fin) {
        (Some(d), Some(f)) => format!("du {} au {}", jour(d), jour(f)),
        (None, Some(f)) => format!("jusqu'au {}", jour(f)),
        (Some(d), None) => format!("à partir du {}", jour(d)),
        (None, None) => "sans limite de date".into(),
    }
}

/// Pour une colonne de tableau : « 12+1 », « −4 % dès 10 u. », « −3 % dès 600 € ».
pub fn court(c: &Condition) -> String {
    if c.genre == "gratuite" {
        return format!("{}+{}", nombre(c.seuil), nombre(c.offerts));
    }
    let seuil = if c.genre == "montant" { euros(c.seuil) } else { format!("{} u.", nombre(c.seuil)) };
    format!("\u{2212}{} % dès {seuil}", nombre(c.remise))
}

/// Une ligne qui dit tout : nom, avantage, périmètre, pour qui, dates.
pub fn texte(c: &Condition) -> String {
    format!("**{}** : {}, sur {} ({}, {}){}", sans_markdown(&c.libelle), avantage(c), sans_markdown(&perimetre(c)), sans_markdown(&pour_qui(c)),
            validite(c), c.remarque.as_deref().map_or(String::new(), |r| format!(". {}", sans_markdown(r))))
}

// --- Calculs ------------------------------------------------------------------------------

/// Condition SQL des lignes du périmètre.
fn vise(c: &Condition) -> (String, Vec<Box<dyn ToSql>>) {
    let mut morceaux = Vec::new();
    let mut valeurs: Vec<Box<dyn ToSql>> = Vec::new();
    for (colonne, choix) in [("famille", &c.familles), ("produit", &c.produits)] {
        if !choix.is_empty() {
            morceaux.push(format!("{colonne} IN ({})", vec!["?"; choix.len()].join(", ")));
            valeurs.extend(choix.iter().map(|x| Box::new(x.clone()) as Box<dyn ToSql>));
        }
    }
    (if morceaux.is_empty() { "true".into() } else { format!("({})", morceaux.join(" OR ")) }, valeurs)
}

/// Les commandes d'un client sur 12 mois, face au seuil d'une condition.
pub struct Bilan {
    /// Commandes qui contiennent le périmètre.
    pub commandes: usize,
    /// Médiane, en unités ou en euros, par commande.
    pub habituel: Option<f64>,
    /// Commandes au seuil ou au-dessus.
    pub atteintes: usize,
    /// Jamais, inconnu, souvent, proche, regrouper, loin.
    pub avis: &'static str,
    pub phrase: String,
    /// Ce qu'il faut proposer, quand le palier est à portée.
    pub levier: String,
}

fn mediane(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

pub fn bilan(base: &Base, client: &str, c: &Condition) -> R<Bilan> {
    let an = douze_mois(base)?;
    let (ou, valeurs) = vise(c);
    let mut v: Vec<Box<dyn ToSql>> = vec![Box::new(client.to_string()), Box::new(an.debut), Box::new(an.fin)];
    v.extend(valeurs);
    let t = base.requete(&format!("SELECT commande, sum(quantite)::DOUBLE AS q, count(quantite) = count(*) AS q_connue, sum(montant)::DOUBLE AS m
        FROM commandes WHERE client = ? AND date_vente BETWEEN ? AND ? AND montant > 0 AND {ou} GROUP BY commande"), &v)?;
    let rien = |commandes, avis, phrase: &str| Bilan { commandes, habituel: None, atteintes: 0, avis, phrase: phrase.into(), levier: String::new() };
    if t.est_vide() {
        return Ok(rien(0, "jamais", "Aucune commande de ce périmètre sur 12 mois : un argument pour une première commande."));
    }
    let lignes: Vec<(Option<f64>, bool, f64)> = t.lignes.iter().map(|l| (l[1].as_f64(), l[2].as_bool().unwrap_or(false), l[3].as_f64().unwrap_or(0.0)))
        .collect();
    let connues: Vec<(f64, f64)> = lignes.iter().filter(|(q, connue, _)| *connue && q.is_some_and(|q| q > 0.0)).map(|(q, _, m)| (q.unwrap(), *m)).collect();
    let prix_moyen = (!connues.is_empty()).then(|| {
        base::tableau::somme_exacte(connues.iter().map(|x| x.1)) / base::tableau::somme_exacte(connues.iter().map(|x| x.0))
    });
    let en_euros = c.genre == "montant";
    let n = lignes.len();
    if !en_euros && connues.len() < n {
        return Ok(rien(n, "inconnu", "Quantités absentes de certaines commandes : impossible de les comparer au seuil."));
    }
    let valeurs: Vec<f64> = lignes.iter().map(|(q, _, m)| if en_euros { *m } else { q.unwrap_or(f64::NAN) }).collect();
    let atteintes = valeurs.iter().filter(|x| **x >= c.seuil - 1e-9).count();
    let habituel = mediane(valeurs);
    let dire = |x: f64| if en_euros { euros(x) } else { quantite(x) };
    let commandes = format!("médiane de {} sur 12 mois", nb(n as i64, "commande"));
    let bilan = |avis, phrase: String, levier: String| Bilan { commandes: n, habituel: Some(habituel), atteintes, avis, phrase, levier };
    if atteintes as f64 / n as f64 >= SOUVENT {
        return Ok(bilan("souvent", format!("Seuil atteint dans {atteintes} de ses {} sur 12 mois : vérifiez que la condition figure bien sur ses factures.",
                                           nb(n as i64, "commande")), String::new()));
    }
    let manque = if en_euros { c.seuil - habituel } else { (c.seuil - habituel - 1e-9).ceil() };
    let (gain, cout) = if c.genre == "montant" {
        (Some(c.seuil * c.remise / 100.0), Some(manque))
    } else {
        match prix_moyen {
            None => (None, None),
            Some(p) => (Some(if c.genre == "gratuite" { c.offerts } else { c.seuil * c.remise / 100.0 } * p), Some(manque * p)),
        }
    };
    let obtenu = if c.genre == "gratuite" { nb(c.offerts as i64, "unité offerte") } else { format!("la remise de {}\u{a0}%", nombre(c.remise)) };
    let valeur = gain.filter(|g| *g != 0.0).map_or(String::new(), |g| format!(" (environ {} par commande)", euros(g)));
    let manque_dit = if en_euros { euros(manque) } else { quantite(manque) };
    if habituel >= PROCHE * c.seuil {
        let en_plus = if en_euros { euros(manque) } else {
            quantite(manque) + &cout.filter(|x| *x != 0.0).map_or(String::new(), |x| format!(" (environ {})", euros(x)))
        };
        return Ok(bilan("proche", format!("Commande habituelle : {} ({commandes}). Avec {en_plus} de plus, il obtient {obtenu}{valeur}.", dire(habituel)),
                        format!("{manque_dit} de plus par commande pour {obtenu}")));
    }
    if 2.0 * habituel >= c.seuil {
        return Ok(bilan("regrouper", format!("Commande habituelle : {} ({commandes}), pour un seuil de {}. En regroupant deux commandes, il l'atteint : \
                                              moins de livraisons, et {obtenu}{valeur}.", dire(habituel), dire(c.seuil)),
                        format!("regrouper deux commandes pour {obtenu}")));
    }
    Ok(bilan("loin", format!("Commande habituelle : {} ({commandes}), loin du seuil de {}.", dire(habituel), dire(c.seuil)), String::new()))
}

/// Produits du catalogue que la condition fait passer sous le prix plancher : (produit, prix net, plancher).
/// Prix tarif moins la remise de la condition (ou sa remise équivalente au seuil), sans les autres remises du client.
pub fn sous_plancher(base: &Base, c: &Condition) -> R<Vec<(String, f64, f64)>> {
    let (ou, v) = vise(c);
    let t = base.requete(&format!("SELECT produit, prix, plancher FROM catalogue WHERE prix > 0 AND plancher > 0 AND {ou} ORDER BY produit"), &v)?;
    let remise = remise_equivalente(c);
    Ok(t.lignes.iter().filter_map(|l| {
        let (p, plancher) = (l[1].as_f64()?, l[2].as_f64()?);
        let net = p * (1.0 - remise / 100.0);
        (net < plancher - 0.005).then(|| (texte_de(&l[0]), net, plancher))
    }).collect())
}

fn alerte_plancher(base: &Base, c: &Condition) -> R<Option<String>> {
    let bas = sous_plancher(base, c)?;
    if bas.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!("Sous le prix plancher : {}{}. À ne pas cumuler avec une autre remise sans contrepartie",
                    bas.iter().take(3).map(|(p, net, plancher)| format!("{} revient à {} pour un plancher de {}", sans_markdown(p), prix(*net), prix(*plancher)))
                        .collect::<Vec<_>>().join(", "), if bas.len() > 3 { "…" } else { "" })))
}

const ORDRE: [&str; 6] = ["proche", "regrouper", "souvent", "loin", "jamais", "inconnu"];

/// Bloc « Conditions commerciales » de la préparation de visite, et les points à aborder qu'on en tire.
/// `avec_commandes` faux (prospect) : les conditions sont des arguments à présenter, sans comparaison.
pub fn pour_la_visite(base: &Base, client: &str, avec_commandes: bool, aujourdhui: NaiveDate) -> R<(Option<String>, Vec<String>)> {
    let conditions = applicables(base, client, aujourdhui)?;
    if conditions.is_empty() {
        return Ok((None, vec![]));
    }
    if !avec_commandes {
        return Ok((Some(format!("**Conditions à présenter**, celles de son groupement ou de tous les clients\n\n{}",
                                conditions.iter().map(|c| format!("- {}", texte(c))).collect::<Vec<_>>().join("\n"))), vec![]));
    }
    let mut lus: Vec<(&Condition, Bilan)> = conditions.iter().map(|c| Ok((c, bilan(base, client, c)?))).collect::<R<_>>()?;
    lus.sort_by_key(|(_, b)| ORDRE.iter().position(|x| *x == b.avis));
    let (mut lignes, mut points) = (Vec::new(), Vec::new());
    for (c, b) in &lus {
        let mut ligne = format!("- {}  \n  {}", texte(c), b.phrase);
        if let Some(alerte) = alerte_plancher(base, c)? {
            ligne += &format!("  \n  {alerte}");
        }
        lignes.push(ligne);
        if b.avis == "proche" || b.avis == "regrouper" {
            let quand = if etat(c, aujourdhui) == "À venir" { format!(", à partir du {}", jour(c.debut.unwrap())) } else { String::new() };
            points.push(format!("**Palier à portée** : {}, {}{quand} (voir « Conditions commerciales »)", sans_markdown(&c.libelle), b.levier));
        }
    }
    Ok((Some(format!("**Conditions commerciales**\n\n{}", lignes.join("\n"))), points))
}

/// Produit → conditions sur quantité ou gratuites qui le visent, en bref. Pour le tableau des produits habituels.
pub fn par_produit(base: &Base, conditions: &[Condition], produits: &[String], aujourdhui: NaiveDate) -> R<BTreeMap<String, String>> {
    let mut familles: BTreeMap<String, String> = base.requete("SELECT produit, arg_max(famille, date_vente) FROM commandes GROUP BY 1", &[])?
        .lignes.iter().map(|l| (texte_de(&l[0]), texte_de(&l[1]))).collect();
    familles.extend(base.requete("SELECT produit, famille FROM catalogue WHERE famille IS NOT NULL", &[])?
        .lignes.iter().map(|l| (texte_de(&l[0]), texte_de(&l[1]))));
    let mut vues = BTreeMap::new();
    for p in produits {
        let textes: Vec<String> = conditions.iter().filter(|c| c.genre != "montant" && etat(c, aujourdhui) == "En cours"
            && (c.produits.contains(p) || familles.get(p).is_some_and(|f| c.familles.contains(f)) || (c.produits.is_empty() && c.familles.is_empty())))
            .map(court).collect();
        if !textes.is_empty() {
            vues.insert(p.clone(), textes.join(" ; "));
        }
    }
    Ok(vues)
}

// --- Pages ---------------------------------------------------------------------------------

/// Une ligne par condition. Avec `client` : ses commandes face au seuil, et la colonne `avis` (voir `Bilan`).
pub fn tableau(base: &Base, conditions: &[Condition], client: Option<&str>, aujourdhui: NaiveDate) -> R<base::Tableau> {
    let mut colonnes = vec!["Condition", "Pour", "Sur", "Avantage", "Validité", "État", "Remarque"];
    if client.is_some() {
        colonnes.extend(["Commandes concernées", "Au seuil", "Commande habituelle", "À voir", "avis"]);
    }
    colonnes.push("Sous le plancher");
    let mut t = base::Tableau::new(&colonnes);
    let texte = |s: Option<String>| s.map_or(Value::Null, Value::String);
    for c in conditions {
        let mut l = vec![Value::String(c.libelle.clone()), Value::String(pour_qui(c)), Value::String(perimetre(c)), Value::String(avantage(c)),
                         Value::String(validite(c)), Value::String(etat(c, aujourdhui).into()), texte(c.remarque.clone())];
        if let Some(client) = client {
            let b = bilan(base, client, c)?;
            let habituel = b.habituel.map(|h| if c.genre == "montant" { euros(h) } else { quantite(h) });
            l.extend([Value::from(b.commandes), Value::from(b.atteintes), texte(habituel), Value::String(b.phrase), Value::String(b.avis.into())]);
        }
        let bas: Vec<String> = sous_plancher(base, c)?.into_iter().map(|(p, _, _)| p).collect();
        l.push(if bas.is_empty() { Value::Null } else { Value::String(bas.join(", ")) });
        t.lignes.push(l);
    }
    Ok(t)
}

/// Conditions qui valent pour un client, et ce que ses commandes en font.
pub fn conditions_client(base: &Base, client: &str, aujourdhui: NaiveDate) -> R<crate::Resultat> {
    let conditions = applicables(base, client, aujourdhui)?;
    let titre = format!("Conditions commerciales — {client}");
    if conditions.is_empty() {
        return Ok(crate::Resultat::texte(titre, "Aucune condition en cours ou à venir pour ce client, son groupement ou tous les clients."));
    }
    let mut t = tableau(base, &conditions, Some(client), aujourdhui)?;
    let mut phrase = format!("**{}** pour ce client. Chaque seuil se compte sur une commande, les produits du périmètre \
                              cumulés, et se compare à ses commandes des 12 derniers mois.", nb(conditions.len() as i64, "condition"));
    let (avis, nom) = (t.col("avis"), t.col("Condition"));
    let proches: Vec<String> = t.lignes.iter().filter(|l| matches!(l[avis].as_str(), Some("proche" | "regrouper")))
        .map(|l| sans_markdown(&texte_de(&l[nom]))).collect();
    if !proches.is_empty() {
        phrase += &format!(" **Palier à portée** : {}.", proches.join(", "));
    }
    t.retirer("avis");
    Ok(crate::Resultat::avec(titre, phrase, t, &[]))
}
