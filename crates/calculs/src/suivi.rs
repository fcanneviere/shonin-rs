//! Suivi du commercial (`suivi.py` de la maquette) : visites et comptes rendus, couverture des gros clients, prospects.

use std::collections::{BTreeMap, BTreeSet};

use base::tableau::{date, nombre, reel, somme_exacte};
use base::{Base, Filtre, Tableau, ToSql, du_au, euros, jour, nb, pourcent, taux};
use chrono::{Duration, NaiveDate};
use serde_json::Value;

use crate::analyses::{NON_ATTRIBUE, date_de, liste_clients, sans_markdown, texte_de, trier, variation};
use crate::competences::segments;
use crate::{Options, R, Resultat};

pub const SANS_VISITE: i64 = 90;
pub const RELANCE_PROSPECT: i64 = 30;
pub const COUVERTURE: i64 = 60;
/// % du CA : les plus gros clients qui le font ensemble.
pub const GROS_CLIENTS: f64 = 80.0;
/// Jours : clients visités ou non sur cette durée, et leurs ventes face à un an plus tôt.
pub const FENETRE_VISITES: i64 = 90;
/// Clients, au moins, dans chaque groupe pour comparer visités et non visités.
pub const GROUPE_MIN: usize = 3;
/// Prospects gagnés ou perdus, au moins, pour donner un taux de transformation.
pub const TRANSFORMATION_MIN: usize = 3;
pub const ETAPES: [&str; 5] = ["À contacter", "Contacté", "Rendez-vous", "Offre faite", "Perdu"];

#[derive(Debug, Clone)]
pub struct Visite {
    pub id: i64,
    pub client: String,
    pub date: NaiveDate,
    pub genre: String,
    pub contact: Option<String>,
    pub compte_rendu: Option<String>,
    pub action: Option<String>,
    pub echeance: Option<NaiveDate>,
    pub action_faite: bool,
    /// Le commercial qui a fait la visite, sinon celui du client dans sa fiche.
    pub par: String,
    /// Faite (compte rendu écrit), Prévue (à venir) ou Compte rendu à écrire.
    pub etat: &'static str,
}

fn texte_ou_rien(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(String::from)
}

