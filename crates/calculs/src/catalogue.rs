//! Catalogue (`catalogue.py` de la maquette) : fiche de chaque produit et ses ventes.
//!
//! Les textes viennent de la base, saisis ou importés par l'utilisateur ; les chiffres, d'un calcul sur les ventes.

use std::collections::BTreeMap;

use base::{Base, Filtre, Indicateurs, Tableau, du_au, euros, nb, pourcent, taux, unites};
use chrono::NaiveDate;
use serde_json::Value;

use crate::analyses::{date_de, douze_mois, par_dimension, sans_markdown, texte_de, variation};
use crate::{Options, R, Resultat};

/// Affichées en liste, avant le texte libre, avec leur libellé.
const CARACTERISTIQUES: [(&str, &str); 4] = [("origine", "Origine"), ("conservation", "Conservation"), ("allergenes", "Allergènes"),
                                             ("labels", "Labels")];
const CHAMPS: [&str; 12] = ["famille", "conditionnement", "reference", "prix", "plancher", "rupture", "presentation", "origine", "conservation",
                            "allergenes", "labels", "caracteristiques"];

/// Fiche du catalogue d'un produit.
pub(crate) struct Infos {
    pub(crate) au_catalogue: bool,
    pub(crate) champs: BTreeMap<&'static str, Value>,
}

impl Infos {
    /// Texte non vide du champ.
    pub(crate) fn texte(&self, c: &str) -> Option<String> {
        self.champs.get(c).and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from)
    }
    pub(crate) fn nombre(&self, c: &str) -> Option<f64> {
        self.champs.get(c).and_then(Value::as_f64)
    }
}

/// Fiche du catalogue, vide si le produit n'y est pas. La famille vient des ventes si la fiche ne la donne pas.
pub(crate) fn infos_produit(base: &Base, produit: &str) -> R<Infos> {
    let t = base.requete(&format!("SELECT {} FROM catalogue WHERE produit = ?", CHAMPS.join(", ")), &[Box::new(produit.to_string())])?;
    let ligne = t.lignes.first();
    let mut champs: BTreeMap<&'static str, Value> = CHAMPS.iter().enumerate()
        .map(|(i, c)| (*c, ligne.map_or(Value::Null, |l| l[i].clone()))).collect();
    if champs["famille"].as_str().is_none_or(str::is_empty) {
        let f = base.requete("SELECT arg_max(famille, date_vente) FROM commandes WHERE produit = ?", &[Box::new(produit.to_string())])?;
        champs.insert("famille", f.lignes.first().map_or(Value::Null, |l| l[0].clone()));
    }
    Ok(Infos { au_catalogue: ligne.is_some(), champs })
}

/// Produits en rupture à `aujourdhui` : produit → date de retour prévue.
pub fn ruptures(base: &Base, aujourdhui: NaiveDate) -> R<BTreeMap<String, NaiveDate>> {
    let t = base.requete("SELECT produit, rupture FROM catalogue WHERE rupture >= ?", &[Box::new(aujourdhui)])?;
    Ok(t.lignes.iter().map(|l| (texte_de(&l[0]), date_de(&l[1]).unwrap())).collect())
}

/// Au centime : 41,00 €.
pub fn prix(valeur: f64) -> String {
    let texte = format!("{:.2}", valeur.abs());
    let (entier, decimales) = texte.split_once('.').unwrap();
    let mut groupes = Vec::new();
    let chiffres: Vec<char> = entier.chars().collect();
    for morceau in chiffres.rchunks(3) {
        groupes.push(morceau.iter().collect::<String>());
    }
    groupes.reverse();
    format!("{}{},{decimales}\u{a0}€", if valeur < 0.0 && texte != "0.00" { "-" } else { "" }, groupes.join("\u{202f}"))
}

fn en_tete(i: &Infos, aujourdhui: NaiveDate) -> String {
    let mut morceaux: Vec<String> = ["famille", "conditionnement"].iter().filter_map(|c| i.texte(c)).map(|x| sans_markdown(&x)).collect();
    if let Some(r) = i.texte("reference") {
        morceaux.push(format!("Réf. {}", sans_markdown(&r)));
    }
    if let Some(p) = i.nombre("prix") {
        morceaux.push(format!("Prix tarif : {} HT", prix(p)));
    }
    if let Some(p) = i.nombre("plancher") {
        morceaux.push(format!("Prix plancher : {} HT", prix(p)));
    }
    let mut texte = morceaux.join(" · ");
    if let Some(r) = date_de(&i.champs["rupture"]).filter(|r| *r >= aujourdhui) {
        texte += &format!("  \n**En rupture jusqu'au {}**", base::jour(r));
    }
    texte
}

