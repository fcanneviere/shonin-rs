//! Analyses des ventes (`analyses.py` de la maquette).
//!
//! Deux vues des mêmes lignes :
//! - `ventes` : lignes facturées, à la date de facture. C'est le chiffre d'affaires.
//! - `commandes` : toutes les lignes, à la date de commande. Celles sans facture forment le carnet.

use std::collections::BTreeMap;

use base::tableau::{nombre, reel, somme_exacte};
use base::{Base, Filtre, Indicateurs, Tableau, ToSql, du_au, euros, jour, nb, pluriel, pourcent, taux, unites};
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::Value;

use crate::{Erreur, Options, R, Resultat, mois_suivant};

/// Lance l'analyse `nom`. Une analyse pas encore portée rend `Erreur::NonPorte`.
pub fn calculer(base: &Base, nom: &str, f: &Filtre, o: &Options) -> R<Resultat> {
    match nom {
        "chiffre_affaires" => chiffre_affaires(base, f),
        "evolution_mensuelle" => evolution_mensuelle(base, f),
        "meilleurs_clients" => classement(base, f, "client", o.limite.or(Some(10)), o),
        "meilleurs_produits" => classement(base, f, "produit", o.limite.or(Some(10)), o),
        "repartition_familles" => classement(base, f, "famille", o.limite, o),
        "repartition_villes" => classement(base, f, "ville", o.limite, o),
        "repartition_groupements" => classement(base, f, "groupement", o.limite, o),
        "repartition_commerciaux" => classement(base, f, "commercial", o.limite, o),
        "commandes" => commandes(base, f),
        "portefeuille" => portefeuille(base, f, o),
        "suivi_commandes" => suivi_commandes(base, f, o),
        "remises" => remises(base, f, o),
        "marges" => marges(base, f, o),
        "ventes_sous_plancher" => ventes_sous_plancher(base, f, o),
        "quantites" => quantites(base, f, o),
        "nombre" => nombre_de(base, f, o),
        "comparer" => comparer(base, f, o),
        "clients_en_baisse" => mouvements(base, f, true, o),
        "clients_en_hausse" => mouvements(base, f, false, o),
        "clients_inactifs" => clients_inactifs(base, f, o),
        "produits_a_proposer" => produits_a_proposer(base, f, o),
        _ => Err(Erreur::NonPorte(nom.into())),
    }
}

// --- Axes, mise en forme et requêtes communes ---------------------------------------

/// Axes des écrans et de l'assistant, dans l'ordre de la maquette.
pub const AXES: [(&str, &str); 6] = [
    ("client", "Client"), ("ville", "Ville"), ("famille", "Famille"), ("produit", "Produit"),
    ("groupement", "Groupement"), ("commercial", "Commercial"),
];

/// « Client » pour « client ».
pub fn nom_axe(axe: &str) -> &'static str {
    AXES.iter().find(|(a, _)| *a == axe).map_or("", |(_, n)| n)
}

fn axe(dimension: &str) -> R<(&'static str, &'static str)> {
    AXES.iter().find(|(a, _)| *a == dimension).copied().ok_or_else(|| Erreur::Option(format!("axe inconnu : {dimension}")))
}

pub const ETATS: [&str; 3] = ["À livrer", "Livrée, à facturer", "Facturée"];

// Remise moyenne pondérée par les montants, sur les lignes dont le montant avant remise est connu.
const REMISE: &str = "(1 - sum(montant) FILTER (montant_brut IS NOT NULL)::DOUBLE / nullif(sum(montant_brut), 0)) * 100";
// Marge brute : montant net moins coût de revient, sur les lignes dont le coût est connu.
const MARGE: &str = "(sum(montant) FILTER (cout_revient IS NOT NULL)::DOUBLE - sum(cout_revient))";
const TAUX_MARGE: &str =
    "((sum(montant) FILTER (cout_revient IS NOT NULL)::DOUBLE - sum(cout_revient)) / nullif(sum(montant) FILTER (cout_revient IS NOT NULL), 0)::DOUBLE * 100)";

pub fn variation(actuel: f64, avant: f64) -> Option<f64> {
    (avant > 0.0).then(|| (actuel - avant) / avant * 100.0)
}

/// Texte saisi par l'utilisateur, affiché tel quel.
pub fn sans_markdown(texte: &str) -> String {
    let mut s = String::with_capacity(texte.len());
    for c in texte.chars() {
        if "\\`*_{}[]()#+!|$~<>:".contains(c) {
            s.push('\\');
        }
        s.push(c);
    }
    s
}

fn texte_de(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        autre => autre.to_string(),
    }
}

/// « 25 » comme `f"{x:.0f}"`.
fn arrondi(x: f64) -> String {
    format!("{x:.0}")
}

fn periode(f: &Filtre) -> String {
    du_au(f.debut, f.fin)
}

fn aucune_vente(base: &Base, f: &Filtre) -> R<String> {
    let (premiere, derniere) = base.bornes()?;
    Ok(format!("Aucune vente facturée {}. La base couvre du {} au {}.", periode(f), jour(premiere), jour(derniere)))
}

fn livraisons_connues(base: &Base) -> R<bool> {
    Ok(base.ligne("SELECT count(date_livraison) FROM lignes", &[], |r| r.get::<_, i64>(0))? > 0)
}

/// Carnet de commandes : commandé et non facturé.
struct Encours {
    montant: f64,
    livre: f64,
    quantite: f64,
    lignes: i64,
    commandes: i64,
    clients: i64,
    ancienne: Option<NaiveDate>,
}

