//! Suivi du commercial (`suivi.py` de la maquette) : visites et comptes rendus, couverture des gros clients, prospects.

use std::collections::{BTreeMap, BTreeSet};

use base::tableau::{date, nombre, reel, somme_exacte};
use base::{Base, Filtre, Tableau, ToSql, du_au, euros, il_y_a_un_an, jour, nb, pourcent, taux, unites};
use chrono::{Duration, NaiveDate};
use serde_json::Value;

use crate::analyses::{NON_ATTRIBUE, date_de, douze_mois, encours, periode_courte, liste_clients, sans_markdown, texte_de, trier, variation};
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

// --- Encours et impayés -------------------------------------------------------------------

/// Date de l'échéancier importé : les retards sont comptés à cette date.
pub fn situation(base: &Base) -> R<Option<NaiveDate>> {
    let t = base.requete("SELECT valeur FROM parametres WHERE cle = 'encours_au'", &[])?;
    Ok(t.lignes.first().and_then(|l| l[0].as_str()).and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()))
}

/// Par client : encours (tout ce qui reste dû), échu (échéance passée à la date de la situation), retard et plafond.
/// `f` : filtres de client, de ville, de groupement et de commercial.
pub fn comptes(base: &Base, f: Option<&Filtre>) -> R<Tableau> {
    let jour_ = situation(base)?;
    let v: Vec<Box<dyn ToSql>> = (0..5).map(|_| Box::new(jour_) as Box<dyn ToSql>).collect();
    let mut t = base.requete(r#"
        SELECT f.client AS "Client", sum(montant)::DOUBLE AS "Encours", coalesce(sum(montant) FILTER (echeance < ?), 0)::DOUBLE AS "Échu",
               count(*) FILTER (echeance < ? AND montant > 0) AS "Factures échues",
               max(date_diff('day', echeance, ?::DATE)) FILTER (echeance < ? AND montant > 0) AS "Retard (jours)",
               min(echeance) FILTER (echeance < ? AND montant > 0) AS "Plus ancienne échéance",
               any_value(c.plafond) AS "Encours autorisé"
        FROM factures f LEFT JOIN clients c ON c.nom = f.client GROUP BY 1 ORDER BY 3 DESC, 2 DESC, 1"#, &v)?;
    if let Some(f) = f.filter(|f| !(f.client.is_empty() && f.ville.is_empty() && f.groupement.is_empty() && f.commercial.is_empty())) {
        let gardes: BTreeSet<String> = liste_clients(base, f, false)?.valeurs("Client").map(texte_de).collect();
        let c = t.col("Client");
        t.lignes.retain(|l| gardes.contains(&texte_de(&l[c])));
    }
    let (e, p) = (t.col("Encours"), t.col("Encours autorisé"));
    let depassement = t.lignes.iter().map(|l| match (reel(&l[e]), reel(&l[p])) {
        (Some(x), Some(y)) if x > y => nombre(x - y),
        _ => Value::Null,
    }).collect();
    t.ajouter("Dépassement", depassement);
    Ok(t)
}

pub fn phrase_situation(base: &Base, aujourdhui: NaiveDate) -> R<String> {
    let Some(jour_) = situation(base)? else { return Ok(String::new()) };
    let mut texte = format!("Situation des comptes au {}.", jour(jour_));
    if (aujourdhui - jour_).num_days() > 7 {
        texte += " Elle date de plus d'une semaine : importez l'échéancier du jour (Importer > Encours clients).";
    }
    Ok(texte)
}

/// Ce qui doit être réglé avant de vendre : impayés, encours au-delà du plafond, incidents ouverts.
pub fn alertes_client(base: &Base, client: &str) -> R<Vec<String>> {
    let mut points = Vec::new();
    let mut f = Filtre::periode(NaiveDate::MIN, NaiveDate::MAX);
    f.client = vec![client.to_string()];
    let c = comptes(base, Some(&f))?;
    if let Some(l) = c.lignes.first() {
        let x = |nom: &str| &l[c.col(nom)];
        if reel(x("Échu")).unwrap_or(0.0) > 0.5 {
            points.push(format!("**Impayés** : {} échus et non réglés ({}, la plus ancienne échue depuis {})", euros(reel(x("Échu")).unwrap()),
                                nb(x("Factures échues").as_i64().unwrap_or(0), "facture"), nb(x("Retard (jours)").as_i64().unwrap_or(0), "jour")));
        }
        if !x("Dépassement").is_null() {
            points.push(format!("**Encours au-delà du plafond** : {} dus pour {} autorisés", euros(reel(x("Encours")).unwrap()),
                                euros(reel(x("Encours autorisé")).unwrap())));
        }
    }
    let ouverts = base.requete("SELECT date_incident, type, produit, description FROM incidents WHERE client = ? AND NOT coalesce(regle, false)
                                ORDER BY date_incident DESC, id DESC", &[Box::new(client.to_string())])?;
    for l in ouverts.lignes.iter().take(3) {
        let quoi = texte_ou_rien(&l[2]).map_or(String::new(), |p| format!(", {}", sans_markdown(&p)));
        let detail = texte_ou_rien(&l[3]).map_or(String::new(), |d| format!(" : {}", sans_markdown(&d)));
        points.push(format!("**{} ouvert** depuis le {}{quoi}{detail}", texte_de(&l[1]), jour(date_de(&l[0]).unwrap())));
    }
    if ouverts.len() > 3 {
        points.push(format!("Et {}", nb(ouverts.len() as i64 - 3, "autre incident ouvert")));
    }
    Ok(points)
}

/// Factures échues et non réglées, par client, à la date de l'échéancier importé.
pub fn impayes(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let titre = format!("Impayés{}", f.perimetre());
    if situation(base)?.is_none() {
        return Ok(Resultat::texte(titre, "Aucun échéancier importé. Importez la liste des factures non réglées : Importer > Encours clients."));
    }
    let aujourdhui = o.aujourdhui();
    let df = comptes(base, Some(f))?;
    let mut echus = df.clone();
    let ce = echus.col("Échu");
    echus.lignes.retain(|l| reel(&l[ce]).unwrap_or(0.0) > 0.5);
    if f.client.len() == 1 {
        let factures = base.requete(r#"SELECT numero AS "Facture", date_facture AS "Facturé le", echeance AS "Échéance", montant AS "Reste dû"
                                       FROM factures WHERE client = ? ORDER BY echeance"#, &[Box::new(f.client[0].clone())])?;
        if factures.est_vide() {
            return Ok(Resultat::texte(titre, format!("Rien à régler pour ce client. {}", phrase_situation(base, aujourdhui)?)));
        }
        let mut blocs = vec![if echus.est_vide() {
            format!("Encours : **{}**, rien d'échu.", euros(factures.somme("Reste dû")))
        } else {
            format!("Encours : **{}**, dont **{}** échus.", euros(factures.somme("Reste dû")), euros(echus.somme("Échu")))
        }];
        blocs.extend(alertes_client(base, &f.client[0])?.into_iter().filter(|p| !p.starts_with("**Impayés")));
        blocs.push(phrase_situation(base, aujourdhui)?);
        return Ok(Resultat::avec(titre, blocs.join("\n\n"), factures, &[]));
    }
    if echus.est_vide() {
        return Ok(Resultat::texte(titre, format!("Aucune facture échue non réglée. Encours total : {}. {}", euros(df.somme("Encours")),
                                                 phrase_situation(base, aujourdhui)?)));
    }
    let p = &echus.lignes[0];
    let mut blocs = vec![format!("**{}** échus et non réglés chez **{}**, sur {} d'encours. Le plus gros : **{}**, {}, échu depuis {}.",
        euros(echus.somme("Échu")), nb(echus.len() as i64, "client"), euros(df.somme("Encours")), sans_markdown(&texte_de(&p[echus.col("Client")])),
        euros(reel(&p[ce]).unwrap()), nb(p[echus.col("Retard (jours)")].as_i64().unwrap_or(0), "jour"))];
    let (cc, cd) = (df.col("Client"), df.col("Dépassement"));
    let depasses: Vec<String> = df.lignes.iter().filter(|l| !l[cd].is_null()).take(5)
        .map(|l| format!("{} ({} de trop)", sans_markdown(&texte_de(&l[cc])), euros(reel(&l[cd]).unwrap()))).collect();
    if !depasses.is_empty() {
        blocs.push(format!("**Au-delà de l'encours autorisé** : {}.", depasses.join(", ")));
    }
    blocs.push(format!("{} Avant de prendre une nouvelle commande chez ces clients, faites le point sur leurs factures.", phrase_situation(base, aujourdhui)?));
    echus.garder(o.limite.filter(|n| *n > 0));
    Ok(Resultat::avec(titre, blocs.join("\n\n"), echus, &["barres", "Client", "Échu"]))
}

// --- Opérations commerciales --------------------------------------------------------------

/// Jours avant une opération : le rythme de référence.
pub const AVANT_OPERATION: i64 = 56;

#[derive(Debug, Clone)]
pub struct Operation {
    pub id: i64,
    pub libelle: String,
    pub debut: NaiveDate,
    pub fin: NaiveDate,
    pub familles: Vec<String>,
    pub produits: Vec<String>,
}

fn liste_de(v: &Value) -> Vec<String> {
    v.as_array().map_or(vec![], |l| l.iter().map(texte_de).collect())
}

pub fn liste_operations(base: &Base) -> R<Vec<Operation>> {
    let t = base.requete("SELECT id, libelle, debut, fin, familles, produits FROM operations ORDER BY debut DESC, id DESC", &[])?;
    Ok(t.lignes.iter().map(|l| Operation {
        id: l[0].as_i64().unwrap_or(0), libelle: texte_de(&l[1]), debut: date_de(&l[2]).unwrap(), fin: date_de(&l[3]).unwrap(),
        familles: liste_de(&l[4]), produits: liste_de(&l[5]),
    }).collect())
}

/// Familles des produits cités.
fn familles_de(base: &Base, produits: &[String]) -> R<Vec<String>> {
    let t = base.requete("SELECT DISTINCT famille FROM commandes WHERE produit IN (SELECT unnest(?::VARCHAR[]))",
                         &[Box::new(format!("[{}]", produits.iter().map(|p| format!("'{}'", p.replace('\'', "''"))).collect::<Vec<_>>().join(", ")))])?;
    Ok(t.lignes.iter().map(|l| texte_de(&l[0])).collect())
}

/// Commandes du périmètre de l'opération pendant et après, face au rythme des 8 semaines d'avant ramené à la même durée.
///
/// Montants commandés, à la date de commande. Sans coût ni marge, le bilan ne dit pas si l'opération a été rentable.
pub fn bilan_operation(base: &Base, o: &Operation) -> R<Resultat> {
    let titre = format!("Bilan — {}", o.libelle);
    let mut vise = Filtre::periode(o.debut, o.fin);
    vise.famille = o.familles.clone();
    vise.produit = o.produits.clone();
    if vise.famille.is_empty() && vise.produit.is_empty() {
        return Ok(Resultat::texte(titre, "Indiquez les produits ou les familles de l'opération."));
    }
    let (premiere, derniere) = base.bornes()?;
    if o.debut > derniere {
        return Ok(Resultat::texte(titre, format!("L'opération commence après la dernière date de la base ({}) : rien à mesurer.", jour(derniere))));
    }
    let fin = o.fin.min(derniere);
    let duree = (fin - o.debut).num_days() + 1;
    let jours = |n: i64| Duration::days(n);
    if o.debut - jours(AVANT_OPERATION) < premiere {
        return Ok(Resultat::texte(titre, format!("La base ne couvre pas les {AVANT_OPERATION} jours qui précèdent l'opération : pas de référence.")));
    }
    let somme = |debut: NaiveDate, terme: NaiveDate, g: &Filtre| -> R<(f64, i64)> {
        let (ou, v) = Filtre { debut, fin: terme, ..g.clone() }.sql(true);
        Ok(base.ligne(&format!("SELECT coalesce(sum(montant), 0)::DOUBLE, count(DISTINCT client) FILTER (montant > 0) FROM commandes WHERE {ou}"),
                      &v, |r| Ok((r.get(0)?, r.get(1)?)))?)
    };
    // Rythme des 8 semaines avant `debut`, ramené à la durée de l'opération.
    let reference = |debut: NaiveDate, g: &Filtre| -> R<f64> {
        Ok(somme(debut - jours(AVANT_OPERATION), debut - jours(1), g)?.0 * duree as f64 / AVANT_OPERATION as f64)
    };
    let signe = |x: f64| if x >= 0.0 { "+" } else { "" };
    let mut lignes: Vec<(&str, f64, f64)> = Vec::new();
    let (pendant, acheteurs) = somme(o.debut, fin, &vise)?;
    let attendu = reference(o.debut, &vise)?;
    lignes.push(("Pendant l'opération", pendant, attendu));
    let ecart = pendant - attendu;
    let mut blocs = vec![format!("**{}** commandés {}, contre {} au rythme des {} semaines d'avant : **{}{}**{}.", euros(pendant), du_au(o.debut, fin),
        euros(attendu), AVANT_OPERATION / 7, signe(ecart), euros(ecart),
        if attendu > 0.0 { format!(" ({})", pourcent(variation(pendant, attendu).unwrap())) } else { String::new() })];
    if fin < o.fin {
        blocs.push(format!("L'opération n'est pas finie dans la base : mesure arrêtée au {}.", jour(fin)));
    }
    // Après : un creux signale des clients qui ont acheté d'avance.
    let apres_fin = fin + jours(duree);
    if fin == o.fin && apres_fin <= derniere {
        let apres = somme(fin + jours(1), apres_fin, &vise)?.0;
        lignes.push(("Même durée après", apres, attendu));
        let creux = apres - attendu;
        blocs.push(if creux < 0.0 {
            format!("Sur les {duree} jours suivants : {}, soit {} sous le rythme d'avant. Des clients ont sans doute acheté d'avance pendant l'opération.",
                    euros(apres), euros(creux))
        } else {
            format!("Sur les {duree} jours suivants : {}, sans creux sous le rythme d'avant.", euros(apres))
        });
        blocs.push(format!("**Effet sur la période et la suite : {}{}**.", signe(ecart + creux), euros(ecart + creux)));
    } else {
        blocs.push(format!("Les {duree} jours qui suivent ne sont pas encore dans la base : l'achat d'avance ne se mesure pas encore."));
    }
    // Autres produits des mêmes familles : un report de leurs ventes vers les produits de l'opération.
    if !vise.produit.is_empty() {
        let familles = familles_de(base, &vise.produit)?;
        if !familles.is_empty() {
            let mut gamme = Filtre::periode(o.debut, fin);
            gamme.famille = familles.clone();
            let autres = somme(o.debut, fin, &gamme)?.0 - pendant;
            let autres_attendu = reference(o.debut, &gamme)? - attendu;
            if autres_attendu > 0.0 {
                lignes.push(("Autres produits des mêmes familles, pendant", autres, autres_attendu));
                let recul = autres - autres_attendu;
                blocs.push(format!("Autres produits des mêmes familles ({}) pendant l'opération : {} contre {} attendus{}", familles.join(", "),
                    euros(autres), euros(autres_attendu),
                    if recul < 0.0 { format!(", soit {} : une partie des achats s'est peut-être reportée.", euros(recul)) } else { ", sans recul.".into() }));
            }
        }
    }
    // Saison : le même moment un an plus tôt.
    let (debut_n1, fin_n1) = (il_y_a_un_an(o.debut), il_y_a_un_an(fin));
    if debut_n1 - jours(AVANT_OPERATION) >= premiere {
        let avant_n1 = somme(debut_n1 - jours(AVANT_OPERATION), debut_n1 - jours(1), &vise)?.0 * duree as f64 / AVANT_OPERATION as f64;
        let meme_n1 = somme(debut_n1, fin_n1, &vise)?.0;
        lignes.push(("Mêmes dates un an plus tôt", meme_n1, avant_n1));
        if avant_n1 > 0.0 {
            blocs.push(format!("Un an plus tôt, aux mêmes dates, ces produits faisaient {} face à leurs {} semaines d'avant : une partie de l'écart \
                                peut venir de la saison.", pourcent(variation(meme_n1, avant_n1).unwrap()), AVANT_OPERATION / 7));
        }
    }
    let clients = |debut: NaiveDate, terme: NaiveDate| -> R<BTreeSet<String>> {
        let (ou, v) = Filtre { debut, fin: terme, ..vise.clone() }.sql(true);
        Ok(base.requete(&format!("SELECT DISTINCT client FROM commandes WHERE {ou} AND montant > 0"), &v)?.lignes.iter().map(|l| texte_de(&l[0])).collect())
    };
    let anciens = clients(o.debut - jours(365), o.debut - jours(1))?;
    let nouveaux = clients(o.debut, fin)?.difference(&anciens).count();
    blocs.push(format!("{} en ont commandé pendant l'opération, dont {nouveaux} qui n'en avaient pas pris depuis un an.", nb(acheteurs, "client")));
    blocs.push("Montants commandés, à la date de commande. Sans le coût de l'opération ni la marge, ce bilan ne dit pas si elle a été rentable.".into());
    let mut t = Tableau::new(&["Période", "CA commandé", "CA attendu au rythme d'avant", "Écart"]);
    t.lignes = lignes.iter().map(|(p, c, a)| vec![Value::String((*p).into()), nombre(*c), nombre(*a), nombre(c - a)]).collect();
    Ok(Resultat::avec(titre, blocs.join("\n\n"), t, &["barres", "Période", "Écart"]))
}

/// Opérations qui portent sur les produits ou les familles cités ; toutes si rien n'est cité.
pub fn operations_visees(base: &Base, f: &Filtre) -> R<Vec<Operation>> {
    let tous = liste_operations(base)?;
    if f.produit.is_empty() && f.famille.is_empty() {
        return Ok(tous);
    }
    let mut familles: BTreeSet<String> = f.famille.iter().cloned().collect();
    familles.extend(familles_de(base, &f.produit)?);
    Ok(tous.into_iter().filter(|o| o.produits.iter().any(|p| f.produit.contains(p)) || o.familles.iter().any(|x| familles.contains(x))).collect())
}

/// Bilan d'une opération : celle choisie, ou la seule qui porte sur ce qui est cité.
pub fn bilan_operations(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let choisie = match o.operation {
        Some(id) => liste_operations(base)?.into_iter().filter(|x| x.id == id).collect(),
        None => operations_visees(base, f)?,
    };
    match choisie.len() {
        0 => Ok(Resultat::texte("Bilan d'opération", format!("Aucune opération enregistrée{}. Notez-les dans Produits > Opérations : dates et produits concernés.",
                                                             if f.produit.is_empty() && f.famille.is_empty() { "" } else { " sur ces produits" }))),
        1 => bilan_operation(base, &choisie[0]),
        _ => Ok(Resultat::texte("Bilan d'opération", format!("Plusieurs opérations : {}. Laquelle ?", choisie.iter()
            .map(|x| format!("{} ({})", sans_markdown(&x.libelle), periode_courte(x.debut, x.fin))).collect::<Vec<_>>().join(", ")))),
    }
}

// --- Objectifs ----------------------------------------------------------------------------

/// Part de l'objectif attendue, au moins, avant de projeter la fin de période.
pub const PART_PROJECTION: f64 = 0.25;
/// Années précédentes dont la saison sert à l'attendu et à la projection.
pub const SAISON_ANS: i32 = 2;
pub const MESURES: [(&str, &str); 4] = [("ca", "CA facturé HT"), ("quantite", "Quantité facturée"), ("clients", "Clients acheteurs"),
                                        ("visites", "Visites faites")];
/// Portées d'un objectif, dans l'ordre des colonnes.
pub const PORTEES: [&str; 7] = ["commerciaux", "types", "groupements", "familles", "produits", "villes", "clients"];
/// Ordre d'affichage des objectifs.
pub const ORDRE_PORTEES: [&str; 7] = ["commerciaux", "familles", "produits", "types", "groupements", "villes", "clients"];

#[derive(Debug, Clone)]
pub struct Objectif {
    pub id: i64,
    pub libelle: String,
    pub debut: NaiveDate,
    pub fin: NaiveDate,
    pub mesure: String,
    pub cible: f64,
    /// Une liste par portée, dans l'ordre de `PORTEES`.
    pub portees: [Vec<String>; 7],
}

impl Objectif {
    pub fn portee(&self, nom: &str) -> &Vec<String> {
        &self.portees[PORTEES.iter().position(|p| *p == nom).unwrap()]
    }
    fn global(&self) -> Objectif {
        Objectif { portees: Default::default(), ..self.clone() }
    }
}

pub fn forme(mesure: &str, valeur: f64) -> String {
    match mesure {
        "ca" => euros(valeur),
        "quantite" => unites(valeur),
        _ => nb(valeur.round_ties_even() as i64, mesure.strip_suffix('s').unwrap_or(mesure)),
    }
}

/// Clients d'un objectif par type ou par nom. Vide : tous.
fn clients_vises(base: &Base, o: &Objectif) -> R<Vec<String>> {
    let (types, clients) = (o.portee("types"), o.portee("clients"));
    if types.is_empty() {
        return Ok(clients.clone());
    }
    let mut du_type: BTreeSet<String> = BTreeSet::new();
    for t in types {
        let l = base.requete("SELECT nom FROM clients WHERE type = ?", &[Box::new(t.clone())])?;
        du_type.extend(l.lignes.iter().map(|x| texte_de(&x[0])));
    }
    let l: Vec<String> = if clients.is_empty() { du_type.into_iter().collect() } else { du_type.into_iter().filter(|c| clients.contains(c)).collect() };
    // Aucun client ne porte ce nom : un filtre vide voudrait dire « tous ».
    Ok(if l.is_empty() { vec![String::new()] } else { l })
}

pub fn perimetre_objectif(o: &Objectif) -> String {
    let morceaux: Vec<String> = o.portees.iter().filter(|l| !l.is_empty()).map(|l| {
        let debut = l.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
        if l.len() > 3 { format!("{debut} et {} autres", l.len() - 3) } else { debut }
    }).collect();
    if morceaux.is_empty() { "Global".into() } else { morceaux.join(" · ") }
}

fn filtre_objectif(base: &Base, o: &Objectif, debut: NaiveDate, fin: NaiveDate) -> R<Filtre> {
    let mut f = Filtre::periode(debut, fin);
    f.client = clients_vises(base, o)?;
    f.ville = o.portee("villes").clone();
    f.famille = o.portee("familles").clone();
    f.produit = o.portee("produits").clone();
    f.groupement = o.portee("groupements").clone();
    f.commercial = o.portee("commerciaux").clone();
    Ok(f)
}

/// Réalisé sur le périmètre de l'objectif, entre deux dates.
fn mesurer(base: &Base, o: &Objectif, debut: NaiveDate, fin: NaiveDate, aujourdhui: NaiveDate) -> R<f64> {
    let f = filtre_objectif(base, o, debut, fin)?;
    Ok(match o.mesure.as_str() {
        "visites" => visites(base, Some(&f), true, aujourdhui)?.iter().filter(|v| v.etat == "Faite").count() as f64,
        "quantite" => {
            let (ou, v) = f.sql(true);
            base.ligne(&format!("SELECT coalesce(sum(quantite), 0)::DOUBLE FROM ventes WHERE {ou}"), &v, |r| r.get(0))?
        }
        "clients" => base.indicateurs(&f)?.clients as f64,
        _ => base.indicateurs(&f)?.ca,
    })
}

fn ans_avant(mut jour_: NaiveDate, ans: i32) -> NaiveDate {
    for _ in 0..ans {
        jour_ = il_y_a_un_an(jour_);
    }
    jour_
}

/// Réalisé de la même période `ans` ans plus tôt. None si les données ne la couvrent pas.
pub fn un_an_avant(base: &Base, o: &Objectif, ans: i32, aujourdhui: NaiveDate) -> R<Option<f64>> {
    let (debut, fin) = (ans_avant(o.debut, ans), ans_avant(o.fin, ans));
    let source = if o.mesure == "visites" { "SELECT min(date_visite) FROM visites" } else { "SELECT min(date_facture) FROM lignes" };
    let premiere: Option<NaiveDate> = base.ligne(source, &[], |r| r.get(0))?;
    match premiere {
        Some(p) if debut >= p - Duration::days(31) && fin <= base.bornes()?.1 => Ok(Some(mesurer(base, o, debut, fin, aujourdhui)?)),
        _ => Ok(None),
    }
}

/// Part de l'objectif qui devrait être faite à `reference`, et sa méthode : « 2 ans », « 1 an » (saison) ou « jours ».
///
/// Ventes : moyenne des parts faites à la même date sur l'ensemble des ventes des deux années précédentes, pour tenir compte
/// de la saison sans dépendre d'une seule année ; une seule si l'autre manque ; sinon au prorata des jours.
/// Clients facturés : rien, car un même client ne compte qu'une fois et le nombre ne progresse pas régulièrement.
fn part_attendue(base: &Base, o: &Objectif, reference: NaiveDate, aujourdhui: NaiveDate) -> R<(Option<f64>, Option<String>)> {
    if reference >= o.fin {
        return Ok((Some(1.0), None));
    }
    if o.mesure == "clients" {
        return Ok((None, None));
    }
    if o.mesure == "ca" || o.mesure == "quantite" {
        let tout = o.global();
        let mut parts = Vec::new();
        for ans in 1..=SAISON_ANS {
            if let Some(total) = un_an_avant(base, &tout, ans, aujourdhui)?.filter(|t| *t > 0.0) {
                parts.push(mesurer(base, &tout, ans_avant(o.debut, ans), ans_avant(reference, ans), aujourdhui)? / total);
            }
        }
        if !parts.is_empty() {
            let n = parts.len();
            return Ok((Some(parts.iter().sum::<f64>() / n as f64), Some(format!("{n} an{}", if n > 1 { "s" } else { "" }))));
        }
    }
    Ok((Some(((reference - o.debut).num_days() + 1) as f64 / ((o.fin - o.debut).num_days() + 1) as f64), Some("jours".into())))
}

/// Avancement d'un objectif.
#[derive(Debug, Clone)]
pub struct Avancement {
    pub o: Objectif,
    pub realise: f64,
    pub atteint: f64,
    pub attendu: Option<f64>,
    pub reste: f64,
    pub portefeuille: Option<f64>,
    pub statut: &'static str,
    /// Le résultat attendu, traduit en activité : commandes à prendre (et panier moyen), ou visites par semaine.
    pub activite: Option<(&'static str, i64, Option<f64>)>,
    /// Valeur, % de la cible, méthode.
    pub projection: Option<(f64, f64, String)>,
}

pub fn avancement(base: &Base, o: &Objectif, aujourdhui: NaiveDate) -> R<Avancement> {
    let reference = if o.mesure == "visites" { aujourdhui } else { base.bornes()?.1 };
    if o.debut > reference {
        return Ok(Avancement { o: o.clone(), realise: 0.0, atteint: 0.0, attendu: None, reste: o.cible, portefeuille: None, statut: "À venir",
                               activite: None, projection: None });
    }
    let realise = mesurer(base, o, o.debut, o.fin.min(reference), aujourdhui)?;
    let (part, methode) = part_attendue(base, o, reference, aujourdhui)?;
    let attendu = part.map(|p| p * o.cible);
    let statut = if realise >= o.cible {
        "Atteint"
    } else if reference >= o.fin {
        "Non atteint"
    } else {
        match attendu {
            None => "En cours",
            Some(a) if realise >= a => "Dans les temps",
            Some(_) => "En retard",
        }
    };
    let f = filtre_objectif(base, o, o.debut, reference)?;
    let mut portefeuille = None;
    if (o.mesure == "ca" || o.mesure == "quantite") && reference <= o.fin {
        let e = encours(base, &f, false, None)?.0;
        portefeuille = Some(if o.mesure == "ca" { e.montant } else { e.quantite });
    }
    let reste = (o.cible - realise).max(0.0);
    let mut activite = None;
    if reste > 0.0 && matches!(statut, "En retard" | "Dans les temps" | "En cours") {
        if o.mesure == "ca" {
            let an = douze_mois(base)?;
            let (ou, v) = Filtre { debut: an.debut, fin: an.fin, ..f.clone() }.sql(true);
            let (n, total): (i64, f64) = base.ligne(&format!("SELECT count(DISTINCT commande), coalesce(sum(montant), 0)::DOUBLE FROM ventes \
                                                              WHERE {ou} AND montant > 0"), &v, |r| Ok((r.get(0)?, r.get(1)?)))?;
            let a_prendre = reste - portefeuille.unwrap_or(0.0).max(0.0).min(reste);
            if n > 0 && total > 0.0 && a_prendre > 0.0 {
                let panier = total / n as f64;
                activite = Some(("commandes", (a_prendre / panier).ceil() as i64, Some(panier)));
            }
        } else if o.mesure == "visites" {
            let semaines = ((o.fin - aujourdhui).num_days() as f64 / 7.0).max(1.0);
            activite = Some(("visites", (reste / semaines).ceil() as i64, None));
        }
    }
    // Projection de fin de période : le réalisé, prolongé selon la même part attendue. Pas avant qu'une part suffisante soit écoulée.
    let mut projection = None;
    if (o.mesure == "ca" || o.mesure == "quantite") && matches!(statut, "En retard" | "Dans les temps") {
        if let Some(p) = part.filter(|p| *p >= PART_PROJECTION) {
            projection = Some((realise / p, realise / p / o.cible * 100.0, methode.unwrap_or_default()));
        }
    }
    Ok(Avancement { o: o.clone(), realise, atteint: realise / o.cible * 100.0, attendu, reste, portefeuille, statut, activite, projection })
}

/// Objectifs, sans leur avancement. Les globaux d'abord, puis par portée.
pub fn liste_objectifs(base: &Base) -> R<Vec<Objectif>> {
    let t = base.requete(&format!("SELECT id, libelle, debut, fin, mesure, cible, {} FROM objectifs ORDER BY debut DESC, fin DESC, id",
                                  PORTEES.join(", ")), &[])?;
    let mut tous: Vec<Objectif> = t.lignes.iter().map(|l| Objectif {
        id: l[0].as_i64().unwrap_or(0), libelle: texte_de(&l[1]), debut: date_de(&l[2]).unwrap(), fin: date_de(&l[3]).unwrap(),
        mesure: texte_de(&l[4]), cible: reel(&l[5]).unwrap_or(0.0), portees: std::array::from_fn(|i| liste_de(&l[6 + i])),
    }).collect();
    let rang = |o: &Objectif| ORDRE_PORTEES.iter().position(|c| !o.portee(c).is_empty()).map_or(0, |i| i + 1);
    tous.sort_by_key(rang);
    Ok(tous)
}

pub fn en_cours(base: &Base, o: &Objectif, aujourdhui: NaiveDate) -> R<bool> {
    let reference = if o.mesure == "visites" { aujourdhui } else { base.bornes()?.1 };
    Ok(o.debut <= reference && reference <= o.fin)
}

/// « 250 000 € sur 280 000 €, 89 % atteint… »
pub fn phrase(a: &Avancement) -> String {
    let f = |v: f64| forme(&a.o.mesure, v);
    if a.statut == "À venir" {
        return format!("cible de {}, à partir du {}", f(a.o.cible), jour(a.o.debut));
    }
    let mut texte = format!("**{}** sur {}, soit {}", f(a.realise), f(a.o.cible), taux(a.atteint));
    if matches!(a.statut, "En retard" | "Dans les temps") {
        let attendu = a.attendu.unwrap();
        let ecart = a.realise - attendu;
        texte += &format!(". Attendu à ce jour : {}, {} de {}", f(attendu), if ecart >= 0.0 { "avance" } else { "retard" }, f(ecart.abs()));
    }
    let portefeuille = a.portefeuille.filter(|p| *p != 0.0);
    if a.reste > 0.0 {
        match portefeuille {
            Some(p) => texte += &format!(". Reste {}, dont {} déjà au carnet de commandes", f(a.reste), f(p.max(0.0).min(a.reste))),
            None => texte += &format!(". Reste {}", f(a.reste)),
        }
    }
    match a.activite {
        Some(("commandes", n, panier)) => texte += &format!(". {} faut environ {} au panier moyen de {} (12 derniers mois)",
                                                             if portefeuille.is_some() { "Hors carnet de commandes, il" } else { "Il" },
                                                             nb(n, "commande"), euros(panier.unwrap_or(0.0))),
        Some((_, n, _)) => texte += &format!(", soit environ {} par semaine", nb(n, "visite")),
        None => {}
    }
    texte
}

/// « Projection au 31/12/2026 : environ 875 €, soit 88 % de la cible… ». Vide sans projection.
/// Réservée aux pages : l'assistant ne fait pas de prévision.
pub fn phrase_projection(a: &Avancement) -> String {
    let Some((valeur, atteint, methode)) = &a.projection else { return String::new() };
    let selon = match methode.as_str() {
        "2 ans" => "si la suite suit la saison moyenne des ventes des deux années précédentes",
        "1 an" => "si la suite suit la saison des ventes de l'an dernier",
        _ => "si le rythme reste le même chaque jour",
    };
    format!("Projection au {} : environ **{}**, soit {} de la cible, {selon}. Une estimation, pas un résultat", jour(a.o.fin),
            forme(&a.o.mesure, *valeur), taux(*atteint))
}

pub fn tableau_objectifs(lignes: &[Avancement], projection: bool) -> Tableau {
    let mut t = Tableau::new(&["Objectif", "Statut", "Atteint %", "Réalisé", "Cible", "Attendu à ce jour", "Reste à faire", "Au carnet de commandes",
                               "Mesure", "Périmètre", "Période"]);
    let f = |a: &Avancement, v: Option<f64>| v.map_or(Value::Null, |x| Value::String(forme(&a.o.mesure, x)));
    t.lignes = lignes.iter().map(|a| vec![
        Value::String(a.o.libelle.clone()), Value::String(a.statut.into()), nombre(a.atteint), f(a, Some(a.realise)), f(a, Some(a.o.cible)),
        f(a, a.attendu), f(a, Some(a.reste)), f(a, a.portefeuille),
        Value::String(MESURES.iter().find(|m| m.0 == a.o.mesure).map_or(String::new(), |m| m.1.into())),
        Value::String(perimetre_objectif(&a.o)), Value::String(periode_courte(a.o.debut, a.o.fin)),
    ]).collect();
    if projection {
        t.inserer(6, "Projection fin de période", lignes.iter().map(|a| f(a, a.projection.as_ref().map(|p| p.0))).collect());
    }
    t
}

/// Avancement des objectifs en cours, ou de ceux qui commencent dans la période citée.
/// `sur` : éléments cités, l'objectif doit porter sur eux et rien d'autre.
pub fn suivi_objectifs(base: &Base, f: &Filtre, o: &Options) -> R<Resultat> {
    let titre = "Objectifs";
    let aujourdhui = o.aujourdhui();
    let tous = liste_objectifs(base)?;
    if tous.is_empty() {
        return Ok(Resultat::texte(titre, "Aucun objectif enregistré. Ajoutez-les dans la page Objectifs."));
    }
    let mut retenus = Vec::new();
    for x in tous {
        let garde = if o.explicite { f.debut <= x.debut && x.debut <= f.fin } else { en_cours(base, &x, aujourdhui)? };
        if garde {
            retenus.push(x);
        }
    }
    let quand = if o.explicite { format!("qui commencent {}", du_au(f.debut, f.fin)) } else { "en cours".into() };
    if let Some(m) = o.mesure.as_deref() {
        retenus.retain(|x| x.mesure == m);
    }
    // Portées demandées (« par famille ») ; aucune : les objectifs globaux.
    if let Some(portee) = &o.portee {
        retenus.retain(|x| if portee.is_empty() { PORTEES.iter().all(|c| x.portee(c).is_empty()) }
                           else { portee.iter().any(|c| PORTEES.contains(&c.as_str()) && !x.portee(c).is_empty()) });
    }
    for (colonne, noms) in &o.sur {
        if !PORTEES.contains(&colonne.as_str()) {
            continue;
        }
        let mut gardes = Vec::new();
        for x in retenus {
            let vises: BTreeSet<String> = if colonne == "clients" { clients_vises(base, &x)?.into_iter().collect() } else { x.portee(colonne).iter().cloned().collect() };
            if !vises.is_empty() && vises.iter().all(|v| noms.contains(v)) {
                gardes.push(x);
            }
        }
        retenus = gardes;
    }
    if retenus.is_empty() {
        return Ok(Resultat::texte(titre, format!("Aucun objectif {quand} ne correspond à votre demande.").replace("qui commencent", "qui commence")));
    }
    let lignes: Vec<Avancement> = retenus.iter().map(|x| avancement(base, x, aujourdhui)).collect::<R<_>>()?;
    // Nombre par statut, le plus fréquent d'abord.
    let mut compte: Vec<(&str, usize)> = Vec::new();
    for a in &lignes {
        match compte.iter_mut().find(|c| c.0 == a.statut) {
            Some(c) => c.1 += 1,
            None => compte.push((a.statut, 1)),
        }
    }
    compte.sort_by(|a, b| b.1.cmp(&a.1));
    let mut blocs = vec![format!("**{}** {quand} : ", nb(lignes.len() as i64, "objectif")).replace("**1 objectif** qui commencent", "**1 objectif** qui commence")
                         + &compte.iter().map(|(s, n)| format!("{n} {}", s.to_lowercase())).collect::<Vec<_>>().join(", ") + "."];
    let mut urgents: Vec<&Avancement> = lignes.iter().collect();
    urgents.sort_by_key(|a| a.statut != "En retard");
    blocs.push(urgents.iter().take(8).map(|a| format!("- **{}** ({}) : {}.", sans_markdown(&a.o.libelle), a.statut.to_lowercase(), phrase(a)))
               .collect::<Vec<_>>().join("\n"));
    if lignes.iter().any(|a| a.attendu.is_some() && (a.o.mesure == "ca" || a.o.mesure == "quantite")) {
        blocs.push("« Attendu à ce jour » suit la saison moyenne des ventes des deux années précédentes, ou de la seule précédente ; \
                    sans cet historique, le prorata des jours.".into());
    }
    Ok(Resultat::avec(titre, blocs.join("\n\n"), tableau_objectifs(&lignes, false), &["barres", "Objectif", "Atteint %"]))
}

/// Dernier compte rendu et actions ouvertes, pour préparer la visite suivante.
pub fn rappel_visite(base: &Base, client: &str, aujourdhui: NaiveDate) -> R<String> {
    let df: Vec<Visite> = visites(base, None, false, aujourdhui)?.into_iter().filter(|v| v.client == client).collect();
    let faite = df.iter().find(|v| v.etat == "Faite");
    // Actions décidées en visite et pas encore faites, la plus urgente d'abord.
    let mut ouvertes: Vec<&Visite> = df.iter().filter(|v| v.action.is_some() && !v.action_faite).collect();
    ouvertes.sort_by_key(|v| (v.echeance.is_none(), v.echeance));
    if faite.is_none() && ouvertes.is_empty() {
        return Ok("**Dernière visite :** aucune visite enregistrée.".into());
    }
    let mut blocs = Vec::new();
    if let Some(l) = faite {
        blocs.push(format!("**Dernière visite, le {} :** {}", jour(l.date), sans_markdown(l.compte_rendu.as_deref().unwrap_or(""))));
    }
    if !ouvertes.is_empty() {
        blocs.push(format!("**Actions promises, pas encore faites**\n\n{}", ouvertes.iter().map(|l| format!("- {}{}",
            sans_markdown(l.action.as_deref().unwrap_or("")), l.echeance.map_or(String::new(), |e| format!(" (échéance le {})", jour(e)))))
            .collect::<Vec<_>>().join("\n")));
    }
    Ok(blocs.join("\n\n"))
}

// --- Équipe, incidents et concurrence (pages) ---------------------------------------

/// Une ligne par commercial. CA, marge, remise et évolution suivent la période et les filtres ; clients, portefeuille,
/// encours et couverture valent pour tous les produits ; visites faites sur la période.
pub fn synthese_commerciaux(base: &Base, f: &Filtre, aujourdhui: NaiveDate) -> R<Tableau> {
    let tous_produits = Filtre { famille: vec![], produit: vec![], ..f.clone() };
    let ventes = crate::analyses::par_dimension(base, f, "commercial")?;
    let fiches = liste_clients(base, &tous_produits, false)?;

    // Chaque bloc donne des colonnes par commercial ; les noms sont réunis comme une fusion complète (triés).
    let mut lignes: BTreeMap<String, BTreeMap<&str, Value>> = BTreeMap::new();
    let mut mettre = |nom: String, col: &'static str, v: Value| {
        lignes.entry(nom).or_default().insert(col, v);
    };
    let colonnes_ventes = ["CA", "Part %", "Évolution %", "Marge %", "Remise %"];
    for l in &ventes.lignes {
        let nom = texte_de(&l[ventes.col("Commercial")]);
        for c in colonnes_ventes.iter().filter(|c| ventes.a(c)) {
            mettre(nom.clone(), c, l[ventes.col(c)].clone());
        }
    }
    // Clients, prospects et carnet de commandes.
    let (cc, cs, cp) = (fiches.col("Commercial"), fiches.col("Statut"), fiches.col("Carnet de commandes"));
    let mut par_commercial: BTreeMap<String, (i64, i64, Vec<f64>)> = BTreeMap::new();
    for l in &fiches.lignes {
        let e = par_commercial.entry(texte_de(&l[cc])).or_default();
        if l[cs].as_str() == Some("Prospect") { e.1 += 1 } else { e.0 += 1 }
        e.2.push(reel(&l[cp]).unwrap_or(0.0));
    }
    for (nom, (clients, prospects, carnet)) in par_commercial {
        mettre(nom.clone(), "Clients", Value::from(clients));
        mettre(nom.clone(), "Prospects", Value::from(prospects));
        mettre(nom, "Carnet de commandes", nombre(somme_exacte(carnet.into_iter())));
    }
    // Visites faites sur la période.
    let mut faites: BTreeMap<String, i64> = BTreeMap::new();
    for v in visites(base, Some(&tous_produits), true, aujourdhui)?.iter().filter(|v| v.etat == "Faite") {
        *faites.entry(v.par.clone()).or_default() += 1;
    }
    for (nom, n) in faites {
        mettre(nom, "Visites faites", Value::from(n));
    }
    // Couverture : les plus gros clients de chaque commercial, qui font ensemble GROS_CLIENTS % de son CA, vus depuis COUVERTURE jours.
    let mut derniere: BTreeMap<String, NaiveDate> = BTreeMap::new();
    for v in visites(base, None, false, aujourdhui)?.iter().filter(|v| v.etat == "Faite") {
        let d = derniere.entry(v.client.clone()).or_insert(v.date);
        *d = (*d).max(v.date);
    }
    let seuil = aujourdhui - Duration::days(COUVERTURE);
    let (cn, ca) = (fiches.col("Client"), fiches.col("CA 12 mois"));
    let mut actifs: BTreeMap<String, Vec<(String, f64)>> = BTreeMap::new();
    for l in fiches.lignes.iter().filter(|l| reel(&l[ca]).unwrap_or(0.0) > 0.0) {
        actifs.entry(texte_de(&l[cc])).or_default().push((texte_de(&l[cn]), reel(&l[ca]).unwrap_or(0.0)));
    }
    for (nom, mut g) in actifs {
        g.sort_by(|a, b| b.1.total_cmp(&a.1));
        let total = somme_exacte(g.iter().map(|x| x.1));
        let mut cumul = 0.0;
        let mut gros = Vec::new();
        for (client, montant) in &g {
            if cumul / total * 100.0 < GROS_CLIENTS {
                gros.push(client);
            }
            cumul += montant;
        }
        let vus = gros.iter().filter(|c| derniere.get(c.as_str()).is_some_and(|d| *d >= seuil)).count();
        mettre(nom, "Gros clients vus %", nombre(vus as f64 / gros.len() as f64 * 100.0));
    }
    // Impayés échus.
    let commercial_de: BTreeMap<String, String> = fiches.lignes.iter().map(|l| (texte_de(&l[cn]), texte_de(&l[cc]))).collect();
    let comptes_ = comptes(base, Some(f))?;
    let mut echus: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for l in &comptes_.lignes {
        if let Some(nom) = commercial_de.get(&texte_de(&l[comptes_.col("Client")])) {
            echus.entry(nom.clone()).or_default().push(reel(&l[comptes_.col("Échu")]).unwrap_or(0.0));
        }
    }
    for (nom, x) in echus {
        mettre(nom, "Impayés échus", nombre(somme_exacte(x.into_iter())));
    }
    // Objectifs en cours à son seul nom, et ceux en retard.
    let mut retards: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for o in liste_objectifs(base)? {
        if o.portee("commerciaux").len() == 1 && en_cours(base, &o, aujourdhui)? {
            let r = avancement(base, &o, aujourdhui)?;
            let e = retards.entry(o.portee("commerciaux")[0].clone()).or_default();
            e.0 += 1;
            e.1 += (r.statut == "En retard") as i64;
        }
    }
    for (nom, (n, en_retard)) in retards {
        mettre(nom.clone(), "Objectifs en cours", Value::from(n));
        mettre(nom, "Objectifs en retard", Value::from(en_retard));
    }

    let mut colonnes = vec!["Commercial", "Clients", "Prospects", "CA"];
    colonnes.extend(["Part %", "Évolution %", "Marge %", "Remise %"].into_iter().filter(|c| ventes.a(c)));
    colonnes.extend(["Carnet de commandes", "Visites faites", "Gros clients vus %", "Impayés échus", "Objectifs en cours", "Objectifs en retard"]);
    let mut t = Tableau::new(&colonnes);
    if lignes.is_empty() {
        return Ok(Tableau::default());
    }
    let zero = ["CA", "Clients", "Prospects", "Carnet de commandes", "Visites faites", "Impayés échus"];
    for (nom, valeurs) in &lignes {
        let mut l = vec![Value::String(nom.clone())];
        for c in &colonnes[1..] {
            l.push(match valeurs.get(c) {
                Some(v) => v.clone(),
                None if zero.contains(c) => if matches!(*c, "Clients" | "Prospects" | "Visites faites") { Value::from(0) } else { nombre(0.0) },
                None => Value::Null,
            });
        }
        t.lignes.push(l);
    }
    if t.valeurs("Impayés échus").all(|v| reel(v) == Some(0.0)) && situation(base)?.is_none() {
        t.retirer("Impayés échus");
    }
    let (c_ca, c_nom) = (t.col("CA"), t.col("Commercial"));
    t.lignes.sort_by(|a, b| reel(&b[c_ca]).unwrap_or(0.0).total_cmp(&reel(&a[c_ca]).unwrap_or(0.0)));
    t.lignes.sort_by_key(|l| l[c_nom].as_str() == Some(NON_ATTRIBUE));
    Ok(t)
}

/// Incidents non réglés, les plus récents d'abord ; ceux des clients retenus par les filtres de client, ville, groupement ou commercial.
pub fn incidents_ouverts(base: &Base, f: Option<&Filtre>) -> R<Tableau> {
    let mut t = base.requete("SELECT id, client, date_incident, type, produit, description, regle FROM incidents \
                              WHERE NOT coalesce(regle, false) ORDER BY date_incident DESC, id DESC", &[])?;
    if let Some(f) = f.filter(|f| !(f.client.is_empty() && f.ville.is_empty() && f.groupement.is_empty() && f.commercial.is_empty())) {
        let gardes: BTreeSet<String> =
            liste_clients(base, &Filtre { famille: vec![], produit: vec![], ..f.clone() }, false)?.valeurs("Client").map(texte_de).collect();
        let c = t.col("client");
        t.lignes.retain(|l| gardes.contains(&texte_de(&l[c])));
    }
    Ok(t)
}

/// Par concurrent : clients qui achètent aussi chez lui, leur CA chez nous sur 12 mois, et ce qu'ils y prennent.
pub fn tableau_concurrence(base: &Base, f: &Filtre) -> R<Tableau> {
    let df = base.requete("SELECT client, concurrent, gammes, atout FROM concurrence ORDER BY client, rang", &[])?;
    let fiches = liste_clients(base, &Filtre { famille: vec![], produit: vec![], ..f.clone() }, false)?;
    let (fc, fca, fp) = (fiches.col("Client"), fiches.col("CA 12 mois"), fiches.col("Potentiel"));
    let fiche: BTreeMap<String, (f64, Option<f64>)> =
        fiches.lignes.iter().map(|l| (texte_de(&l[fc]), (reel(&l[fca]).unwrap_or(0.0), reel(&l[fp])))).collect();
    #[derive(Default)]
    struct Groupe { clients: BTreeSet<String>, ca: Vec<f64>, potentiel: Vec<f64>, gammes: Vec<String>, atouts: Vec<String> }
    let mut groupes: BTreeMap<String, Groupe> = BTreeMap::new();
    for l in &df.lignes {
        let client = texte_de(&l[0]);
        let Some((ca, potentiel)) = fiche.get(&client) else { continue };
        let g = groupes.entry(texte_de(&l[1])).or_default();
        g.clients.insert(client);
        g.ca.push(*ca);
        g.potentiel.extend(potentiel);
        for (liste, v) in [(&mut g.gammes, &l[2]), (&mut g.atouts, &l[3])] {
            if let Some(s) = v.as_str().filter(|s| !s.is_empty()) {
                if !liste.iter().any(|x| x == s) {
                    liste.push(s.into());
                }
            }
        }
    }
    let mut t = Tableau::new(&["Concurrent", "Clients", "CA 12 mois chez nous", "Potentiel de ces clients", "Produits achetés", "Atouts cités", "Liste"]);
    if groupes.is_empty() {
        return Ok(Tableau::default());
    }
    for (nom, g) in groupes {
        t.lignes.push(vec![
            Value::String(nom), Value::from(g.clients.len()), nombre(somme_exacte(g.ca.into_iter())), nombre(somme_exacte(g.potentiel.into_iter())),
            Value::String(g.gammes.join(" ; ")), Value::String(g.atouts.join(" ; ")),
            Value::String(g.clients.into_iter().collect::<Vec<_>>().join(", ")),
        ]);
    }
    t.lignes.sort_by(|a, b| {
        b[1].as_i64().cmp(&a[1].as_i64()).then(reel(&b[2]).unwrap_or(0.0).total_cmp(&reel(&a[2]).unwrap_or(0.0)))
    });
    Ok(t)
}