fn texte_caracteristiques(i: &Infos) -> String {
    let mut lignes: Vec<String> = CARACTERISTIQUES.iter().filter_map(|(c, libelle)| i.texte(c).map(|x| format!("- {libelle} : {}", sans_markdown(&x))))
        .collect();
    let libre = i.texte("caracteristiques").unwrap_or_default();
    lignes.extend(libre.lines().filter(|x| !x.trim().is_empty())
        .map(|x| format!("- {}", sans_markdown(x.trim().trim_start_matches(['-', '•']).trim()))));
    lignes.join("\n")
}

/// Un argument par ligne : levier, caractéristique, avantage pour le client, preuve.
fn texte_arguments(t: &Tableau) -> String {
    let texte = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(sans_markdown);
    t.lignes.iter().map(|l| {
        let levier = texte(&l[0]).map_or(String::new(), |x| format!("**{x}** · "));
        let fait = texte(&l[1]).map_or(String::new(), |x| format!("{x} → "));
        let preuve = texte(&l[3]).map_or(String::new(), |x| format!(" *Preuve : {x}*"));
        format!("- {levier}{fait}{}.{preuve}", sans_markdown(&texte_de(&l[2])))
    }).collect::<Vec<_>>().join("\n")
}

/// Avantage du premier argument, pour le glisser dans une autre réponse.
pub fn premier_argument(base: &Base, produit: &str) -> R<Option<String>> {
    let t = base.requete("SELECT avantage FROM arguments WHERE produit = ? ORDER BY rang LIMIT 1", &[Box::new(produit.to_string())])?;
    Ok(t.lignes.first().map(|l| texte_de(&l[0])))
}

/// Ventes des 12 derniers mois de la base, et des 12 mois d'avant.
fn chiffres(base: &Base, produit: &str) -> R<(Indicateurs, f64, Option<f64>, Filtre)> {
    let mut an = douze_mois(base)?;
    an.produit = vec![produit.to_string()];
    let avant = base.periode_precedente(&an)?;
    let k = base.indicateurs(&an)?;
    let (ou, v) = an.sql(true);
    let quantite: f64 = base.ligne(&format!("SELECT coalesce(sum(quantite), 0)::DOUBLE FROM ventes WHERE {ou}"), &v, |r| r.get(0))?;
    let evolution = match avant {
        Some(a) => variation(k.ca, base.indicateurs(&a)?.ca),
        None => None,
    };
    Ok((k, quantite, evolution, an))
}

fn texte_ventes(k: &Indicateurs, quantite: f64, evolution: Option<f64>, periode: &Filtre) -> String {
    if k.lignes == 0 {
        return format!("Aucune vente {}.", du_au(periode.debut, periode.fin));
    }
    let mut faits = vec![format!("- CA facturé : **{}**{}", euros(k.ca), evolution.map_or(String::new(), |e| format!(" ({} sur un an)", pourcent(e)))),
                         format!("- Acheté par {}, {}", nb(k.clients, "client"), unites(quantite))];
    if quantite > 0.0 {
        faits.push(format!("- Prix moyen payé : {} l'unité", prix(k.ca / quantite)));
    }
    if let Some(r) = k.remise {
        faits.push(format!("- Remise moyenne : {}", taux(r)));
    }
    if let Some(m) = k.taux_marge {
        faits.push(format!("- Marge brute : {}", taux(m)));
    }
    format!("**Ventes {}**\n\n{}", du_au(periode.debut, periode.fin), faits.join("\n"))
}