/// Visites, la plus récente d'abord. `f` : filtres de client, de ville, de groupement et de commercial, et dates si `avec_dates`.
pub fn visites(base: &Base, f: Option<&Filtre>, avec_dates: bool, aujourdhui: NaiveDate) -> R<Vec<Visite>> {
    let t = base.requete(&format!(
        "SELECT v.id, v.client, v.date_visite, v.type, v.contact, v.compte_rendu, v.action, v.echeance, v.action_faite,
                coalesce(nullif(v.commercial, ''), nullif(c.commercial, ''), '{NON_ATTRIBUE}')
         FROM visites v LEFT JOIN clients c ON c.nom = v.client ORDER BY date_visite DESC, id DESC"), &[])?;
    let mut l: Vec<Visite> = t.lignes.iter().map(|r| {
        let d = date_de(&r[2]).unwrap();
        let compte_rendu = texte_ou_rien(&r[5]);
        let etat = if compte_rendu.is_some() { "Faite" } else if d >= aujourdhui { "Prévue" } else { "Compte rendu à écrire" };
        Visite {
            id: r[0].as_i64().unwrap_or(0), client: texte_de(&r[1]), date: d, genre: texte_de(&r[3]), contact: texte_ou_rien(&r[4]),
            compte_rendu, action: texte_ou_rien(&r[6]), echeance: date_de(&r[7]), action_faite: r[8].as_bool().unwrap_or(false),
            par: texte_de(&r[9]), etat,
        }
    }).collect();
    if let Some(f) = f {
        if !f.client.is_empty() || !f.ville.is_empty() || !f.groupement.is_empty() {
            let clients: BTreeSet<String> =
                liste_clients(base, &Filtre { commercial: vec![], ..f.clone() }, false)?.valeurs("Client").map(texte_de).collect();
            l.retain(|v| clients.contains(&v.client));
        }
        if !f.commercial.is_empty() {
            l.retain(|v| f.commercial.contains(&v.par));
        }
        if avec_dates {
            l.retain(|v| f.debut <= v.date && v.date <= f.fin);
        }
    }
    Ok(l)
}

/// Mêmes colonnes que l'import des visites : un export se réimporte sur un autre poste.
fn tableau_visites(l: &[&Visite]) -> Tableau {
    let mut t = Tableau::new(&["Visite du", "Client", "Type", "Contact", "État", "Compte rendu", "Action à suivre", "Échéance",
                               "Action faite", "Commercial"]);
    let texte = |s: &Option<String>| s.clone().map_or(Value::Null, Value::String);
    t.lignes = l.iter().map(|v| vec![
        date(v.date), Value::String(v.client.clone()), Value::String(v.genre.clone()), texte(&v.contact), Value::String(v.etat.into()),
        texte(&v.compte_rendu), texte(&v.action), v.echeance.map_or(Value::Null, date), Value::Bool(v.action_faite),
        if v.par == NON_ATTRIBUE { Value::Null } else { Value::String(v.par.clone()) },
    ]).collect();
    t
}

/// Visites faites : celles qui ont un compte rendu.
pub fn historique_visites(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let titre = format!("Historique des visites{}", f.perimetre());
    let quand = if o.explicite { format!(" {}", du_au(f.debut, f.fin)) } else { String::new() };
    let toutes = visites(base, Some(f), o.explicite, o.aujourdhui())?;
    let faites: Vec<&Visite> = toutes.iter().filter(|v| v.etat == "Faite").collect();
    let a_ecrire = toutes.iter().filter(|v| v.etat == "Compte rendu à écrire").count();
    let note = if a_ecrire > 0 {
        let pl = a_ecrire > 1;
        format!(" {} sans compte rendu ne {} pas comptée{}.", nb(a_ecrire as i64, "visite"), if pl { "sont" } else { "est" }, if pl { "s" } else { "" })
    } else {
        String::new()
    };
    if faites.is_empty() {
        return Ok(Resultat::texte(titre, format!("Aucune visite enregistrée{quand}.{note}")));
    }
    let clients: BTreeSet<&str> = faites.iter().map(|v| v.client.as_str()).collect();
    let gardees: Vec<&Visite> = match o.limite.filter(|n| *n > 0) {
        Some(n) => faites.iter().copied().take(n).collect(),
        None => faites.clone(),
    };
    let mut blocs = vec![format!("**{}**{quand}, chez {}. La plus récente : {}.{note}", nb(faites.len() as i64, "visite"),
                                 nb(clients.len() as i64, "client"), jour(gardees[0].date))];
    for v in gardees.iter().take(3) {
        let contact = v.contact.as_ref().map(|c| format!(", avec {}", sans_markdown(c))).unwrap_or_default();
        let suite = v.action.as_ref().map(|a| {
            let echeance = v.echeance.map(|e| format!(", pour le {}", jour(e))).unwrap_or_default();
            format!("  \n*Action :* {} ({})", sans_markdown(a), if v.action_faite { "faite".to_string() } else { format!("à faire{echeance}") })
        }).unwrap_or_default();
        blocs.push(format!("**{} — {}** ({}{contact})  \n{}{suite}", jour(v.date), sans_markdown(&v.client), v.genre.to_lowercase(),
                           sans_markdown(v.compte_rendu.as_deref().unwrap_or(""))));
    }
    Ok(Resultat::avec(titre, blocs.join("\n\n"), tableau_visites(&gardees), &[]))
}

/// Dernière visite faite et première visite prévue de chaque client.
fn reperes_visites(l: &[Visite]) -> (BTreeMap<&str, NaiveDate>, BTreeMap<&str, NaiveDate>) {
    let (mut derniere, mut prevue) = (BTreeMap::new(), BTreeMap::new());
    for v in l {
        if v.etat == "Faite" {
            let d = derniere.entry(v.client.as_str()).or_insert(v.date);
            *d = (*d).max(v.date);
        } else if v.etat == "Prévue" {
            let d = prevue.entry(v.client.as_str()).or_insert(v.date);
            *d = (*d).min(v.date);
        }
    }
    (derniere, prevue)
}

/// Clients et prospects sans visite faite depuis `jours`, les plus gros d'abord.
pub fn clients_a_visiter(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let jours = o.jours.filter(|j| *j != 0).unwrap_or(SANS_VISITE);
    let titre = format!("Clients sans visite depuis {jours} jours{}", f.perimetre());
    let mut t = liste_clients(base, f, false)?;
    t.choisir(&["Client", "Statut", "Ville", "CA 12 mois", "Potentiel", "Dernière commande"]);
    let aujourdhui = o.aujourdhui();
    let v = visites(base, None, false, aujourdhui)?;
    let (derniere, prevue) = reperes_visites(&v);
    let segment: BTreeMap<String, &str> = segments(base, f)?.into_iter().map(|s| (s.client, s.segment)).collect();
    let clients: Vec<String> = t.valeurs("Client").map(texte_de).collect();
    t.inserer(1, "Dernière visite", clients.iter().map(|c| derniere.get(c.as_str()).map_or(Value::Null, |d| date(*d))).collect());
    t.inserer(2, "Visite prévue", clients.iter().map(|c| prevue.get(c.as_str()).map_or(Value::Null, |d| date(*d))).collect());
    t.inserer(3, "Segment", clients.iter().map(|c| Value::String(segment.get(c).copied().unwrap_or("Prospect").into())).collect());
    let limite = aujourdhui - Duration::days(jours);
    let i = t.col("Dernière visite");
    t.lignes.retain(|l| date_de(&l[i]).is_none_or(|d| d <= limite));
    if t.est_vide() {
        return Ok(Resultat::texte(titre, format!("Tous ces clients ont été visités depuis moins de {jours} jours.")));
    }
    let jamais = t.valeurs("Dernière visite").filter(|d| d.is_null()).count();
    let vu = date_de(t.premiere("Dernière visite")).map_or("jamais visité".to_string(), |d| format!("dernière visite le {}", jour(d)));
    let texte = format!("**{}** sans visite depuis {jours} jours ou plus{}. Le plus important : **{}**, {} facturés sur 12 mois, {vu}.",
                        nb(t.len() as i64, "client"),
                        if jamais > 0 { format!(", dont {jamais} sans aucune visite enregistrée") } else { String::new() },
                        sans_markdown(&texte_de(t.premiere("Client"))), euros(reel(t.premiere("CA 12 mois")).unwrap_or(0.0)));
    t.garder(o.limite.filter(|n| *n > 0));
    Ok(Resultat::avec(titre, texte, t, &["barres", "Client", "CA 12 mois"]))
}

/// Les gros clients sont-ils vus ? Et les clients visités achètent-ils plus, sur un an, que les autres ?
/// Les filtres de client, de ville et de groupement s'appliquent ; les dates, non.
pub fn couverture_visites(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let jours = o.jours.filter(|j| *j != 0).unwrap_or(COUVERTURE);
    let titre = format!("Couverture des gros clients{}", f.perimetre());
    let mut t = liste_clients(base, f, false)?;
    let c = t.col("CA 12 mois");
    t.lignes.retain(|l| reel(&l[c]).is_some_and(|x| x > 0.0));
    if t.est_vide() {
        return Ok(Resultat::texte(titre, "Aucun client facturé sur les 12 derniers mois."));
    }
    trier(&mut t, &[("CA 12 mois", false), ("Client", true)]);
    let total = t.somme("CA 12 mois");
    // Jusqu'au client qui fait passer le seuil.
    let (mut cumul, mut parts, mut n) = (0.0, Vec::new(), 0);
    for l in &t.lignes {
        if cumul / total * 100.0 >= GROS_CLIENTS {
            break;
        }
        cumul += reel(&l[c]).unwrap_or(0.0);
        parts.push(cumul / total * 100.0);
        n += 1;
    }
    t.lignes.truncate(n);
    let aujourdhui = o.aujourdhui();
    let v = visites(base, None, false, aujourdhui)?;
    let (derniere, _) = reperes_visites(&v);
    let clients: Vec<String> = t.valeurs("Client").map(texte_de).collect();
    let dernieres: Vec<Option<NaiveDate>> = clients.iter().map(|c| derniere.get(c.as_str()).copied()).collect();
    let seuil = aujourdhui - Duration::days(jours);
    let vu: Vec<bool> = dernieres.iter().map(|d| d.is_some_and(|d| d >= seuil)).collect();
    let vus = vu.iter().filter(|x| **x).count();
    let mut blocs = vec![format!("**{} des gros clients vus depuis {jours} jours** : {vus} sur {}. Ces {} font ensemble {GROS_CLIENTS:.0} % du CA \
                                  des 12 derniers mois.", taux(vus as f64 / n as f64 * 100.0), n, nb(n as i64, "client"))];
    let oublies: Vec<usize> = (0..n).filter(|&i| !vu[i]).collect();
    if !oublies.is_empty() {
        let l: Vec<String> = oublies.iter().take(5).map(|&i| format!("{} ({}, {}", sans_markdown(&clients[i]),
            euros(reel(&t.lignes[i][c]).unwrap_or(0.0)),
            dernieres[i].map_or("aucune visite enregistrée)".to_string(), |d| format!("dernière visite le {})", jour(d))))).collect();
        blocs.push(format!("**Pas vus** : {}{}", l.join(", "),
                           if oublies.len() > 5 { format!(", et {} autres.", oublies.len() - 5) } else { ".".into() }));
    }
    // Visités ou non sur la fenêtre, et l'évolution de leurs achats sur un an.
    let fin = base.bornes()?.1;
    let fenetre = Filtre { debut: fin - Duration::days(FENETRE_VISITES - 1), fin, famille: vec![], produit: vec![], ..f.clone() };
    if let Some(avant) = base.periode_precedente(&fenetre)? {
        let (ou, val) = Filtre { debut: avant.debut, ..fenetre.clone() }.sql(true);
        let mut valeurs: Vec<Box<dyn ToSql>> = vec![Box::new(fenetre.debut), Box::new(avant.fin)];
        valeurs.extend(val);
        let ventes = base.requete(&format!(
            "SELECT client, coalesce(sum(montant) FILTER (date_vente >= ?), 0)::DOUBLE, coalesce(sum(montant) FILTER (date_vente <= ?), 0)::DOUBLE
             FROM ventes WHERE {ou} GROUP BY 1"), &valeurs)?;
        let dans: BTreeSet<&str> = v.iter().filter(|x| x.etat == "Faite" && fenetre.debut <= x.date && x.date <= fenetre.fin)
            .map(|x| x.client.as_str()).collect();
        let (mut oui, mut non): (Vec<(f64, f64)>, Vec<(f64, f64)>) = (vec![], vec![]);
        for l in &ventes.lignes {
            let (ca, ca0) = (reel(&l[1]).unwrap_or(0.0), reel(&l[2]).unwrap_or(0.0));
            if ca0 > 0.0 {
                if dans.contains(texte_de(&l[0]).as_str()) { oui.push((ca, ca0)) } else { non.push((ca, ca0)) }
            }
        }
        if oui.len() >= GROUPE_MIN && non.len() >= GROUPE_MIN {
            let evolution = |g: &[(f64, f64)]| {
                variation(somme_exacte(g.iter().map(|x| x.0)), somme_exacte(g.iter().map(|x| x.1))).map(pourcent).unwrap_or_default()
            };
            blocs.push(format!("**Visités ou non**, {} : les {} sont à **{}** sur un an, les {} autres à **{}**. On visite souvent les clients \
                                qui vont bien, ou ceux qui inquiètent : l'écart ne prouve pas l'effet des visites.",
                               du_au(fenetre.debut, fenetre.fin), nb(oui.len() as i64, "client visité"), evolution(&oui), non.len(), evolution(&non)));
        }
    }
    blocs.push(format!("Une visite compte quand son compte rendu est écrit. Les visites sont comptées jusqu'à aujourd'hui, les ventes jusqu'à la \
                        dernière date de la base ({}).", jour(fin)));
    let colonne_vu = format!("Vu depuis {jours} jours");
    t.ajouter("Dernière visite", dernieres.iter().map(|d| d.map_or(Value::Null, date)).collect());
    t.ajouter("Part cumulée %", parts.into_iter().map(nombre).collect());
    t.ajouter(&colonne_vu, vu.into_iter().map(Value::Bool).collect());
    t.choisir(&["Client", "Statut", "Ville", "CA 12 mois", "Part cumulée %", "Dernière visite", &colonne_vu]);
    Ok(Resultat::avec(titre, blocs.join("\n\n"), t, &[]))
}

// --- Prospects ------------------------------------------------------------------------

struct Transformation {
    gagnes: usize,
    perdus: usize,
    offres: usize,
    montant_offres: f64,
    offres_chiffrees: usize,
    gain: Option<f64>,
    cycle: Option<f64>,
    montant_moyen: Option<f64>,
    rythme: Option<f64>,
}

fn mediane(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

/// Prospects suivis depuis leur première étape enregistrée : gagnés (une commande après), perdus, en cours.
/// Taux de transformation : gagnés ÷ (gagnés + perdus). Cycle : jours de la première étape à la première commande, en médiane.
fn transformation(base: &Base) -> R<Transformation> {
    let h = base.requete("SELECT client, min(date_etape) FROM etapes GROUP BY 1", &[])?;
    let premieres: BTreeMap<String, NaiveDate> = base.requete("SELECT client, min(date_vente) FROM commandes WHERE montant > 0 GROUP BY 1", &[])?
        .lignes.iter().filter_map(|l| Some((texte_de(&l[0]), date_de(&l[1])?))).collect();
    let fiches: BTreeMap<String, (Option<String>, Option<f64>)> = base.requete("SELECT nom, etape, montant_offre FROM clients", &[])?
        .lignes.iter().map(|l| (texte_de(&l[0]), (l[1].as_str().map(String::from), reel(&l[2])))).collect();
    let (mut gagnes, mut perdus): (BTreeMap<String, i64>, Vec<String>) = (BTreeMap::new(), vec![]);
    for l in &h.lignes {
        let (client, entree) = (texte_de(&l[0]), date_de(&l[1]).unwrap());
        match premieres.get(&client) {
            Some(p) if *p >= entree => {
                gagnes.insert(client, (*p - entree).num_days());
            }
            None if fiches.get(&client).and_then(|f| f.0.as_deref()) == Some("Perdu") => perdus.push(client),
            _ => {}
        }
    }
    let offres: Vec<Option<f64>> = fiches.iter()
        .filter(|(nom, (etape, _))| matches!(etape.as_deref(), Some("Rendez-vous" | "Offre faite")) && !premieres.contains_key(*nom))
        .map(|(_, (_, m))| *m).collect();
    let montants: Vec<f64> = gagnes.keys().filter_map(|c| fiches.get(c).and_then(|f| f.1)).filter(|m| *m != 0.0).collect();
    let clos = gagnes.len() + perdus.len();
    let gain = (clos >= TRANSFORMATION_MIN).then(|| gagnes.len() as f64 / clos as f64 * 100.0);
    let cycle = mediane(gagnes.values().map(|d| *d as f64).collect());
    let montant_moyen = (!montants.is_empty()).then(|| montants.iter().sum::<f64>() / montants.len() as f64);
    let rythme = match (gain, montant_moyen, cycle) {
        (Some(g), Some(m), Some(c)) if m != 0.0 && !offres.is_empty() => Some(offres.len() as f64 * g / 100.0 * m / c.max(1.0) * 30.0),
        _ => None,
    };
    Ok(Transformation {
        gagnes: gagnes.len(), perdus: perdus.len(), offres: offres.len(),
        montant_offres: offres.iter().map(|m| m.unwrap_or(0.0)).sum(),
        offres_chiffrees: offres.iter().filter(|m| m.is_some_and(|m| m != 0.0)).count(),
        gain, cycle, montant_moyen, rythme,
    })
}

fn texte_transformation(t: &Transformation) -> String {
    let mut morceaux = Vec::new();
    if t.offres > 0 {
        let chiffre = format!(", pour **{}**{}", euros(t.montant_offres),
                              if t.offres_chiffrees < t.offres { format!(" (montant connu pour {})", t.offres_chiffrees) } else { String::new() });
        morceaux.push(format!("**Affaires en cours** (rendez-vous ou offre faite) : {}{}.", t.offres, if t.offres_chiffrees > 0 { chiffre } else { String::new() }));
    }
    let Some(gain) = t.gain else {
        morceaux.push(format!("Taux de transformation : il faut au moins {TRANSFORMATION_MIN} prospects gagnés ou perdus depuis l'enregistrement \
                               de leurs étapes ({} pour l'instant).", t.gagnes + t.perdus));
        return morceaux.join(" ");
    };
    morceaux.push(format!("**Taux de transformation : {}** ({} devenus clients, {} perdus).", taux(gain), nb(t.gagnes as i64, "prospect"), t.perdus));
    if let Some(c) = t.cycle {
        morceaux.push(format!("De la première étape à la première commande : **{c:.0} jours** en médiane."));
    }
    if let (Some(r), Some(m), Some(c)) = (t.rythme, t.montant_moyen, t.cycle) {
        morceaux.push(format!("À ce rythme, les affaires en cours rapportent environ **{} de nouvelles offres gagnées par mois** \
                               ({} affaires × {} × {} par offre gagnée ÷ {c:.0} jours). C'est un ordre de grandeur, pas une prévision.",
                              euros(r), t.offres, taux(gain), euros(m)));
    }
    morceaux.join(" ")
}

/// Prospects (jamais commandé) par étape, avec leurs contacts. À relancer : pas perdu, aucun contact depuis `jours`,
/// et rien de prévu (ni visite, ni action datée à venir).
pub fn prospects(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let jours = o.jours.filter(|j| *j != 0).unwrap_or(RELANCE_PROSPECT);
    let titre = format!("Prospects{}", f.perimetre());
    let mut t = liste_clients(base, f, false)?;
    let s = t.col("Statut");
    t.lignes.retain(|l| l[s].as_str() == Some("Prospect"));
    t.choisir(&["Client", "Type", "Ville", "Contact", "Téléphone", "Potentiel"]);
    if t.est_vide() {
        let tr = transformation(base)?;
        let suite = if tr.gagnes + tr.perdus > 0 { format!("\n\n{}", texte_transformation(&tr)) } else { String::new() };
        return Ok(Resultat::texte(titre, format!("Aucun prospect : tous ces clients ont déjà commandé. Un prospect est un client qui a une fiche \
                                                  mais aucune commande. Créez sa fiche par l'import des fiches clients.{suite}")));
    }
    let fiches: BTreeMap<String, (Value, Value)> = base.requete("SELECT nom, etape, montant_offre FROM clients", &[])?
        .lignes.into_iter().map(|l| (texte_de(&l[0]), (l[1].clone(), l[2].clone()))).collect();
    let depuis: BTreeMap<String, Value> = base.requete("SELECT client, max(date_etape) FROM etapes GROUP BY 1", &[])?
        .lignes.into_iter().map(|l| (texte_de(&l[0]), l[1].clone())).collect();
    let aujourdhui = o.aujourdhui();
    let v = visites(base, None, false, aujourdhui)?;
    // Actions ouvertes à venir : la plus urgente de chaque client.
    let mut ouvertes: Vec<&Visite> = v.iter().filter(|x| x.action.is_some() && !x.action_faite && x.echeance.is_some_and(|e| e >= aujourdhui)).collect();
    ouvertes.sort_by_key(|x| x.echeance);
    let mut action: BTreeMap<&str, &Visite> = BTreeMap::new();
    for x in ouvertes {
        action.entry(x.client.as_str()).or_insert(x);
    }
    let (dernier, prochaine) = reperes_visites(&v);
    let contacts = |c: &str| v.iter().filter(|x| x.etat == "Faite" && x.client == c).count() as i64;

    let clients: Vec<String> = t.valeurs("Client").map(texte_de).collect();
    let etape = |c: &str| fiches.get(c).map_or(Value::Null, |f| f.0.clone());
    t.inserer(1, "Étape", clients.iter().map(|c| etape(c)).collect());
    t.inserer(2, "Étape depuis", clients.iter().map(|c| depuis.get(c).cloned().unwrap_or(Value::Null)).collect());
    t.ajouter("Montant de l'offre", clients.iter().map(|c| fiches.get(c).map_or(Value::Null, |f| f.1.clone())).collect());
    t.ajouter("Contacts", clients.iter().map(|c| contacts(c).into()).collect());
    t.ajouter("Dernier contact", clients.iter().map(|c| dernier.get(c.as_str()).map_or(Value::Null, |d| date(*d))).collect());
    t.ajouter("Visite prévue", clients.iter().map(|c| prochaine.get(c.as_str()).map_or(Value::Null, |d| date(*d))).collect());
    t.ajouter("Action à suivre", clients.iter().map(|c| action.get(c.as_str()).and_then(|x| x.action.clone()).map_or(Value::Null, Value::String)).collect());
    t.ajouter("Échéance", clients.iter().map(|c| action.get(c.as_str()).and_then(|x| x.echeance).map_or(Value::Null, date)).collect());
    let limite = aujourdhui - Duration::days(jours);
    let relancer: Vec<Value> = clients.iter().map(|c| {
        let perdu = etape(c).as_str() == Some("Perdu");
        let contact_ancien = dernier.get(c.as_str()).is_none_or(|d| *d <= limite);
        Value::Bool(!perdu && !prochaine.contains_key(c.as_str()) && !action.contains_key(c.as_str()) && contact_ancien)
    }).collect();
    t.inserer(3, "À relancer", relancer);
    // Le plus avancé d'abord, les perdus à la fin ; à étape égale, le plus gros potentiel.
    let rang = |e: &Value| -> i64 {
        match e.as_str() {
            Some("Perdu") => ETAPES.len() as i64,
            Some(x) => ETAPES[..4].iter().rev().position(|y| *y == x).map_or(ETAPES.len() as i64 - 1, |i| i as i64),
            None => ETAPES.len() as i64 - 1,
        }
    };
    let rangs: Vec<Value> = t.valeurs("Étape").map(|e| rang(e).into()).collect();
    t.ajouter("rang", rangs);
    trier(&mut t, &[("rang", true), ("Potentiel", false), ("Client", true)]);
    t.retirer("rang");

    let (ie, ip, ir) = (t.col("Étape"), t.col("Potentiel"), t.col("À relancer"));
    let actifs: Vec<&Vec<Value>> = t.lignes.iter().filter(|l| l[ie].as_str() != Some("Perdu")).collect();
    let mut compte: BTreeMap<String, usize> = BTreeMap::new();
    for l in &t.lignes {
        *compte.entry(l[ie].as_str().unwrap_or("sans étape").to_string()).or_default() += 1;
    }
    let ordre = ["Offre faite", "Rendez-vous", "Contacté", "À contacter", "sans étape", "Perdu"];
    let detail: Vec<String> = ordre.iter().filter_map(|e| compte.get(*e).map(|n| format!("{} : {n}", e.to_lowercase()))).collect();
    let potentiel = somme_exacte(actifs.iter().filter_map(|l| reel(&l[ip])));
    let mut blocs = vec![format!("**{}** en cours{}. Par étape : {}.", nb(actifs.len() as i64, "prospect"),
                                 if potentiel != 0.0 { format!(", pour **{}** de potentiel annuel", euros(potentiel)) } else { String::new() },
                                 detail.join(", "))];
    let a_relancer: Vec<&Vec<Value>> = t.lignes.iter().filter(|l| l[ir].as_bool() == Some(true)).collect();
    match a_relancer.first() {
        None => blocs.push(format!("Aucun prospect à relancer : chacun a un contact depuis moins de {jours} jours, ou une suite prévue.")),
        Some(p) => {
            let vu = date_de(&p[t.col("Dernier contact")]).map_or("aucun contact enregistré".to_string(), |d| format!("dernier contact le {}", jour(d)));
            let etape = p[ie].as_str().map_or("sans étape".to_string(), |e| e.to_lowercase());
            blocs.push(format!("**{} à relancer** : aucun contact depuis {jours} jours ou plus, et rien de prévu. Le premier : **{}** ({etape}, {vu}).",
                               nb(a_relancer.len() as i64, "prospect"), sans_markdown(&texte_de(&p[0]))));
        }
    }
    blocs.push(texte_transformation(&transformation(base)?));
    blocs.push("Contacts : visites et appels faits, comptés d'après les comptes rendus. Un prospect se gagne souvent après plusieurs relances. \
                L'étape et le montant de l'offre se changent avec le bouton Modifier de la fiche ; chaque changement d'étape est daté. \
                L'étape ne sert plus dès la première commande. Le taux de transformation porte sur tous les prospects suivis, quels que soient les filtres."
        .into());
    Ok(Resultat::avec(titre, blocs.join("\n\n"), t, &[]))
}
