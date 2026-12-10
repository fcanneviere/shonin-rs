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
        "analyse_ventes" => analyse_ventes(base, f, o),
        "fiche_client" => fiche_client(base, f),
        "potentiel_clients" => potentiel_clients(base, f, o),
        "cohortes" => cohortes(base, f),
        "historique_visites" => crate::suivi::historique_visites(base, f, o),
        "clients_a_visiter" => crate::suivi::clients_a_visiter(base, f, o),
        "couverture_visites" => crate::suivi::couverture_visites(base, f, o),
        "prospects" => crate::suivi::prospects(base, f, o),
        "segments_clients" => crate::competences::segments_clients(base, f, o),
        "clients_a_risque" => crate::competences::clients_a_risque(base, f, o),
        "remises_a_revoir" => crate::competences::remises_a_revoir(base, f, o),
        "cibler_clients" => crate::competences::cibler_clients(base, f, o),
        "impayes" => crate::suivi::impayes(base, f, o),
        "bilan_operations" => crate::suivi::bilan_operations(base, f, o),
        "suivi_objectifs" => crate::suivi::suivi_objectifs(base, f, o),
        "fiche_produit" => crate::catalogue::fiche_produit(base, f, o),
        "preparer_visite" => crate::competences::preparer_visite(base, f, o),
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

pub(crate) fn texte_de(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        autre => autre.to_string(),
    }
}

/// « 25 » comme `f"{x:.0f}"`.
pub(crate) fn arrondi(x: f64) -> String {
    format!("{x:.0}")
}

pub(crate) fn periode(f: &Filtre) -> String {
    du_au(f.debut, f.fin)
}

pub(crate) fn aucune_vente(base: &Base, f: &Filtre) -> R<String> {
    let (premiere, derniere) = base.bornes()?;
    Ok(format!("Aucune vente facturée {}. La base couvre du {} au {}.", periode(f), jour(premiere), jour(derniere)))
}

pub(crate) fn livraisons_connues(base: &Base) -> R<bool> {
    Ok(base.ligne("SELECT count(date_livraison) FROM lignes", &[], |r| r.get::<_, i64>(0))? > 0)
}

/// Carnet de commandes : commandé et non facturé.
pub(crate) struct Encours {
    pub montant: f64,
    pub livre: f64,
    pub quantite: f64,
    pub lignes: i64,
    pub commandes: i64,
    pub clients: i64,
    pub ancienne: Option<NaiveDate>,
}