/// Présentation, caractéristiques, argumentaire et ventes d'un produit.
pub fn fiche_produit(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    if f.produit.is_empty() {
        return Ok(Resultat::texte("Fiche produit", "Quel produit ? Citez son nom, par exemple « Présente-moi le Comté 12 mois »."));
    }
    if f.produit.len() > 1 {
        let noms = f.produit.iter().take(8).map(|p| sans_markdown(p)).collect::<Vec<_>>().join(", ") + if f.produit.len() > 8 { "…" } else { "" };
        let mut t = Tableau::new(&["Produit"]);
        t.lignes = f.produit.iter().map(|p| vec![Value::String(p.clone())]).collect();
        return Ok(Resultat::avec("Fiche produit", format!("Plusieurs produits correspondent : {noms}. Citez le nom complet de celui que vous voulez."),
                                 t, &[]));
    }
    let produit = &f.produit[0];
    let i = infos_produit(base, produit)?;
    let args = base.requete("SELECT levier, caracteristique, avantage, preuve FROM arguments WHERE produit = ? ORDER BY rang",
                            &[Box::new(produit.clone())])?;
    let titre = format!("Fiche produit — {produit}");
    let mut blocs: Vec<String> = [Some(en_tete(&i, o.aujourdhui())), i.texte("presentation").map(|p| sans_markdown(&p))]
        .into_iter().flatten().filter(|x| !x.is_empty()).collect();
    if !i.au_catalogue {
        blocs.push("Ce produit n'a pas encore de fiche au catalogue : ajoutez-la depuis la page **Produits**.".into());
    }
    let texte = texte_caracteristiques(&i);
    if !texte.is_empty() {
        blocs.push(format!("**Caractéristiques**\n\n{texte}"));
    }
    if !args.est_vide() {
        blocs.push(format!("**Argumentaire**\n\n{}", texte_arguments(&args)));
    } else if i.au_catalogue {
        blocs.push("**Argumentaire** : aucun argument saisi. Ajoutez-en depuis la page **Produits**, bouton Modifier.".into());
    }
    let (k, quantite, evolution, periode) = chiffres(base, produit)?;
    blocs.push(texte_ventes(&k, quantite, evolution, &periode));
    if k.lignes == 0 {
        return Ok(Resultat::texte(titre, blocs.join("\n\n")));
    }
    let mut acheteurs = par_dimension(base, &periode, "client")?;
    let mut colonnes = vec!["Client", "CA", "Quantité"];
    if acheteurs.a("Évolution %") {
        colonnes.push("Évolution %");
    }
    acheteurs.choisir(&colonnes);
    for c in acheteurs.colonnes.iter_mut() {
        if c == "CA" {
            *c = "CA 12 mois".into();
        } else if c == "Quantité" {
            *c = "Quantité 12 mois".into();
        }
    }
    Ok(Resultat::avec(titre, blocs.join("\n\n"), acheteurs, &[]))
}