/// Toutes dates de commande, sauf si la période est `explicite`. Rend aussi le filtre SQL du détail.
fn encours(base: &Base, f: &Filtre, explicite: bool, jours: Option<i64>) -> R<(Encours, String, Vec<Box<dyn ToSql>>)> {
    let (mut ou, mut v) = f.sql(explicite);
    ou += " AND date_facture IS NULL";
    if let Some(j) = jours.filter(|j| *j != 0) {
        ou += " AND date_vente <= ?";
        v.push(Box::new(base.bornes()?.1 - Duration::days(j)));
    }
    let e = base.ligne(
        &format!("SELECT coalesce(sum(montant), 0)::DOUBLE, coalesce(sum(montant) FILTER (date_livraison IS NOT NULL), 0)::DOUBLE,
                         coalesce(sum(quantite), 0)::DOUBLE, count(*), count(DISTINCT commande), count(DISTINCT client), min(date_vente)
                  FROM commandes WHERE {ou}"),
        &v,
        |r| Ok(Encours { montant: r.get(0)?, livre: r.get(1)?, quantite: r.get(2)?, lignes: r.get(3)?, commandes: r.get(4)?,
                         clients: r.get(5)?, ancienne: r.get(6)? }),
    )?;
    Ok((e, ou, v))
}

/// Phrase à ajouter au CA d'une période en cours : le commandé n'est pas encore tout facturé.
fn en_portefeuille(base: &Base, f: &Filtre) -> R<String> {
    let p = encours(base, f, false, None)?.0;
    if p.lignes == 0 || f.fin < base.bornes()?.1 {
        return Ok(String::new());
    }
    Ok(format!(" Au carnet de commandes, non compris ci-dessus : {} commandés et non facturés.", euros(p.montant)))
}

/// CA par axe, avec la remise, la marge, la part et l'évolution sur un an.
pub fn par_dimension(base: &Base, f: &Filtre, dimension: &str) -> R<Tableau> {
    let (_, nom) = axe(dimension)?;
    let (ou, v) = f.sql(true);
    let mut t = base.requete(
        &format!(r#"SELECT {dimension} AS "{nom}", sum(montant)::DOUBLE AS "CA", sum(quantite) AS "Quantité",
                           count(DISTINCT commande) AS "Commandes facturées", {REMISE} AS "Remise %", {MARGE} AS "Marge", {TAUX_MARGE} AS "Marge %"
                    FROM ventes WHERE {ou} GROUP BY 1 ORDER BY 2 DESC, 1"#),
        &v,
    )?;
    if t.tout_vide("Remise %") {
        t.retirer("Remise %");
    }
    if t.tout_vide("Marge") {
        t.retirer("Marge");
        t.retirer("Marge %");
    }
    let total = t.somme("CA");
    let parts = t.valeurs("CA").map(|c| if total > 0.0 { nombre(reel(c).unwrap_or(0.0) / total * 100.0) } else { Value::Null }).collect();
    t.ajouter("Part %", parts);
    if let Some(avant) = base.periode_precedente(f)? {
        let (ou, v) = avant.sql(true);
        let ancien = base.requete(&format!("SELECT {dimension}, sum(montant)::DOUBLE FROM ventes WHERE {ou} GROUP BY 1"), &v)?;
        let ancien: BTreeMap<String, f64> =
            ancien.lignes.iter().map(|l| (texte_de(&l[0]), reel(&l[1]).unwrap_or(0.0))).collect();
        let n1: Vec<f64> = t.valeurs(nom).map(|n| ancien.get(&texte_de(n)).copied().unwrap_or(0.0)).collect();
        let evolutions = t.valeurs("CA").zip(&n1).map(|(c, b)| variation(reel(c).unwrap_or(0.0), *b).map_or(Value::Null, nombre)).collect();
        t.ajouter("CA N-1", n1.into_iter().map(nombre).collect());
        t.ajouter("Évolution %", evolutions);
    }
    Ok(t)
}

/// CA de chaque mois de la période (zéro compris), avec le même mois un an plus tôt.
fn par_mois(base: &Base, f: &Filtre) -> R<(Tableau, bool)> {
    let f = Filtre { fin: f.fin.min(base.bornes()?.1), ..f.clone() };
    let avant = base.periode_precedente(&f)?;
    let somme = |g: &Filtre| -> R<BTreeMap<String, f64>> {
        let (ou, v) = g.sql(true);
        let t = base.requete(&format!("SELECT date_trunc('month', date_vente)::DATE, sum(montant)::DOUBLE FROM ventes WHERE {ou} GROUP BY 1"), &v)?;
        Ok(t.lignes.iter().map(|l| (texte_de(&l[0]), reel(&l[1]).unwrap_or(0.0))).collect())
    };
    let actuel = somme(&f)?;
    let ancien = avant.as_ref().map(somme).transpose()?.unwrap_or_default();
    let mut t = Tableau::new(if avant.is_some() { &["Mois", "CA", "CA N-1"] } else { &["Mois", "CA"] });
    let mut mois = f.debut.with_day(1).unwrap();
    while mois <= f.fin {
        let cle = mois.format("%Y-%m-%d").to_string();
        let mut ligne = vec![Value::String(cle.clone()), nombre(actuel.get(&cle).copied().unwrap_or(0.0))];
        if avant.is_some() {
            let un_an = mois.with_year(mois.year() - 1).unwrap().format("%Y-%m-%d").to_string();
            ligne.push(nombre(ancien.get(&un_an).copied().unwrap_or(0.0)));
        }
        t.lignes.push(ligne);
        mois = mois_suivant(mois);
    }
    Ok((t, avant.is_some()))
}

fn phrase_marge(k: &Indicateurs) -> String {
    let (Some(marge), Some(t)) = (k.marge, k.taux_marge) else { return String::new() };
    let mut texte = format!(" Marge brute : {} ({})", euros(marge), taux(t));
    if let Some(part) = k.part_marge.filter(|p| *p < 99.5) {
        texte += &format!(", calculée sur {} du CA : le coût des autres produits n'est pas connu", taux(part));
    }
    texte + "."
}

// --- Outils ------------------------------------------------------------------------

pub fn chiffre_affaires(base: &Base, f: &Filtre) -> R<Resultat> {
    let k = base.indicateurs(f)?;
    let titre = format!("Chiffre d'affaires facturé{}", f.perimetre());
    let derniere = base.derniere_commande(f)?;
    if k.lignes == 0 {
        let suite = derniere.map(|d| format!(" Dernière commande : {}.", jour(d))).unwrap_or_default();
        return Ok(Resultat::texte(titre, aucune_vente(base, f)? + &suite + &en_portefeuille(base, f)?));
    }
    let mut texte = format!("**{}** facturés {}", euros(k.ca), periode(f));
    if let Some(avant) = base.periode_precedente(f)? {
        let ancien = base.indicateurs(&avant)?.ca;
        texte += &format!(", contre {} un an plus tôt, {}", euros(ancien), periode(&avant));
        if let Some(e) = variation(k.ca, ancien) {
            texte += &format!(" (**{}**)", pourcent(e));
        }
    }
    if f.client.len() == 1 {
        texte += &format!(". {}", nb(k.produits, "produit acheté"));
        texte += &derniere.map(|d| format!(", dernière commande le {}.", jour(d))).unwrap_or(".".into());
    } else {
        texte += &format!(". {}, {}.", nb(k.clients, "client actif"), nb(k.produits, "produit vendu"));
    }
    if let Some(r) = k.remise {
        texte += &format!(" Remise moyenne : {}.", taux(r));
    }
    texte += &phrase_marge(&k);
    texte += &en_portefeuille(base, f)?;
    Ok(Resultat::texte(titre, texte))
}

fn evolution_mensuelle(base: &Base, f: &Filtre) -> R<Resultat> {
    let (t, avec_avant) = par_mois(base, f)?;
    let titre = format!("Évolution mensuelle{}", f.perimetre());
    if t.est_vide() || t.valeurs("CA").all(|c| reel(c) == Some(0.0)) {
        return Ok(Resultat::texte(titre, format!("Aucune vente {}.", periode(f))));
    }
    // Un mois entamé n'est pas un mois faible : seuls les mois entiers sont comparés.
    let fin = f.fin.min(base.bornes()?.1);
    let mois = |v: &Value| NaiveDate::parse_from_str(v.as_str().unwrap(), "%Y-%m-%d").unwrap();
    let entiers: Vec<(NaiveDate, f64)> = t
        .lignes
        .iter()
        .map(|l| (mois(&l[0]), reel(&l[1]).unwrap_or(0.0)))
        .filter(|(m, _)| *m >= f.debut && mois_suivant(*m) - Duration::days(1) <= fin)
        .collect();
    let mut texte = format!("Total **{}** {}.", euros(t.somme("CA")), periode(f));
    if entiers.len() > 1 {
        let haut = entiers.iter().fold(entiers[0], |m, e| if e.1 > m.1 { *e } else { m });
        let bas = entiers.iter().fold(entiers[0], |m, e| if e.1 < m.1 { *e } else { m });
        texte += &format!(" Meilleur mois entier : {} ({}). Plus faible : {} ({}).",
                          haut.0.format("%m/%Y"), euros(haut.1), bas.0.format("%m/%Y"), euros(bas.1));
    }
    if avec_avant {
        if let Some(e) = variation(t.somme("CA"), t.somme("CA N-1")) {
            texte += &format!(" Sur un an : **{}**.", pourcent(e));
        }
    }
    Ok(Resultat::avec(titre, texte, t, &["mois"]))
}

/// Tri stable sur plusieurs colonnes, comme `sort_values` : vides en dernier.
fn trier(t: &mut Tableau, cles: &[(&str, bool)]) {
    let rangs: Vec<(usize, bool)> = cles.iter().map(|(c, croissant)| (t.col(c), *croissant)).collect();
    t.lignes.sort_by(|a, b| {
        for &(i, croissant) in &rangs {
            let o = comparer_valeurs(&a[i], &b[i], croissant);
            if o != std::cmp::Ordering::Equal {
                return o;
            }
        }
        std::cmp::Ordering::Equal
    });
}

fn comparer_valeurs(a: &Value, b: &Value, croissant: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    match (a.is_null(), b.is_null()) {
        (true, true) => return Equal,
        (true, false) => return Greater,
        (false, true) => return Less,
        _ => {}
    }
    let o = match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        _ => texte_de(a).cmp(&texte_de(b)),
    };
    if croissant { o } else { o.reverse() }
}

fn classement(base: &Base, f: &Filtre, dimension: &str, limite: Option<usize>, o: &Options) -> R<Resultat> {
    let (_, nom) = axe(dimension)?;
    let mesure = o.mesure.as_deref().unwrap_or("CA");
    let (superlatif, petit, grand) = match mesure {
        "CA" => ("le plus {} chiffre d'affaires", "petit", "grand"),
        "Quantité" => ("la plus {}e quantité", "petit", "grand"),
        "Commandes" => ("le plus {} nombre de commandes", "petit", "grand"),
        autre => return Err(Erreur::Option(format!("mesure inconnue : {autre}"))),
    };
    let moins = o.moins();
    let mut titre = format!("{} par {}", pluriel(nom), if mesure == "CA" { "CA".to_string() } else { mesure.to_lowercase() });
    titre += if moins { ", les plus petits d'abord" } else { "" };
    titre += &f.perimetre();
    let mut t = if mesure == "Commandes" {
        // Commandes passées sur la période, facturées ou non.
        let (ou, v) = f.sql(true);
        base.requete(&format!(r#"SELECT {dimension} AS "{nom}", count(DISTINCT commande) AS "Commandes",
                                         sum(montant)::DOUBLE AS "Montant commandé"
                                  FROM commandes WHERE {ou} AND montant > 0 GROUP BY 1"#), &v)?
    } else {
        par_dimension(base, f, dimension)?
    };
    if t.est_vide() {
        return Ok(Resultat::texte(titre, aucune_vente(base, f)?));
    }
    if t.tout_vide(mesure) {
        return Ok(Resultat::texte(titre, "Les quantités ne sont pas renseignées dans votre fichier."));
    }
    let total = t.len();
    trier(&mut t, &[(mesure, moins), (nom, true)]);
    t.garder(limite.filter(|n| *n > 0));
    let premier = t.premiere(mesure).clone();
    let forme = match mesure {
        "CA" => euros(reel(&premier).unwrap_or(0.0)),
        "Quantité" => unites(reel(&premier).unwrap_or(0.0)),
        _ => nb(reel(&premier).unwrap_or(0.0) as i64, "commande"),
    };
    let mut texte = format!("**{}** a {} {} : **{forme}**", texte_de(t.premiere(nom)),
                            superlatif.replace("{}", if moins { petit } else { grand }), periode(f));
    if mesure == "CA" && !moins {
        if let Some(part) = reel(t.premiere("Part %")) {
            texte += &format!(", soit {}\u{a0}% du total", arrondi(part));
            if 1 < t.len() && t.len() < total {
                texte += &format!(". Les {} premiers sur {total} font {}\u{a0}% du CA", t.len(), arrondi(t.somme("Part %")));
            }
        }
    }
    texte += ".";
    if moins {
        texte += " Seuls ceux qui ont au moins une vente sur la période sont classés.";
    }
    Ok(Resultat::avec(titre, texte, t, &["barres", nom, mesure]))
}

fn commandes(base: &Base, f: &Filtre) -> R<Resultat> {
    let (ou, v) = f.sql(true);
    let (n, total, sans_numero): (i64, f64, i64) = base.ligne(
        &format!("SELECT count(DISTINCT commande), coalesce(sum(montant), 0)::DOUBLE, count(*) FILTER (numero IS NULL)
                  FROM commandes WHERE {ou} AND montant > 0"),
        &v,
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let titre = format!("Commandes et panier moyen{}", f.perimetre());
    if n == 0 {
        return Ok(Resultat::texte(titre, format!("Aucune commande passée {}.", periode(f))));
    }
    let note = if sans_numero > 0 { " Sans numéro de commande, les achats d'un client le même jour comptent pour une commande." } else { "" };
    let texte = format!("**{}** passées {}, facturées ou non, pour un panier moyen de **{}**. Les avoirs sont exclus.{note}",
                        nb(n, "commande"), periode(f), euros(total / n as f64));
    Ok(Resultat::texte(titre, texte.replace("1 commande** passées", "1 commande** passée")))
}

fn dimension_par_defaut(f: &Filtre, o: &Options) -> String {
    o.dimension.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| if f.client.len() == 1 { "produit" } else { "client" }.into())
}

fn portefeuille(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let dimension = dimension_par_defaut(f, o);
    let (_, nom) = axe(&dimension)?;
    let fin = base.bornes()?.1;
    let titre = format!("Carnet de commandes{}", f.perimetre());
    let jours = o.jours.filter(|j| *j != 0);
    let quand = if o.explicite { format!(", commandes passées {}", periode(f)) } else { String::new() }
        + &jours.map(|j| format!(", commandes de plus de {j} jours")).unwrap_or_default();
    let (p, ou, v) = encours(base, f, o.explicite, jours)?;
    if p.lignes == 0 {
        return Ok(Resultat::texte(titre, format!("Carnet de commandes vide au {}{quand} : tout ce qui est commandé est facturé.", jour(fin))));
    }
    let mut t = base.requete(
        &format!(r#"SELECT {dimension} AS "{nom}", sum(montant)::DOUBLE AS "Carnet de commandes",
                           coalesce(sum(montant) FILTER (date_livraison IS NULL), 0)::DOUBLE AS "À livrer",
                           coalesce(sum(montant) FILTER (date_livraison IS NOT NULL), 0)::DOUBLE AS "Livré, à facturer",
                           sum(quantite) AS "Quantité", count(DISTINCT commande) AS "Commandes", min(date_vente) AS "Plus ancienne commande"
                    FROM commandes WHERE {ou} GROUP BY 1 ORDER BY 2 DESC, 1"#),
        &v,
    )?;
    let mut texte = format!("**{}** commandés et non facturés au {}{quand} : {}, {}.",
                            euros(p.montant), jour(fin), nb(p.commandes, "commande"), nb(p.clients, "client"));
    if livraisons_connues(base)? {
        texte += &format!(" Reste à livrer : **{}**. Livré, à facturer : **{}**.", euros(p.montant - p.livre), euros(p.livre));
    } else {
        t.retirer("À livrer");
        t.retirer("Livré, à facturer");
    }
    texte += &format!(" Plus ancienne commande : {}.", p.ancienne.map(jour).unwrap_or_default());
    t.garder(o.limite.or(Some(10)).filter(|n| *n > 0));
    Ok(Resultat::avec(titre, texte, t, &["barres", nom, "Carnet de commandes"]))
}

/// « Reste à livrer » et « dernière commande » visent toutes les dates, sauf si la question en cite une.
pub fn suivi_sans_periode(o: &Options) -> bool {
    !o.explicite && (o.etat.as_deref().is_some_and(|e| !e.is_empty()) || o.limite.is_some_and(|n| n > 0) || o.jours.is_some_and(|j| j != 0))
}

/// Le détail exact : produit, quantité, remise, et les trois dates de chaque ligne.
fn lignes(base: &Base, f: &Filtre, toutes_dates: bool, etat: Option<&str>) -> R<Tableau> {
    let (ou, mut v) = f.sql(!toutes_dates);
    let attente = if livraisons_connues(base)? {
        "CASE WHEN date_livraison IS NULL THEN 'À livrer' ELSE 'Livrée, à facturer' END"
    } else {
        "'À facturer'"
    };
    if let Some(e) = etat {
        v.push(Box::new(e.to_string()));
    }
    Ok(base.requete(
        &format!(r#"SELECT * FROM (
                        SELECT numero AS "Commande", date_commande AS "Commandé le", client AS "Client", produit AS "Produit",
                               quantite AS "Quantité", tarif AS "Prix tarif", remise AS "Remise %", montant::DOUBLE AS "Montant HT",
                               date_livraison AS "Livré le", date_facture AS "Facturé le",
                               CASE WHEN date_facture IS NULL THEN {attente} ELSE 'Facturée' END AS "État",
                               ville AS "Ville", famille AS "Famille", commande AS cle
                        FROM commandes WHERE {ou} ORDER BY date_vente DESC, commande DESC, produit)
                    {}"#, if etat.is_some() { r#"WHERE "État" = ?"# } else { "" }),
        &v,
    )?)
}

fn suivi_commandes(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let etat = o.etat.as_deref().filter(|e| !e.is_empty());
    let titre = format!("Suivi des commandes{}{}", etat.map(|e| {
        let mut c = e.chars();
        format!(" : {}{}", c.next().unwrap().to_lowercase(), c.as_str())
    }).unwrap_or_default(), f.perimetre());
    if etat.is_some_and(|e| ETATS[..2].contains(&e)) && !livraisons_connues(base)? {
        return Ok(Resultat::texte(titre, "Les dates de livraison ne sont pas renseignées dans votre fichier."));
    }
    let sans_periode = suivi_sans_periode(o);
    let mut t = lignes(base, f, sans_periode, etat)?;
    let fin = base.bornes()?.1;
    let jours = o.jours.filter(|j| *j != 0);
    if let Some(j) = jours {
        let limite = (fin - Duration::days(j)).format("%Y-%m-%d").to_string();
        let i = t.col("Commandé le");
        t.lignes.retain(|l| l[i].as_str().is_some_and(|d| d <= limite.as_str()));
    }
    let cle = t.col("cle");
    if let Some(n) = o.limite.filter(|n| *n > 0) {
        let mut gardees: Vec<String> = Vec::new();
        for l in &t.lignes {
            let c = texte_de(&l[cle]);
            if !gardees.contains(&c) && gardees.len() < n {
                gardees.push(c);
            }
        }
        t.lignes.retain(|l| gardees.contains(&texte_de(&l[cle])));
    }
    let mut quand = if sans_periode { format!("au {}", jour(fin)) } else { format!("passées {}", periode(f)) };
    if let Some(j) = jours {
        quand += &format!(", de plus de {j} jours");
    }
    if t.est_vide() {
        return Ok(Resultat::texte(titre, format!("Aucune commande {quand}.").replace("passées", "passée")));
    }
    let mut distinctes: Vec<String> = t.lignes.iter().map(|l| texte_de(&l[cle])).collect();
    distinctes.sort();
    distinctes.dedup();
    let mut texte = format!("{} {quand}, {}, **{}**.", nb(distinctes.len() as i64, "commande"), nb(t.len() as i64, "ligne"),
                            euros(t.somme("Montant HT")));
    if etat.is_none() {
        let mut par_etat: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        let (e, m) = (t.col("État"), t.col("Montant HT"));
        for l in &t.lignes {
            par_etat.entry(texte_de(&l[e])).or_default().push(reel(&l[m]).unwrap_or(0.0));
        }
        let phrases: Vec<String> =
            par_etat.into_iter().map(|(e, m)| format!("{e} : {}", euros(somme_exacte(m.into_iter())))).collect();
        texte += &format!(" {}.", phrases.join(". "));
    }
    t.retirer("cle");
    Ok(Resultat::avec(titre, texte.replace("1 commande passées", "1 commande passée"), t, &[]))
}

fn remises(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let dimension = dimension_par_defaut(f, o);
    let (_, nom) = axe(&dimension)?;
    let titre = format!("Remises accordées{}", f.perimetre());
    let k = base.indicateurs(f)?;
    if k.lignes == 0 {
        return Ok(Resultat::texte(titre, aucune_vente(base, f)?));
    }
    let Some(remise_moyenne) = k.remise else {
        return Ok(Resultat::texte(titre, "Les remises ne sont pas renseignées dans votre fichier. \
            Importez la colonne « Remise % », ou le prix unitaire avant remise avec la quantité."));
    };
    let moins = o.moins();
    let (ou, v) = f.sql(true);
    let mut t = base.requete(
        &format!(r#"SELECT {dimension} AS "{nom}", {REMISE} AS "Remise %", sum(montant_brut) AS "Montant au tarif",
                           sum(montant_brut) - sum(montant)::DOUBLE AS "Montant des remises", sum(montant)::DOUBLE AS "CA"
                    FROM ventes WHERE {ou} AND montant_brut IS NOT NULL GROUP BY 1 HAVING sum(montant_brut) > 0
                    ORDER BY 2 {}, 5 DESC, 1"#, if moins { "ASC" } else { "DESC" }),
        &v,
    )?;
    let (brut, remise, connues): (Option<f64>, Option<f64>, i64) = base.ligne(
        &format!("SELECT sum(montant_brut), sum(montant_brut) - sum(montant) FILTER (montant_brut IS NOT NULL)::DOUBLE,
                         count(montant_brut) FROM ventes WHERE {ou}"),
        &v,
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut texte = format!("Remise moyenne de **{}** sur les ventes facturées {} : {} de remises sur {} au tarif.",
                            taux(remise_moyenne), periode(f), euros(remise.unwrap_or(0.0)), euros(brut.unwrap_or(0.0)));
    if !t.est_vide() {
        texte += &format!(" La plus {} : **{}**, {}.", if moins { "faible" } else { "forte" }, texte_de(t.premiere(nom)),
                          taux(reel(t.premiere("Remise %")).unwrap_or(f64::NAN)));
    }
    if connues < k.lignes {
        texte += &format!(" Calcul sur {connues} lignes : la remise des {} autres n'est pas connue.", k.lignes - connues);
    }
    t.garder(o.limite.or(Some(10)).filter(|n| *n > 0));
    Ok(Resultat::avec(titre, texte, t, &["barres", nom, "Remise %"]))
}

const SANS_COUT: &str = "Les coûts ne sont pas renseignés. Importez le coût unitaire avec le catalogue (Importer > Catalogue produits), \
                         ou une colonne « Coût unitaire » avec les commandes.";
const NOTE_MARGE: &str = "Marge brute : montant net facturé moins coût des produits vendus. Elle ne compte ni le transport ni les frais commerciaux. \
                          Le coût vient de la ligne de commande s'il y est, sinon du catalogue, au coût actuel.";

fn marges(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let dimension = dimension_par_defaut(f, o);
    let (_, nom) = axe(&dimension)?;
    let titre = format!("Marges{}", f.perimetre());
    let k = base.indicateurs(f)?;
    if k.lignes == 0 {
        return Ok(Resultat::texte(titre, aucune_vente(base, f)?));
    }
    let (Some(marge), Some(taux_marge)) = (k.marge, k.taux_marge) else { return Ok(Resultat::texte(titre, SANS_COUT)) };
    let moins = o.moins();
    let (ou, v) = f.sql(true);
    let mut t = base.requete(
        &format!(r#"SELECT {dimension} AS "{nom}", {MARGE} AS "Marge", {TAUX_MARGE} AS "Marge %",
                           sum(montant) FILTER (cout_revient IS NOT NULL)::DOUBLE AS "CA", {REMISE} AS "Remise %"
                    FROM ventes WHERE {ou} GROUP BY 1 HAVING sum(montant) FILTER (cout_revient IS NOT NULL) > 0
                    ORDER BY 3 {}, 4 DESC, 1"#, if moins { "ASC" } else { "DESC" }),
        &v,
    )?;
    if t.tout_vide("Remise %") {
        t.retirer("Remise %");
    }
    let mut texte = format!("Marge brute de **{}** sur les ventes facturées {}, soit **{}** du CA.", euros(marge), periode(f), taux(taux_marge));
    if let Some(part) = k.part_marge.filter(|p| *p < 99.5) {
        texte += &format!(" Calcul sur {} du CA : le coût des autres produits n'est pas connu.", taux(part));
    }
    if !t.est_vide() {
        texte += &format!(" La plus {} en taux : **{}**, {}.", if moins { "faible" } else { "forte" },
                          sans_markdown(&texte_de(t.premiere(nom))), taux(reel(t.premiere("Marge %")).unwrap_or(f64::NAN)));
    }
    t.garder(o.limite.or(Some(10)).filter(|n| *n > 0));
    Ok(Resultat::avec(titre, format!("{texte}\n\n{NOTE_MARGE}"), t, &["barres", nom, "Marge %"]))
}

fn ventes_sous_plancher(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let titre = format!("Ventes sous le prix plancher{}", f.perimetre());
    let plancher: i64 = base.ligne("SELECT count(*) FROM catalogue WHERE plancher > 0", &[], |r| r.get(0))?;
    if plancher == 0 {
        return Ok(Resultat::texte(titre, "Aucun prix plancher dans le catalogue. Indiquez-le dans la fiche produit (bouton Modifier), \
            ou importez une colonne « Prix plancher » avec le catalogue."));
    }
    let (ou, v) = f.sql(true);
    // Seulement le plancher du catalogue : le filtre de famille vise les ventes.
    let mut t = base.requete(
        &format!(r#"SELECT client AS "Client", produit AS "Produit", sum(quantite) AS "Quantité",
                           sum(montant)::DOUBLE / sum(quantite) AS "Prix moyen payé", any_value(c.plancher) AS "Prix plancher",
                           any_value(c.plancher) * sum(quantite) - sum(montant)::DOUBLE AS "Manque à gagner",
                           max(date_vente) AS "Dernière commande"
                    FROM ventes JOIN (SELECT produit, plancher FROM catalogue) c USING (produit)
                    WHERE {ou} AND quantite > 0 AND montant > 0 AND c.plancher > 0 AND montant::DOUBLE / quantite < c.plancher - 0.005
                    GROUP BY 1, 2 ORDER BY 6 DESC, 1, 2"#),
        &v,
    )?;
    if t.est_vide() {
        return Ok(Resultat::texte(titre, format!("Aucune vente sous le prix plancher {}, sur les {} qui en ont un.",
                                                 periode(f), nb(plancher, "produit"))));
    }
    let distincts = |c: &str| {
        let mut l: Vec<String> = t.valeurs(c).map(texte_de).collect();
        l.sort();
        l.dedup();
        l.len() as i64
    };
    let clients = distincts("Client");
    let texte = format!(
        "**{}** {} acheté sous le prix plancher {} ({} concernés), pour **{}** de manque à gagner face au plancher. \
         Le plus fort : **{}** sur {}. Prix moyen payé : montant net divisé par la quantité. Une vente sous le plancher demande une raison : \
         volume, lancement, fin de série, accord de la direction.",
        nb(clients, "client"), if clients > 1 { "ont" } else { "a" }, periode(f), nb(distincts("Produit"), "produit"),
        euros(t.somme("Manque à gagner")), sans_markdown(&texte_de(t.premiere("Client"))), sans_markdown(&texte_de(t.premiere("Produit"))));
    t.garder(o.limite.filter(|n| *n > 0));
    Ok(Resultat::avec(titre, texte, t, &["barres", "Client", "Manque à gagner"]))
}

fn quantites(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let mut t = par_dimension(base, f, "produit")?;
    let titre = format!("Quantités vendues{}", f.perimetre());
    if t.est_vide() {
        return Ok(Resultat::texte(titre, aucune_vente(base, f)?));
    }
    if t.tout_vide("Quantité") {
        return Ok(Resultat::texte(titre, "Les quantités ne sont pas renseignées dans votre fichier."));
    }
    trier(&mut t, &[("Quantité", false), ("Produit", true)]);
    let attente = if f.fin >= base.bornes()?.1 { encours(base, f, false, None)?.0.quantite } else { 0.0 };
    let mut texte = format!("**{}** facturées {}, sur {}.", unites(t.somme("Quantité")), periode(f), nb(t.len() as i64, "produit"));
    if attente != 0.0 {
        texte += &format!(" Au carnet de commandes, non comprises : {}.", unites(attente));
    }
    t.garder(o.limite.or(Some(10)).filter(|n| *n > 0));
    Ok(Resultat::avec(titre, texte, t, &["barres", "Produit", "Quantité"]))
}

fn nombre_de(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let dimension = o.dimension.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| "client".into());
    let t = par_dimension(base, f, &dimension)?;
    let nom = nom_axe(&dimension).to_lowercase();
    let titre = format!("Nombre de {}{}", pluriel(&nom), f.perimetre());
    if t.est_vide() {
        return Ok(Resultat::texte(titre, aucune_vente(base, f)?));
    }
    let texte = format!("**{}** avec au moins une vente {}.", nb(t.len() as i64, &nom), periode(f));
    Ok(Resultat::avec(titre, texte, t, &[]))
}

/// « 2025 et 2026 » : si la plus récente est en cours, arrête l'autre au même point. Garde la période entière pour mémoire.
pub fn a_periode_egale(base: &Base, periodes: &[(NaiveDate, NaiveDate)]) -> R<(Vec<(NaiveDate, NaiveDate)>, Option<(NaiveDate, NaiveDate)>)> {
    let mut p = periodes.to_vec();
    p.sort();
    if p.len() != 2 {
        return Err(Erreur::Option("deux périodes attendues".into()));
    }
    let ((d1, e1), (d2, e2)) = (p[0], p[1]);
    let mois = (e1.year() - d1.year()) * 12 + e1.month() as i32 - d1.month() as i32 + 1;
    let entiere = d1.day() == 1 && (e1 + Duration::days(1)).day() == 1;
    if entiere && d2.day() == 1 && (d2.month() as i32 - 1) % mois == 0 && e2 == base.bornes()?.1 {
        let decalage = (d2.year() - d1.year()) * 12 + d2.month() as i32 - d1.month() as i32;
        let index = e2.year() * 12 + e2.month() as i32 - 1 - decalage;
        let fin_du_mois = NaiveDate::from_ymd_opt((index + 1).div_euclid(12), ((index + 1).rem_euclid(12) + 1) as u32, 1).unwrap()
            - Duration::days(1);
        // Un mois terminé se compare à un mois entier, même s'il a plus ou moins de jours.
        let termine = (e2 + Duration::days(1)).day() == 1;
        let fin = if termine { fin_du_mois } else { fin_du_mois.with_day(e2.day().min(fin_du_mois.day())).unwrap() };
        if d1 <= fin && fin < e1 {
            return Ok((vec![(d1, fin), (d2, e2)], Some((d1, e1))));
        }
    }
    Ok((vec![(d1, e1), (d2, e2)], None))
}

/// Le même filtre, avec d'autres noms sur un axe.
pub fn avec_axe(f: &Filtre, axe: &str, noms: Vec<String>) -> Filtre {
    let mut g = f.clone();
    match axe {
        "client" => g.client = noms,
        "ville" => g.ville = noms,
        "famille" => g.famille = noms,
        "produit" => g.produit = noms,
        "groupement" => g.groupement = noms,
        "commercial" => g.commercial = noms,
        _ => {}
    }
    g
}

fn noms_axe<'a>(f: &'a Filtre, axe: &str) -> &'a Vec<String> {
    f.axes().into_iter().find(|(a, _)| *a == axe).map(|(_, n)| n).unwrap()
}

fn periode_courte(debut: NaiveDate, fin: NaiveDate) -> String {
    if debut == fin {
        jour(debut)
    } else if debut.year() == fin.year() {
        format!("{}–{}", debut.format("%d/%m"), jour(fin))
    } else {
        format!("{}–{}", debut.format("%d/%m/%y"), fin.format("%d/%m/%y"))
    }
}

/// Compare deux périodes, ou plusieurs clients, villes, familles ou produits cités.
fn comparer(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let ca = |g: &Filtre| -> R<f64> { Ok(base.indicateurs(g)?.ca) };
    let (mut intro, mut notes) = (String::new(), Vec::new());
    let (nom, lignes): (&str, Vec<(String, f64)>) = if !o.periodes.is_empty() {
        let mut periodes = o.periodes.clone();
        periodes.sort();
        let mut lignes = Vec::new();
        for (d, e) in &periodes {
            lignes.push((periode_courte(*d, *e), ca(&Filtre { debut: *d, fin: *e, ..f.clone() })?));
        }
        if let Some((d, e)) = o.entiere {
            intro = "À période égale :".into();
            notes.push(format!("Pour mémoire, la période entière {} fait {}.", du_au(d, e), euros(ca(&Filtre { debut: d, fin: e, ..f.clone() })?)));
        }
        let durees: Vec<i64> = periodes.iter().map(|(d, e)| (*e - *d).num_days()).collect();
        if durees.iter().max().unwrap() - durees.iter().min().unwrap() > 3 {
            notes.push("**Attention :** les deux périodes n'ont pas la même durée.".into());
        }
        ("Période", lignes)
    } else {
        let Some((dimension, nom)) = AXES.iter().find(|(a, _)| noms_axe(f, a).len() > 1).copied() else {
            return Ok(Resultat::texte("Comparaison", "Citez les éléments à comparer, par exemple « Compare mars et avril »."));
        };
        intro = format!("Ventes {} :", periode(f));
        let mut lignes = Vec::new();
        for x in noms_axe(f, dimension) {
            lignes.push((x.clone(), ca(&avec_axe(f, dimension, vec![x.clone()]))?));
        }
        (nom, lignes)
    };
    let mut blocs: Vec<String> = if intro.is_empty() { vec![] } else { vec![intro] };
    blocs.push(lignes.iter().map(|(n, m)| format!("- {n} : **{}**", euros(*m))).collect::<Vec<_>>().join("\n"));
    if let [(_, premier), (_, second)] = lignes.as_slice() {
        let e = variation(*second, *premier).map(|e| format!(" ({})", pourcent(e))).unwrap_or_default();
        blocs.push(format!("Écart du second sur le premier : **{}**{e}.", euros(second - premier)));
    }
    blocs.extend(notes);
    let mut t = Tableau::new(&[nom, "CA"]);
    t.lignes = lignes.into_iter().map(|(n, m)| vec![Value::String(n), nombre(m)]).collect();
    Ok(Resultat::avec(format!("Comparaison{}", f.perimetre()), blocs.join("\n\n"), t, &["barres", nom, "CA"]))
}

fn douze_mois(base: &Base) -> R<Filtre> {
    let fin = base.bornes()?.1;
    Ok(Filtre::periode(crate::il_y_a_un_an(fin) + Duration::days(1), fin))
}

fn mouvements(base: &Base, f: &Filtre, baisse: bool, o: &Options) -> R<Resultat> {
    let dimension = o.dimension.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| "client".into());
    let (_, nom) = axe(&dimension)?;
    let sens = if baisse { "baisse" } else { "hausse" };
    let titre = format!("{} en {sens}{}", pluriel(nom), f.perimetre());
    let mut note = "";
    let mut f = f.clone();
    let mut avant = base.periode_precedente(&f)?;
    if avant.is_none() && o.explicite {
        return Ok(Resultat::texte(titre, format!("Comparaison impossible {} : la période dépasse un an, \
            ou la base ne couvre pas la même période un an plus tôt.", periode(&f))));
    }
    if avant.is_none() {
        // Période du filtre sans équivalent un an plus tôt : on prend les 12 derniers mois.
        let an = douze_mois(base)?;
        f = Filtre { debut: an.debut, fin: an.fin, ..f };
        avant = base.periode_precedente(&f)?;
        note = " La période du filtre n'a pas d'équivalent un an plus tôt : calcul sur les 12 derniers mois.";
    }
    let Some(avant) = avant else {
        return Ok(Resultat::texte(titre, "Il faut deux ans de ventes dans la base pour comparer avec l'an dernier."));
    };
    let ((ou1, mut v1), (ou2, v2)) = (f.sql(true), avant.sql(true));
    v1.extend(v2);
    let mut t = base.requete(
        &format!(r#"WITH a AS (SELECT {dimension} AS x, sum(montant)::DOUBLE ca FROM ventes WHERE {ou1} GROUP BY 1),
                         b AS (SELECT {dimension} AS x, sum(montant)::DOUBLE ca FROM ventes WHERE {ou2} GROUP BY 1)
                    SELECT x AS "{nom}", coalesce(a.ca, 0) AS "CA", coalesce(b.ca, 0) AS "CA N-1",
                           coalesce(a.ca, 0) - coalesce(b.ca, 0) AS "Écart",
                           CASE WHEN b.ca > 0 THEN (coalesce(a.ca, 0) - b.ca) / b.ca * 100 END AS "Évolution %"
                    FROM a FULL JOIN b USING (x)
                    WHERE coalesce(a.ca, 0) - coalesce(b.ca, 0) {} 0
                    ORDER BY "Écart" {}, 1"#, if baisse { "<" } else { ">" }, if baisse { "ASC" } else { "DESC" }),
        &v1,
    )?;
    if t.est_vide() {
        return Ok(Resultat::texte(titre, format!("Rien en {sens} {}.{note}", periode(&f))));
    }
    let texte = format!(
        "**{}** en {sens} {} par rapport à un an plus tôt ({}), pour un écart total de {}. Le plus fort : **{}** ({}).{note}",
        nb(t.len() as i64, &nom.to_lowercase()), periode(&f), periode(&avant), euros(t.somme("Écart")),
        texte_de(t.premiere(nom)), euros(reel(t.premiere("Écart")).unwrap_or(0.0)));
    t.garder(o.limite.or(Some(10)).filter(|n| *n > 0));
    Ok(Resultat::avec(titre, texte, t, &["barres", nom, "Écart"]))
}

/// Clients (ou produits…) sans commande depuis `jours`, ou sans commande sur la période quand la question en cite une.
fn clients_inactifs(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let dimension = o.dimension.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| "client".into());
    let (_, nom) = axe(&dimension)?;
    let jours = o.jours.filter(|j| *j != 0).unwrap_or(60);
    let fin = base.bornes()?.1;
    let (ou, v) = f.sql(false);
    let quand = if o.explicite { periode(f) } else { format!("depuis {jours} jours") };
    let titre = format!("{} sans commande {quand}{}", pluriel(nom), f.perimetre());
    let mut valeurs: Vec<Box<dyn ToSql>> = vec![Box::new(fin), Box::new(f.debut), Box::new(f.fin)];
    valeurs.extend(v);
    let garder = if o.explicite {
        valeurs.push(Box::new(f.debut));
        "en_periode = 0 AND premiere < ?"
    } else {
        valeurs.push(Box::new(jours));
        r#""Jours" >= ?"#
    };
    // Les avoirs (montants négatifs) ne comptent pas comme une commande. Une commande pas encore facturée compte.
    let mut t = base.requete(
        &format!(r#"SELECT * EXCLUDE (premiere, en_periode) FROM (
                        SELECT x AS "{nom}", max(date_vente) AS "Dernière commande",
                               date_diff('day', max(date_vente), ?::DATE) AS "Jours",
                               sum(montant) FILTER (date_vente > derniere - INTERVAL 1 YEAR)::DOUBLE AS "CA 12 mois avant arrêt",
                               min(date_vente) AS premiere, count(*) FILTER (date_vente BETWEEN ? AND ?) AS en_periode
                        FROM (SELECT {dimension} AS x, date_vente, montant, max(date_vente) OVER (PARTITION BY {dimension}) AS derniere
                              FROM commandes WHERE {ou} AND montant > 0)
                        GROUP BY x)
                    WHERE {garder} ORDER BY 4 DESC, 1"#),
        &valeurs,
    )?;
    if t.est_vide() {
        return Ok(Resultat::texte(titre, format!("Aucun {} sans commande {quand}. Base arrêtée au {}.", nom.to_lowercase(), jour(fin))));
    }
    let derniere = t.premiere("Dernière commande").as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
    let texte = format!(
        "**{}** sans commande {quand}{}Le plus important : **{}**, dernière commande le {}, {} sur ses 12 derniers mois d'activité.",
        nb(t.len() as i64, &nom.to_lowercase()),
        if o.explicite { ", mais avec des commandes avant. ".to_string() } else { format!(" ou plus, au {}. ", jour(fin)) },
        texte_de(t.premiere(nom)), derniere.map(jour).unwrap_or_default(), euros(reel(t.premiere("CA 12 mois avant arrêt")).unwrap_or(0.0)));
    t.garder(o.limite.filter(|n| *n > 0));
    Ok(Resultat::avec(titre, texte, t, &["barres", nom, "CA 12 mois avant arrêt"]))
}

/// Produits achetés par les clients aux habitudes proches, mais pas par ce client, sur 12 mois.
fn produits_a_proposer(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    if f.client.len() != 1 {
        return Ok(Resultat::texte("Produits à proposer", "Pour quel client ? Citez son nom dans la question, \
            par exemple « Que proposer à … ? »."));
    }
    let client = f.client[0].clone();
    let an = douze_mois(base)?;
    let (ou, v) = Filtre { debut: an.debut, fin: an.fin, client: vec![], ..f.clone() }.sql(true);
    let mut valeurs: Vec<Box<dyn ToSql>> = vec![Box::new(an.debut), Box::new(an.fin), Box::new(client.clone()), Box::new(client.clone())];
    valeurs.extend(v);
    let mut t = base.requete(
        &format!(r#"WITH achats AS (SELECT client, produit, any_value(famille) famille, sum(montant)::DOUBLE ca
                                    FROM commandes WHERE date_vente BETWEEN ? AND ? GROUP BY 1, 2 HAVING sum(montant) > 0),
                         siens AS (SELECT produit FROM achats WHERE client = ?),
                         proches AS (
                            SELECT client, count(s.produit) / (count(*) + (SELECT count(*) FROM siens) - count(s.produit)) AS proximite
                            FROM achats LEFT JOIN siens s USING (produit) WHERE client <> ?
                            GROUP BY 1 HAVING count(s.produit) > 0),
                         visibles AS (SELECT DISTINCT produit FROM commandes WHERE {ou})
                    SELECT a.produit AS "Produit", any_value(a.famille) AS "Famille",
                           count(*) AS "Clients semblables acheteurs",
                           sum(p.proximite) / (SELECT sum(proximite) FROM proches) * 100 AS "Pertinence %",
                           median(a.ca) AS "CA annuel habituel"
                    FROM achats a JOIN proches p USING (client) JOIN visibles USING (produit)
                    WHERE a.produit NOT IN (SELECT produit FROM siens)
                    GROUP BY 1 ORDER BY 4 DESC, 1"#),
        &valeurs,
    )?;
    let titre = format!("Produits à proposer — {client}");
    if t.est_vide() {
        return Ok(Resultat::texte(titre, "Aucune piste : pas d'achat de ce client sur 12 mois, ou il achète déjà tout ce que \
            prennent les clients semblables."));
    }
    let texte = format!(
        "{client} n'achète pas **{}**, pourtant pris par {} aux habitudes semblables, pour {} par an chez un client type. Calcul sur 12 mois au {}.",
        texte_de(t.premiere("Produit")), nb(t.premiere("Clients semblables acheteurs").as_i64().unwrap_or(0), "client"),
        euros(reel(t.premiere("CA annuel habituel")).unwrap_or(0.0)), jour(an.fin));
    t.garder(o.limite.or(Some(10)).filter(|n| *n > 0));
    Ok(Resultat::avec(titre, texte, t, &["barres", "Produit", "Pertinence %"]))
}