/// Toutes dates de commande, sauf si la période est `explicite`. Rend aussi le filtre SQL du détail.
pub(crate) fn encours(base: &Base, f: &Filtre, explicite: bool, jours: Option<i64>) -> R<(Encours, String, Vec<Box<dyn ToSql>>)> {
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
pub(crate) fn trier(t: &mut Tableau, cles: &[(&str, bool)]) {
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

pub(crate) fn dimension_par_defaut(f: &Filtre, o: &Options) -> String {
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

pub(crate) fn periode_courte(debut: NaiveDate, fin: NaiveDate) -> String {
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

pub(crate) fn douze_mois(base: &Base) -> R<Filtre> {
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
pub(crate) fn produits_a_proposer(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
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

// --- Explication d'un écart -----------------------------------------------------------

/// Ventes d'un couple client et produit, sur la période et sur la période de comparaison.
struct Couple {
    client: String,
    produit: String,
    famille: String,
    ville: String,
    ca: f64,
    ca0: f64,
    q: Option<f64>,
    q0: Option<f64>,
    brut: Option<f64>,
    brut0: Option<f64>,
    /// Présent sur la période, sur la période de comparaison.
    maintenant: bool,
    avant: bool,
}

impl Couple {
    fn ecart(&self) -> f64 {
        self.ca - self.ca0
    }
    fn axe(&self, nom: &str) -> &str {
        match nom {
            "client" => &self.client,
            "produit" => &self.produit,
            "famille" => &self.famille,
            _ => &self.ville,
        }
    }
}

/// Cause d'un écart : libellé, montant et noms les plus concernés.
type Cause = (&'static str, f64, Vec<String>);

/// Décompose l'écart de CA entre deux périodes. Rend le détail par client et produit, puis les causes,
/// dont la somme est exactement l'écart.
fn causes_ecart(base: &Base, f: &Filtre, avant: &Filtre) -> R<(Vec<Couple>, Vec<Cause>)> {
    type Ventes = BTreeMap<(String, String), (String, String, f64, Option<f64>, Option<f64>)>;
    let lire = |g: &Filtre| -> R<Ventes> {
        let (ou, v) = g.sql(true);
        // Une quantité ou un tarif manquant rend le total du produit inutilisable : vide.
        let t = base.requete(&format!(
            "SELECT client, produit, any_value(famille), any_value(ville), sum(montant)::DOUBLE,
                    CASE WHEN count(quantite) = count(*) THEN sum(quantite) END::DOUBLE,
                    CASE WHEN count(montant_brut) = count(*) THEN sum(montant_brut) END::DOUBLE
             FROM ventes WHERE {ou} GROUP BY 1, 2"), &v)?;
        Ok(t.lignes.iter().map(|l| ((texte_de(&l[0]), texte_de(&l[1])),
                                    (texte_de(&l[2]), texte_de(&l[3]), reel(&l[4]).unwrap_or(0.0), reel(&l[5]), reel(&l[6])))).collect())
    };
    let (a, b) = (lire(f)?, lire(avant)?);
    let mut cles: Vec<&(String, String)> = a.keys().chain(b.keys()).collect();
    cles.sort();
    cles.dedup();
    let d: Vec<Couple> = cles.into_iter().map(|cle| {
        let (x, y) = (a.get(cle), b.get(cle));
        let (famille, ville) = x.or(y).map(|v| (v.0.clone(), v.1.clone())).unwrap();
        Couple {
            client: cle.0.clone(), produit: cle.1.clone(), famille, ville,
            ca: x.map_or(0.0, |v| v.2), ca0: y.map_or(0.0, |v| v.2),
            q: x.and_then(|v| v.3), q0: y.and_then(|v| v.3), brut: x.and_then(|v| v.4), brut0: y.and_then(|v| v.4),
            maintenant: x.is_some(), avant: y.is_some(),
        }
    }).collect();
    let causes = regrouper_causes(&d);
    Ok((d, causes))
}

fn regrouper_causes(d: &[Couple]) -> Vec<Cause> {
    let actuels: Vec<&str> = d.iter().filter(|c| c.maintenant).map(|c| c.client.as_str()).collect();
    let anciens: Vec<&str> = d.iter().filter(|c| c.avant).map(|c| c.client.as_str()).collect();
    let perdu = |c: &Couple| !actuels.contains(&c.client.as_str());
    let gagne = |c: &Couple| !anciens.contains(&c.client.as_str());
    let suivi = |c: &Couple| c.maintenant && c.avant;
    let mesurable = |c: &Couple| suivi(c) && c.q.is_some_and(|q| q > 0.0) && c.q0.is_some_and(|q| q > 0.0);
    let detaille = |c: &Couple| mesurable(c) && c.brut.is_some_and(|b| b > 0.0) && c.brut0.is_some_and(|b| b > 0.0);
    // CA = quantité × tarif × (1 − remise). On fait varier un terme après l'autre : la somme redonne l'écart.
    let volume = |c: &Couple| (c.q.unwrap() - c.q0.unwrap()) * c.ca0 / c.q0.unwrap();
    let tarif = |c: &Couple| (c.brut.unwrap() - c.q.unwrap() * c.brut0.unwrap() / c.q0.unwrap()) * c.ca0 / c.brut0.unwrap();
    let remise = |c: &Couple| c.ca - c.brut.unwrap() * c.ca0 / c.brut0.unwrap();

    type Regle<'a> = (&'static str, Box<dyn Fn(&Couple) -> bool + 'a>, Box<dyn Fn(&Couple) -> f64 + 'a>, &'static str);
    let regles: Vec<Regle> = vec![
        ("Clients sans achat facturé sur la période", Box::new(perdu), Box::new(Couple::ecart), "client"),
        ("Nouveaux clients", Box::new(gagne), Box::new(Couple::ecart), "client"),
        ("Produits qui ne sont plus achetés", Box::new(|c: &Couple| !c.maintenant && !perdu(c)), Box::new(Couple::ecart), "produit"),
        ("Nouveaux produits achetés", Box::new(|c: &Couple| !c.avant && !gagne(c)), Box::new(Couple::ecart), "produit"),
        ("Quantités en baisse", Box::new(|c: &Couple| mesurable(c) && volume(c) < 0.0), Box::new(volume), "produit"),
        ("Quantités en hausse", Box::new(|c: &Couple| mesurable(c) && volume(c) > 0.0), Box::new(volume), "produit"),
        ("Évolution des tarifs", Box::new(detaille), Box::new(tarif), "produit"),
        ("Évolution des remises", Box::new(detaille), Box::new(remise), "produit"),
        ("Évolution des prix nets", Box::new(|c: &Couple| mesurable(c) && !detaille(c)), Box::new(|c: &Couple| c.ecart() - volume(c)), "produit"),
        ("Autres écarts, sans quantité exploitable", Box::new(|c: &Couple| suivi(c) && !mesurable(c)), Box::new(Couple::ecart), "produit"),
    ];
    let mut causes = Vec::new();
    for (libelle, masque, montant, nom) in &regles {
        let retenus: Vec<&Couple> = d.iter().filter(|c| masque(c)).collect();
        let total = somme_exacte(retenus.iter().map(|c| montant(c)));
        if total.abs() >= 0.005 {
            let signe = if total > 0.0 { 1.0 } else { -1.0 };
            let mut par_nom: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
            for c in &retenus {
                par_nom.entry(c.axe(nom)).or_default().push(montant(c) * signe);
            }
            let mut par_nom: Vec<(&str, f64)> = par_nom.into_iter().map(|(n, m)| (n, somme_exacte(m.into_iter()))).collect();
            par_nom.sort_by(|x, y| y.1.total_cmp(&x.1));
            let noms = par_nom.iter().filter(|(_, m)| *m > 0.0).take(3).map(|(n, _)| n.to_string()).collect();
            causes.push((*libelle, total, noms));
        }
    }
    causes.sort_by(|x, y| y.1.abs().total_cmp(&x.1.abs()));
    causes
}

/// Bilan des ventes et origine chiffrée de l'écart avec un an plus tôt, ou entre deux périodes citées.
fn analyse_ventes(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let titre = format!("Analyse des ventes{}", f.perimetre());
    let dimension = dimension_par_defaut(f, o);
    if !["client", "ville", "famille", "produit"].contains(&dimension.as_str()) {
        // La maquette lève une erreur ici (écart connu, voir reference/README.md).
        return Err(Erreur::Option("L'analyse des ventes se détaille par client, ville, famille ou produit.".into()));
    }
    let mut notes: Vec<String> = Vec::new();
    let mut f = f.clone();
    let avant = if !o.periodes.is_empty() {
        let mut p = o.periodes.clone();
        p.sort();
        let ((d0, e0), (d1, e1)) = (p[0], p[1]);
        f = Filtre { debut: d1, fin: e1, ..f };
        if ((e1 - d1).num_days() - (e0 - d0).num_days()).abs() > 3 {
            notes.push("**Attention :** les deux périodes n'ont pas la même durée.".into());
        }
        Filtre { debut: d0, fin: e0, ..f.clone() }
    } else {
        let mut avant = base.periode_precedente(&f)?;
        if avant.is_none() && !o.explicite {
            let an = douze_mois(base)?;
            f = Filtre { debut: an.debut, fin: an.fin, ..f };
            avant = base.periode_precedente(&f)?;
            notes.push("La période du filtre n'a pas d'équivalent un an plus tôt : calcul sur les 12 derniers mois.".into());
        }
        match avant {
            Some(a) => a,
            None => {
                let r = chiffre_affaires(base, &f)?;
                return Ok(Resultat::texte(titre, r.texte + " Comparaison impossible : la période dépasse un an, ou la base ne couvre pas \
                    la même période un an plus tôt."));
            }
        }
    };
    let (detail, causes) = causes_ecart(base, &f, &avant)?;
    if detail.is_empty() {
        return Ok(Resultat::texte(titre, aucune_vente(base, &f)? + &en_portefeuille(base, &f)?));
    }
    let (k, k0) = (base.indicateurs(&f)?, base.indicateurs(&avant)?);
    let ecart = k.ca - k0.ca;
    let mut blocs = Vec::new();
    if let Some(sens) = o.sens.as_deref().filter(|s| !s.is_empty()) {
        if ecart != 0.0 && (ecart < 0.0) != (sens == "baisse") {
            blocs.push(format!("Sur cette période, le CA n'est pas en {sens} : il {}.", if ecart > 0.0 { "progresse" } else { "recule" }));
        }
    }
    blocs.push(format!("**{}** facturés {}, contre {} {} : **{}**{}.", euros(k.ca), periode(&f), euros(k0.ca), periode(&avant),
                       euros(ecart), variation(k.ca, k0.ca).map(|e| format!(" ({})", pourcent(e))).unwrap_or_default()));
    // Un client qui s'est arrêté n'est pas un client qui commande moins.
    let fin = base.bornes()?.1;
    if f.client.len() == 1 && f.fin == fin {
        let mut g = Filtre::periode(f.debut, fin);
        g.client = f.client.clone();
        if let Some(derniere) = base.derniere_commande(&g)? {
            let arret = (fin - derniere).num_days();
            blocs.push(if arret >= 60 {
                format!("**Ce client n'a rien commandé depuis {arret} jours** (dernière commande le {}).", jour(derniere))
            } else {
                format!("Dernière commande le {}.", jour(derniere))
            });
        }
    }
    let visibles: Vec<&Cause> = causes.iter().filter(|c| c.1.abs() >= 0.5).collect();
    if !visibles.is_empty() {
        let lignes: Vec<String> = visibles.iter().map(|(libelle, montant, noms)| {
            let noms = if noms.is_empty() { String::new() } else { format!(" ({})", noms.iter().map(|n| sans_markdown(n)).collect::<Vec<_>>().join(", ")) };
            format!("- {libelle} : **{}{}**{noms}", if *montant > 0.0 { "+" } else { "" }, euros(*montant))
        }).collect();
        blocs.push(format!("**D'où vient l'écart**\n\n{}", lignes.join("\n")));
    }
    let rythme = |g: &Filtre| -> R<i64> {
        let (ou, v) = g.sql(true);
        Ok(base.ligne(&format!("SELECT count(DISTINCT commande) FROM ventes WHERE {ou} AND montant > 0"), &v, |r| r.get(0))?)
    };
    let (n, n0) = (rythme(&f)?, rythme(&avant)?);
    let mut faits = vec![format!("- Commandes facturées : {n}, contre {n0}")];
    if n > 0 && n0 > 0 {
        faits.push(format!("- CA par commande : {}, contre {}", euros(k.ca / n as f64), euros(k0.ca / n0 as f64)));
    }
    if let (Some(r), Some(r0)) = (k.remise, k0.remise) {
        faits.push(format!("- Remise moyenne : {}, contre {}", taux(r), taux(r0)));
    }
    if o.periodes.is_empty() {
        let (mois, avec_avant) = par_mois(base, &f)?;
        if !avec_avant {
            return Err(Erreur::Option("pas de période de comparaison pour les mois".into()));
        }
        let signe = if ecart >= 0.0 { 1.0 } else { -1.0 };
        let mut forts: Vec<(String, f64, f64)> = mois.lignes.iter().map(|l| {
            let (ca, ca0) = (reel(&l[1]).unwrap_or(0.0), reel(&l[2]).unwrap_or(0.0));
            (texte_de(&l[0]), (ca - ca0) * signe, ca - ca0)
        }).filter(|m| m.1 > 0.0).collect();
        forts.sort_by(|x, y| y.1.total_cmp(&x.1));
        forts.truncate(3);
        if mois.len() > 1 && !forts.is_empty() {
            let liste: Vec<String> = forts.iter().map(|(m, _, e)| {
                let m = NaiveDate::parse_from_str(m, "%Y-%m-%d").unwrap();
                format!("{} ({})", m.format("%m/%Y"), euros(*e))
            }).collect();
            faits.push(format!("- Mois où {} est la plus forte : {}", if ecart >= 0.0 { "la hausse" } else { "la baisse" }, liste.join(", ")));
        }
    }
    blocs.push(format!("**Ce qui a changé**\n\n{}", faits.join("\n")));
    blocs.extend(notes);
    let attente = en_portefeuille(base, &f)?;
    if !attente.trim().is_empty() {
        blocs.push(attente.trim().to_string());
    }
    blocs.push("Ces chiffres montrent où se fait l'écart. La raison, elle, est à demander au client.".into());

    let nom = nom_axe(&dimension);
    let mut groupes: BTreeMap<&str, [Vec<f64>; 5]> = BTreeMap::new();
    for c in &detail {
        let g = groupes.entry(c.axe(&dimension)).or_default();
        g[0].push(c.ca);
        g[1].push(c.ca0);
        g[2].push(c.ecart());
        g[3].extend(c.q);
        g[4].extend(c.q0);
    }
    let mut t = Tableau::new(&[nom, "CA", "CA avant", "Écart", "Quantité", "Quantité avant"]);
    for (n, g) in groupes {
        let mut ligne = vec![Value::String(n.to_string())];
        ligne.extend(g.into_iter().map(|v| nombre(somme_exacte(v.into_iter()))));
        t.lignes.push(ligne);
    }
    trier(&mut t, &[("Écart", ecart < 0.0), (nom, true)]);
    Ok(Resultat::avec(titre, blocs.join("\n\n"), t, &["barres", nom, "Écart"]))
}

// --- Fiches clients ---------------------------------------------------------------------

pub const INDEPENDANTS: &str = "Indépendants";
pub const NON_ATTRIBUE: &str = "Non attribué";

/// Vrai pour une valeur renseignée : ni vide, ni texte vide, ni zéro.
pub(crate) fn renseigne(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::Bool(b) => *b,
        _ => true,
    }
}

pub fn statut(derniere: Option<NaiveDate>, fin: NaiveDate) -> &'static str {
    match derniere.map(|d| (fin - d).num_days()) {
        None => "Prospect",
        Some(j) if j < 60 => "Actif",
        Some(j) if j < 180 => "À relancer",
        _ => "Inactif",
    }
}

pub(crate) fn date_de(v: &Value) -> Option<NaiveDate> {
    v.as_str().and_then(|d| NaiveDate::parse_from_str(&d[..d.len().min(10)], "%Y-%m-%d").ok())
}

/// Tous les clients et prospects, sur 12 mois. Le potentiel vaut pour tout le client :
/// seuls les filtres de client, de ville et de groupement s'appliquent. `position` : garder latitude et longitude.
pub fn liste_clients(base: &Base, f: &Filtre, position: bool) -> R<Tableau> {
    let an = douze_mois(base)?;
    let avant = base.periode_precedente(&an)?;
    let (ou, v) = Filtre { famille: vec![], produit: vec![], ..f.clone() }.sql(false);
    let mut valeurs: Vec<Box<dyn ToSql>> = vec![Box::new(an.debut), Box::new(an.fin), Box::new(avant.as_ref().map(|a| a.debut)),
                                               Box::new(avant.as_ref().map(|a| a.fin))];
    let (_, v2) = Filtre { famille: vec![], produit: vec![], ..f.clone() }.sql(false);
    valeurs.extend(v);
    valeurs.extend(v2);
    valeurs.push(Box::new(INDEPENDANTS));
    valeurs.push(Box::new(NON_ATTRIBUE));
    let mut t = base.requete(&format!(r#"
        WITH activite AS (
            SELECT client, arg_max(ville, date_vente) AS ville,
                   coalesce(sum(montant) FILTER (date_facture BETWEEN ? AND ?), 0)::DOUBLE AS ca,
                   coalesce(sum(montant) FILTER (date_facture BETWEEN ? AND ?), 0)::DOUBLE AS ancien,
                   coalesce(sum(montant) FILTER (date_facture IS NULL), 0)::DOUBLE AS attente,
                   max(date_vente) FILTER (montant > 0) AS derniere
            FROM commandes GROUP BY 1),
        retenus AS (
            SELECT client AS nom FROM commandes WHERE {ou}
            UNION SELECT client FROM (SELECT nom AS client, ville, coalesce(nullif(groupement, ''), '{INDEPENDANTS}') AS groupement,
                                             coalesce(nullif(commercial, ''), '{NON_ATTRIBUE}') AS commercial FROM clients) WHERE {ou})
        SELECT r.nom AS "Client", c.type AS "Type", coalesce(nullif(c.groupement, ''), ?) AS "Groupement",
               coalesce(nullif(c.commercial, ''), ?) AS "Commercial",
               coalesce(c.ville, a.ville) AS "Ville", c.contact AS "Contact",
               c.telephone AS "Téléphone", coalesce(a.ca, 0) AS "CA 12 mois", coalesce(a.ancien, 0) AS "CA 12 mois précédents",
               c.potentiel AS "Potentiel", coalesce(a.ca, 0) / nullif(c.potentiel, 0) * 100 AS "Potentiel atteint %",
               coalesce(a.attente, 0) AS "Carnet de commandes", a.derniere AS "Dernière commande",
               c.latitude AS "Latitude", c.longitude AS "Longitude"
        FROM retenus r LEFT JOIN activite a ON a.client = r.nom LEFT JOIN clients c ON c.nom = r.nom
        ORDER BY "CA 12 mois" DESC, 1"#), &valeurs)?;
    if avant.is_none() {
        t.retirer("CA 12 mois précédents");
    }
    let statuts = t.valeurs("Dernière commande").map(|d| Value::String(statut(date_de(d), an.fin).into())).collect();
    t.inserer(1, "Statut", statuts);
    if !position {
        t.retirer("Latitude");
        t.retirer("Longitude");
    }
    Ok(t)
}

/// Contenu de la fiche. La ville vient des commandes si la fiche ne la donne pas.
pub(crate) fn infos_client(base: &Base, nom: &str) -> R<BTreeMap<String, Value>> {
    let t = base.requete("SELECT * FROM clients WHERE nom = ?", &[Box::new(nom.to_string())])?;
    let mut infos: BTreeMap<String, Value> = t.colonnes.iter().enumerate()
        .map(|(i, c)| (c.clone(), t.lignes.first().map_or(Value::Null, |l| l[i].clone()))).collect();
    if !renseigne(&infos["groupement"]) {
        infos.insert("groupement".into(), Value::Null);
    }
    if !renseigne(&infos["ville"]) {
        let trouvee = base.requete("SELECT arg_max(ville, date_vente) FROM commandes WHERE client = ?", &[Box::new(nom.to_string())])?;
        let v = trouvee.lignes.first().map_or(Value::Null, |l| l[0].clone());
        infos.insert("ville".into(), if v.as_str() == Some("Non renseigné") { Value::Null } else { v });
    }
    infos.insert("nom".into(), Value::String(nom.into()));
    Ok(infos)
}

/// Coordonnées et potentiel d'un client, pour l'assistant.
fn fiche_client(base: &Base, f: &Filtre) -> R<Resultat> {
    if f.client.len() != 1 {
        return Ok(Resultat::texte("Fiche client", "Pour quel client ? Citez son nom dans la question."));
    }
    let i = infos_client(base, &f.client[0])?;
    let reunir = |champs: &[&str]| {
        let l: Vec<String> = champs.iter().filter(|c| renseigne(&i[**c])).map(|c| sans_markdown(&texte_de(&i[*c]))).collect();
        if l.is_empty() { "non renseigné".to_string() } else { l.join(", ") }
    };
    let ville = ["code_postal", "ville"].iter().filter(|c| renseigne(&i[**c])).map(|c| texte_de(&i[*c])).collect::<Vec<_>>().join(" ");
    let adresse: Vec<String> = [if renseigne(&i["adresse"]) { texte_de(&i["adresse"]) } else { String::new() }, ville]
        .into_iter().filter(|x| !x.is_empty()).map(|x| sans_markdown(&x)).collect();
    let adresse = if adresse.is_empty() { "non renseignée".to_string() } else { adresse.join(", ") };
    let potentiel = reel(&i["potentiel"]).filter(|p| *p != 0.0);
    let mut texte = [
        format!("- Type : {}", reunir(&["type"])),
        format!("- Groupement : {}", if renseigne(&i["groupement"]) { sans_markdown(&texte_de(&i["groupement"])) } else { "aucun, indépendant".into() }),
        format!("- Adresse : {adresse}"),
        format!("- Contact : {}", reunir(&["contact", "fonction"])),
        format!("- Téléphone : {}", reunir(&["telephone"])),
        format!("- E-mail : {}", reunir(&["email"])),
        format!("- Potentiel annuel : {}", potentiel.map_or("non renseigné".to_string(), euros)),
    ].join("\n");
    if let Some(p) = potentiel {
        let mut an = douze_mois(base)?;
        an.client = f.client.clone();
        let ca = base.indicateurs(&an)?.ca;
        texte += &format!(", atteint à {} ({} facturés sur 12 mois)", taux(ca / p * 100.0), euros(ca));
    }
    if renseigne(&i["commercial"]) {
        texte += &format!("\n- Commercial : {}", sans_markdown(&texte_de(&i["commercial"])));
    }
    if let Some(plafond) = reel(&i["plafond"]).filter(|p| *p != 0.0) {
        texte += &format!("\n- Encours autorisé : {}", euros(plafond));
    }
    let rivaux = base.requete("SELECT concurrent, gammes FROM concurrence WHERE client = ? ORDER BY client, rang",
                              &[Box::new(f.client[0].clone())])?;
    if !rivaux.est_vide() {
        let l: Vec<String> = rivaux.lignes.iter().map(|r| {
            sans_markdown(&texte_de(&r[0])) + &if renseigne(&r[1]) { format!(" ({})", sans_markdown(&texte_de(&r[1]))) } else { String::new() }
        }).collect();
        texte += &format!("\n- Concurrents : {}", l.join(" ; "));
    }
    Ok(Resultat::texte(format!("Fiche — {}", f.client[0]), texte))
}

/// Écart entre le potentiel annuel de la fiche et le CA des 12 derniers mois.
fn potentiel_clients(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let titre = format!("Potentiel des clients{}", f.perimetre());
    let mut t = liste_clients(base, f, false)?;
    let p = t.col("Potentiel");
    t.lignes.retain(|l| reel(&l[p]).is_some_and(|x| x > 0.0));
    if t.est_vide() {
        return Ok(Resultat::texte(titre, "Aucun potentiel renseigné dans les fiches de ces clients."));
    }
    t.choisir(&["Client", "Statut", "Potentiel", "CA 12 mois", "Potentiel atteint %"]);
    let reste = t.lignes.iter().map(|l| nombre((reel(&l[2]).unwrap_or(0.0) - reel(&l[3]).unwrap_or(0.0)).max(0.0))).collect();
    t.inserer(2, "Reste à prendre", reste);
    trier(&mut t, &[("Reste à prendre", false), ("Client", true)]);
    let texte = format!(
        "**{}** à prendre chez {} dont le potentiel est renseigné. Le plus gros écart : **{}**, {} facturés sur 12 mois pour un potentiel de {}.",
        euros(t.somme("Reste à prendre")), nb(t.len() as i64, "client"), texte_de(t.premiere("Client")),
        euros(reel(t.premiere("CA 12 mois")).unwrap_or(0.0)), euros(reel(t.premiere("Potentiel")).unwrap_or(0.0)));
    t.garder(o.limite.or(Some(10)).filter(|n| *n > 0));
    Ok(Resultat::avec(titre, texte, t, &["barres", "Client", "Reste à prendre"]))
}

// --- Fidélité de la clientèle ------------------------------------------------------------

struct Retention {
    avant: Filtre,
    anciens: usize,
    ca0: f64,
    ca_anciens: f64,
    taux: Option<f64>,
    gardes: usize,
    perdus: Vec<String>,
    ca_perdu: f64,
    nouveaux: Vec<String>,
    ca_nouveaux: f64,
}

/// Clients facturés sur les 12 mois d'avant, et ce qu'ils sont devenus sur les 12 derniers mois.
/// `None` si la base ne couvre pas les 24 mois. Les filtres de `f` s'appliquent, pas ses dates.
fn retention(base: &Base, f: &Filtre) -> R<Option<Retention>> {
    let an = douze_mois(base)?;
    let Some(avant) = base.periode_precedente(&an)? else { return Ok(None) };
    let (ou, v) = Filtre { debut: avant.debut, fin: an.fin, ..f.clone() }.sql(true);
    let mut valeurs: Vec<Box<dyn ToSql>> = vec![Box::new(an.debut), Box::new(avant.fin)];
    valeurs.extend(v);
    let t = base.requete(&format!(
        "SELECT client, coalesce(sum(montant) FILTER (date_vente >= ?), 0)::DOUBLE AS ca,
                coalesce(sum(montant) FILTER (date_vente <= ?), 0)::DOUBLE AS ca0
         FROM ventes WHERE {ou} GROUP BY 1"), &valeurs)?;
    let d: Vec<(String, f64, f64)> = t.lignes.iter().map(|l| (texte_de(&l[0]), reel(&l[1]).unwrap_or(0.0), reel(&l[2]).unwrap_or(0.0))).collect();
    let anciens: Vec<&(String, f64, f64)> = d.iter().filter(|x| x.2 > 0.0).collect();
    let mut perdus: Vec<&(String, f64, f64)> = anciens.iter().copied().filter(|x| x.1 <= 0.0).collect();
    let mut nouveaux: Vec<&(String, f64, f64)> = d.iter().filter(|x| x.1 > 0.0 && x.2 <= 0.0).collect();
    perdus.sort_by(|a, b| b.2.total_cmp(&a.2));
    nouveaux.sort_by(|a, b| b.1.total_cmp(&a.1));
    let ca0 = somme_exacte(anciens.iter().map(|x| x.2));
    let ca_anciens = somme_exacte(anciens.iter().map(|x| x.1));
    Ok(Some(Retention {
        avant,
        anciens: anciens.len(),
        ca0,
        ca_anciens,
        taux: (ca0 > 0.0).then(|| ca_anciens / ca0 * 100.0),
        gardes: anciens.iter().filter(|x| x.1 > 0.0).count(),
        ca_perdu: somme_exacte(perdus.iter().map(|x| x.2)),
        perdus: perdus.iter().map(|x| x.0.clone()).collect(),
        ca_nouveaux: somme_exacte(nouveaux.iter().map(|x| x.1)),
        nouveaux: nouveaux.iter().map(|x| x.0.clone()).collect(),
    }))
}

/// Clients groupés par année de première commande, et leur CA facturé chaque année. Puis la rétention sur 12 mois.
/// Les filtres s'appliquent (la première commande est alors la première dans ce périmètre), pas les dates.
fn cohortes(base: &Base, f: &Filtre) -> R<Resultat> {
    let titre = format!("Fidélité de la clientèle{}", f.perimetre());
    let (premiere, fin) = base.bornes()?;
    let (ou, _) = f.sql(false);
    let v = || f.sql(false).1;
    let debut = format!("SELECT client, year(min(date_vente)) AS cohorte FROM commandes WHERE {ou} AND montant > 0 GROUP BY 1");
    let mut deux = v();
    deux.extend(v());
    let df = base.requete(&format!(
        "WITH debut AS ({debut})
         SELECT d.cohorte, year(date_vente) AS annee, sum(montant)::DOUBLE AS ca FROM ventes JOIN debut d USING (client)
         WHERE {ou} GROUP BY 1, 2"), &deux)?;
    let taille = base.requete(&format!("SELECT cohorte, count(*) FROM ({debut}) GROUP BY 1"), &v())?;
    if df.est_vide() {
        return Ok(Resultat::texte(titre, aucune_vente(base, &Filtre { debut: premiere, fin, ..f.clone() })?));
    }
    let an = douze_mois(base)?;
    let (ou12, v12) = Filtre { debut: an.debut, fin: an.fin, ..f.clone() }.sql(true);
    let mut valeurs = v();
    valeurs.extend(v12);
    let actifs = base.requete(&format!(
        "SELECT d.cohorte, count(DISTINCT client) FROM ventes JOIN ({debut}) d USING (client)
         WHERE {ou12} AND montant > 0 GROUP BY 1"), &valeurs)?;
    let compte = |t: &Tableau| -> BTreeMap<i64, i64> {
        t.lignes.iter().map(|l| (l[0].as_i64().unwrap_or(0), l[1].as_i64().unwrap_or(0))).collect()
    };
    let (taille, actifs) = (compte(&taille), compte(&actifs));
    let mut ca: BTreeMap<i64, BTreeMap<i64, f64>> = BTreeMap::new();
    let mut annees: Vec<i64> = Vec::new();
    for l in &df.lignes {
        let (c, a) = (l[0].as_i64().unwrap_or(0), l[1].as_i64().unwrap_or(0));
        ca.entry(c).or_default().insert(a, reel(&l[2]).unwrap_or(0.0));
        annees.push(a);
    }
    annees.sort();
    annees.dedup();
    let colonne = |a: i64| {
        let partielle = a == fin.year() as i64 && fin < NaiveDate::from_ymd_opt(a as i32, 12, 31).unwrap();
        format!("CA {a}{}", if partielle { format!(" (au {})", fin.format("%d/%m")) } else { String::new() })
    };
    let mut colonnes = vec!["Première commande".to_string(), "Clients".into(), "Encore clients sur 12 mois".into()];
    colonnes.extend(annees.iter().map(|a| colonne(*a)));
    let mut table = Tableau { colonnes, lignes: Vec::new() };
    for (c, par_annee) in &ca {
        let libelle = if *c == premiere.year() as i64 { format!("{c} ou avant (début de la base)") } else { c.to_string() };
        let mut ligne = vec![Value::String(libelle), taille.get(c).copied().unwrap_or(0).into(), actifs.get(c).copied().unwrap_or(0).into()];
        ligne.extend(annees.iter().map(|a| nombre(par_annee.get(a).copied().unwrap_or(0.0))));
        table.lignes.push(ligne);
    }
    let mut blocs = Vec::new();
    match retention(base, f)? {
        Some(r) if r.anciens > 0 => {
            let mut texte = format!(
                "**Part du CA conservée : {}.** Les {} facturés {} ont acheté {} sur les 12 mois suivants, pour {} avant. ",
                r.taux.map(taux).unwrap_or_default(), nb(r.anciens as i64, "client"), periode(&r.avant), euros(r.ca_anciens), euros(r.ca0));
            if !r.perdus.is_empty() {
                texte += &format!("{} {} racheté, {} plus rien ({} de CA d'avant, surtout {}).",
                                  nb(r.gardes as i64, "client"), if r.gardes > 1 { "ont" } else { "a" }, nb(r.perdus.len() as i64, "client"),
                                  euros(r.ca_perdu), r.perdus.iter().take(3).map(|n| sans_markdown(n)).collect::<Vec<_>>().join(", "));
            } else {
                texte += "Tous ont racheté.";
            }
            if !r.nouveaux.is_empty() {
                texte += &format!(" En face, {} nouveaux ou revenus ont fait {} ({}{}).", nb(r.nouveaux.len() as i64, "client"),
                                  euros(r.ca_nouveaux), r.nouveaux.iter().take(3).map(|n| sans_markdown(n)).collect::<Vec<_>>().join(", "),
                                  if r.nouveaux.len() > 3 { "…" } else { "" });
            }
            blocs.push(texte);
            blocs.push("Au-dessus de 100 %, les clients gardés ont acheté davantage, assez pour compenser les clients perdus.".to_string());
        }
        _ => blocs.push("Il faut 24 mois de ventes dans la base pour mesurer la part du CA conservée d'une année sur l'autre.".into()),
    }
    if table.len() > 1 {
        let dernier = table.lignes.last().unwrap();
        blocs.push(format!("Le tableau suit chaque groupe de clients selon l'année de sa première commande. Clients arrivés en {} : {}, \
                            dont {} facturés sur les 12 derniers mois.", texte_de(&dernier[0]), nb(dernier[1].as_i64().unwrap_or(0), "client"),
                           dernier[2].as_i64().unwrap_or(0)));
    }
    blocs.push(format!("Les clients du début de la base ({}) peuvent être plus anciens : la base ne dit pas quand ils sont arrivés.", premiere.year()));
    Ok(Resultat::avec(titre, blocs.join("\n\n"), table, &[]))
}