/// Tous les produits, vendus ou au catalogue, avec leur fiche et leurs ventes des 12 derniers mois de la base.
/// Seuls les filtres de famille et de produit s'appliquent. « Fiche » : Complète (présentation et au moins un argument),
/// À compléter, ou À créer (produit vendu, sans fiche au catalogue).
pub fn liste(base: &Base, f: &Filtre, aujourdhui: NaiveDate) -> R<Tableau> {
    let an = douze_mois(base)?;
    let avant = base.periode_precedente(&an)?;
    let (d, fi) = (an.debut, an.fin);
    let (ad, af) = avant.as_ref().map_or((None, None), |a| (Some(a.debut), Some(a.fin)));
    let mut valeurs: Vec<Box<dyn base::ToSql>> = vec![Box::new(d), Box::new(fi), Box::new(ad), Box::new(af)];
    for _ in 0..5 {
        valeurs.push(Box::new(d));
        valeurs.push(Box::new(fi));
    }
    valeurs.push(Box::new(aujourdhui));
    let mut t = base.requete(r#"
        WITH vendus AS (
            SELECT produit, arg_max(famille, date_vente) AS famille,
                   coalesce(sum(montant) FILTER (date_vente BETWEEN ? AND ?), 0)::DOUBLE AS ca,
                   coalesce(sum(montant) FILTER (date_vente BETWEEN ? AND ?), 0)::DOUBLE AS ancien,
                   coalesce(sum(quantite) FILTER (date_vente BETWEEN ? AND ?), 0)::DOUBLE AS quantite,
                   count(DISTINCT client) FILTER (date_vente BETWEEN ? AND ?) AS clients,
                   max(date_vente) AS derniere,
                   (sum(montant) FILTER (cout_revient IS NOT NULL AND date_vente BETWEEN ? AND ?)::DOUBLE
                    - sum(cout_revient) FILTER (date_vente BETWEEN ? AND ?))
                   / nullif(sum(montant) FILTER (cout_revient IS NOT NULL AND date_vente BETWEEN ? AND ?), 0)::DOUBLE * 100 AS marge
            FROM ventes GROUP BY 1),
        tous AS (SELECT produit FROM lignes UNION SELECT produit FROM catalogue)
        SELECT t.produit AS "Produit", coalesce(c.famille, v.famille) AS "Famille", c.reference AS "Référence",
               c.conditionnement AS "Conditionnement", c.prix AS "Prix tarif HT", c.plancher AS "Prix plancher HT",
               v.marge AS "Marge 12 mois %", CASE WHEN c.rupture >= ? THEN c.rupture END AS "En rupture jusqu'au",
               (SELECT count(*) FROM arguments g WHERE g.produit = t.produit) AS "Arguments",
               coalesce(v.ca, 0) AS "CA 12 mois", coalesce(v.ancien, 0) AS "CA 12 mois précédents",
               coalesce(v.quantite, 0) AS "Quantité 12 mois", coalesce(v.clients, 0) AS "Clients 12 mois",
               v.derniere AS "Dernière vente", c.produit IS NOT NULL AS au_catalogue, c.presentation IS NOT NULL AS presente
        FROM tous t LEFT JOIN vendus v ON v.produit = t.produit LEFT JOIN catalogue c ON c.produit = t.produit
        ORDER BY "CA 12 mois" DESC, 1"#, &valeurs)?;
    let garde = |l: &Vec<Value>, rang: usize, choix: &[String]| choix.is_empty() || l[rang].as_str().is_some_and(|x| choix.iter().any(|c| c == x));
    let (rf, rp) = (t.col("Famille"), t.col("Produit"));
    t.lignes.retain(|l| garde(l, rf, &f.famille) && garde(l, rp, &f.produit));
    if avant.is_some() {
        let (ca, ancien) = (t.col("CA 12 mois"), t.col("CA 12 mois précédents"));
        let evolution: Vec<Value> = t.lignes.iter().map(|l| {
            let x = |v: &Value| v.as_f64().unwrap_or(0.0);
            variation(x(&l[ca]), x(&l[ancien])).map_or(Value::Null, Value::from)
        }).collect();
        t.inserer(ancien + 1, "Évolution %", evolution);
    } else {
        t.retirer("CA 12 mois précédents");
    }
    let (c, p, n) = (t.col("au_catalogue"), t.col("presente"), t.col("Arguments"));
    let fiches: Vec<Value> = t.lignes.iter().map(|l| {
        let oui = |v: &Value| v.as_bool().unwrap_or(false);
        Value::from(if !oui(&l[c]) { "À créer" } else if !(oui(&l[p]) && l[n].as_i64().unwrap_or(0) > 0) { "À compléter" } else { "Complète" })
    }).collect();
    t.inserer(1, "Fiche", fiches);
    for colonne in ["Prix plancher HT", "Marge 12 mois %", "En rupture jusqu'au"] {
        if t.tout_vide(colonne) {
            t.retirer(colonne);
        }
    }
    t.retirer("au_catalogue");
    t.retirer("presente");
    Ok(t)
}

/// Ce que montre la page d'un produit : sa fiche, son argumentaire, et ses ventes des 12 derniers mois de la base
/// face aux 12 mois d'avant.
pub fn page_produit(base: &Base, produit: &str) -> R<Value> {
    let i = infos_produit(base, produit)?;
    let args = base.requete("SELECT levier, caracteristique, avantage, preuve FROM arguments WHERE produit = ? ORDER BY rang",
                            &[Box::new(produit.to_string())])?;
    let (k, quantite, evolution, periode) = chiffres(base, produit)?;
    let mut fiche = serde_json::Map::new();
    for (c, v) in &i.champs {
        fiche.insert(c.to_string(), v.clone());
    }
    Ok(serde_json::json!({
        "produit": produit,
        "au_catalogue": i.au_catalogue,
        "fiche": fiche,
        "arguments": args.lignes.iter().map(|l| serde_json::json!({
            "levier": l[0], "caracteristique": l[1], "avantage": l[2], "preuve": l[3],
        })).collect::<Vec<_>>(),
        "ventes": {
            "debut": periode.debut, "fin": periode.fin, "lignes": k.lignes, "ca": k.ca, "evolution": evolution,
            "clients": k.clients, "quantite": quantite,
            "prix_moyen": (quantite > 0.0).then(|| k.ca / quantite),
            "remise": k.remise, "taux_marge": k.taux_marge,
        },
    }))
}
