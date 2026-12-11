//! Tournée (`tournee.py` de la maquette) : quels clients voir, dans quel ordre, et l'export vers l'agenda. Sans internet.
//!
//! Les distances sont à vol d'oiseau, d'après la position GPS des fiches, multipliées par `DETOUR` pour approcher la route.
//! L'ordre de passage part du point de départ, va chaque fois au client le plus proche, puis corrige les croisements (2-opt).

use std::collections::{BTreeMap, BTreeSet};

use base::tableau::{nombre, reel};
use base::{Base, Filtre, Tableau, jour};
use chrono::{Duration, NaiveDate, NaiveDateTime};
use serde_json::Value;

use crate::analyses::{infos_client, liste_clients, texte_de};
use crate::competences::{NIVEAUX, segments, signaux};
use crate::suivi::{COUVERTURE, couverture_visites, prospects, visites};
use crate::{Options, R};

/// La route est en moyenne 30 % plus longue que la ligne droite.
pub const DETOUR: f64 = 1.3;
/// km/h, en moyenne sur route.
pub const VITESSE: f64 = 50.0;
/// Minutes chez chaque client.
pub const DUREE_VISITE: i64 = 45;
/// km : un client à moins de cette distance d'une étape est « sur le chemin ».
pub const PROCHE: f64 = 10.0;
/// Clients proposés, au plus.
pub const SUGGESTIONS: usize = 12;

pub type Position = (f64, f64);

/// Kilomètres à vol d'oiseau entre deux positions (latitude, longitude).
pub fn distance(p1: Position, p2: Position) -> f64 {
    let (la1, lo1, la2, lo2) = (p1.0.to_radians(), p1.1.to_radians(), p2.0.to_radians(), p2.1.to_radians());
    let h = ((la2 - la1) / 2.0).sin().powi(2) + la1.cos() * la2.cos() * ((lo2 - lo1) / 2.0).sin().powi(2);
    6371.0 * 2.0 * h.sqrt().asin()
}

/// Indices de `etapes` dans l'ordre de passage : le plus proche d'abord, puis suppression des croisements.
pub fn ordre_de_passage(depart: Position, etapes: &[Position], retour: bool) -> Vec<usize> {
    if etapes.is_empty() {
        return vec![];
    }
    let points: Vec<Position> = std::iter::once(depart).chain(etapes.iter().copied()).collect();
    let d: Vec<Vec<f64>> = points.iter().map(|p| points.iter().map(|q| distance(*p, *q)).collect()).collect();
    let mut restants: BTreeSet<usize> = (1..points.len()).collect();
    let mut chemin = vec![0];
    while !restants.is_empty() {
        let dernier = *chemin.last().unwrap();
        // Le plus proche ; à distance égale, le premier choisi.
        let suivant = *restants.iter().min_by(|a, b| d[dernier][**a].total_cmp(&d[dernier][**b]).then(a.cmp(b))).unwrap();
        chemin.push(suivant);
        restants.remove(&suivant);
    }
    let longueur = |c: &[usize]| {
        c.windows(2).map(|w| d[w[0]][w[1]]).sum::<f64>() + if retour { d[*c.last().unwrap()][0] } else { 0.0 }
    };
    let mut meilleur = true;
    while meilleur {
        // 2-opt : inverser un morceau du trajet tant que cela le raccourcit.
        meilleur = false;
        for i in 1..chemin.len().saturating_sub(1) {
            for j in i + 1..chemin.len() {
                let mut essai = chemin.clone();
                essai[i..=j].reverse();
                if longueur(&essai) < longueur(&chemin) - 1e-9 {
                    chemin = essai;
                    meilleur = true;
                }
            }
        }
    }
    chemin[1..].iter().map(|x| x - 1).collect()
}

/// Arrondi comme `round(x, 1)` de Python : au dixième le plus proche de la valeur exacte.
fn dixieme(x: f64) -> f64 {
    format!("{x:.1}").parse().unwrap_or(x)
}

/// « 47.2184, -1.5536 » ou « 47,2184 ; -1,5536 » → (latitude, longitude). `None` si illisible ou hors du globe.
pub fn lire_position(texte: &str) -> Option<Position> {
    // Même lecture que l'expression `-?\d+(?:[.,]\d+)?` de la maquette.
    let c: Vec<char> = texte.chars().collect();
    let mut nombres = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let signe = c[i] == '-' && c.get(i + 1).is_some_and(char::is_ascii_digit);
        if !(signe || c[i].is_ascii_digit()) {
            i += 1;
            continue;
        }
        let debut = i;
        i += 1;
        while i < c.len() && c[i].is_ascii_digit() {
            i += 1;
        }
        if i + 1 < c.len() && (c[i] == '.' || c[i] == ',') && c[i + 1].is_ascii_digit() {
            i += 1;
            while i < c.len() && c[i].is_ascii_digit() {
                i += 1;
            }
        }
        nombres.push(c[debut..i].iter().collect::<String>().replace(',', "."));
    }
    if nombres.len() != 2 {
        return None;
    }
    let (latitude, longitude): (f64, f64) = (nombres[0].parse().ok()?, nombres[1].parse().ok()?);
    ((-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude)).then_some((latitude, longitude))
}

/// Fiches des clients du filtre, avec leur position : nom → ligne de `liste_clients`.
fn fiches(base: &Base, f: &Filtre) -> R<(Tableau, BTreeMap<String, usize>)> {
    let t = liste_clients(base, &Filtre { famille: vec![], produit: vec![], ..f.clone() }, true)?;
    let index = t.valeurs("Client").enumerate().map(|(i, c)| (texte_de(c), i)).collect();
    Ok((t, index))
}

fn position(t: &Tableau, ligne: usize) -> Option<Position> {
    Some((reel(&t.lignes[ligne][t.col("Latitude")])?, reel(&t.lignes[ligne][t.col("Longitude")])?))
}

/// Clients à voir en priorité, avec la raison. Les filtres de client, de ville, de groupement et de commercial s'appliquent.
/// Colonnes : Client, Priorité, Pourquoi, Ville, CA 12 mois, Latitude, Longitude.
pub fn suggestions(base: &Base, f: &Filtre, jour_tournee: NaiveDate, aujourdhui: NaiveDate) -> R<Tableau> {
    let f = Filtre { famille: vec![], produit: vec![], ..f.clone() };
    let (t, index) = fiches(base, &f)?;
    let mut raisons: BTreeMap<String, Vec<(i64, String)>> = BTreeMap::new();
    let mut noter = |client: &str, rang: i64, texte: String| {
        if index.contains_key(client) {
            raisons.entry(client.to_string()).or_default().push((rang, texte));
        }
    };

    let v = visites(base, Some(&f), false, aujourdhui)?;
    for l in v.iter().filter(|l| l.etat == "Prévue" && l.date == jour_tournee) {
        noter(&l.client, 0, "Visite prévue ce jour".into());
    }
    // Actions décidées en visite, pas encore faites, à faire au plus tard ce jour : la plus ancienne de chaque client.
    let mut promises: BTreeMap<&str, NaiveDate> = BTreeMap::new();
    for l in v.iter().filter(|l| l.action.is_some() && !l.action_faite) {
        if let Some(e) = l.echeance.filter(|e| *e <= jour_tournee) {
            promises.entry(&l.client).and_modify(|d| *d = (*d).min(e)).or_insert(e);
        }
    }
    for (client, echeance) in promises {
        noter(client, 1, format!("Action promise pour le {}", jour(echeance)));
    }
    for s in signaux(base, &f)?.iter().filter(|s| s.niveau != NIVEAUX[2]) {
        noter(&s.r.client, 2, format!("Risque {}", s.niveau.to_lowercase()));
    }
    for s in segments(base, &f)?.iter().filter(|s| s.segment == "À reconquérir") {
        noter(&s.client, 3, "À reconquérir".into());
    }
    let o = Options { aujourdhui: Some(aujourdhui), ..Options::default() };
    if let Some(c) = couverture_visites(base, &f, &o)?.tableau.filter(|c| !c.est_vide()) {
        if let Some(vu) = c.colonnes.iter().position(|x| x.starts_with("Vu depuis")) {
            let client = c.col("Client");
            for l in c.lignes.iter().filter(|l| !l[vu].as_bool().unwrap_or(false)) {
                noter(&texte_de(&l[client]), 4, format!("Gros client pas vu depuis {COUVERTURE} jours"));
            }
        }
    }
    if let Some(p) = prospects(base, &f, &o)?.tableau.filter(|p| p.a("À relancer")) {
        let (client, relancer) = (p.col("Client"), p.col("À relancer"));
        for l in p.lignes.iter().filter(|l| l[relancer].as_bool().unwrap_or(false)) {
            noter(&texte_de(&l[client]), 5, "Prospect à relancer".into());
        }
    }

    let (ville, ca, lat, lon) = (t.col("Ville"), t.col("CA 12 mois"), t.col("Latitude"), t.col("Longitude"));
    let mut lignes: Vec<(i64, f64, String, Vec<Value>)> = raisons
        .into_iter()
        .map(|(client, mut r)| {
            r.sort();
            let i = index[&client];
            let chiffre = reel(&t.lignes[i][ca]).unwrap_or(0.0);
            let pourquoi = r.iter().map(|(_, x)| x.as_str()).collect::<Vec<_>>().join(" ; ");
            let ligne = vec![Value::String(client.clone()), Value::from(r[0].0), Value::String(pourquoi), t.lignes[i][ville].clone(),
                             t.lignes[i][ca].clone(), t.lignes[i][lat].clone(), t.lignes[i][lon].clone()];
            (r[0].0, chiffre, client, ligne)
        })
        .collect();
    lignes.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    let mut sortie = Tableau::new(&["Client", "Priorité", "Pourquoi", "Ville", "CA 12 mois", "Latitude", "Longitude"]);
    sortie.lignes = lignes.into_iter().take(SUGGESTIONS).map(|x| x.3).collect();
    Ok(sortie)
}

/// Une étape de la tournée.
#[derive(Debug, Clone)]
pub struct Etape {
    pub ordre: usize,
    pub client: String,
    pub ville: Value,
    pub arrivee: NaiveDateTime,
    pub trajet_km: f64,
    pub telephone: Value,
    pub contact: Value,
    pub position: Position,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Total {
    pub km: f64,
    pub minutes: f64,
    /// Fin de la dernière visite, ou retour au point de départ. Aucune sans étape.
    pub fin: Option<NaiveDateTime>,
}

/// Durée en minutes, arrondie à la microseconde comme `timedelta` de Python.
fn minutes(m: f64) -> Duration {
    Duration::microseconds((m * 60_000_000.0).round_ties_even() as i64)
}

/// Tournée dans l'ordre de passage : étapes, clients sans position (ou inconnus), totaux.
/// Sans point de départ, la tournée part du premier client choisi.
pub fn calculer(base: &Base, clients: &[String], depart: Option<Position>, debut: NaiveDateTime, retour: bool)
                -> R<(Vec<Etape>, Vec<String>, Total)> {
    let tout = Filtre::periode(NaiveDate::from_ymd_opt(1, 1, 1).unwrap(), NaiveDate::from_ymd_opt(9999, 12, 31).unwrap());
    let (t, index) = fiches(base, &tout)?;
    let places: Vec<(&String, usize, Position)> =
        clients.iter().filter_map(|c| index.get(c).and_then(|i| position(&t, *i).map(|p| (c, *i, p)))).collect();
    let sans: Vec<String> = clients.iter().filter(|c| !places.iter().any(|p| p.0 == *c)).cloned().collect();
    if places.is_empty() {
        return Ok((vec![], sans, Total { km: 0.0, minutes: 0.0, fin: None }));
    }
    let positions: Vec<Position> = places.iter().map(|p| p.2).collect();
    let origine = depart.unwrap_or(positions[0]);
    let (mut precedent, mut heure, mut km) = (origine, debut, 0.0);
    let mut etapes = Vec::new();
    for (n, i) in ordre_de_passage(origine, &positions, retour).into_iter().enumerate() {
        let trajet = distance(precedent, positions[i]) * DETOUR;
        heure += minutes(trajet / VITESSE * 60.0);
        let (client, ligne, _) = places[i];
        let champ = |nom: &str| t.lignes[ligne][t.col(nom)].clone();
        etapes.push(Etape { ordre: n + 1, client: client.clone(), ville: champ("Ville"), arrivee: heure, trajet_km: dixieme(trajet),
                            telephone: champ("Téléphone"), contact: champ("Contact"), position: positions[i] });
        km += trajet;
        heure += Duration::minutes(DUREE_VISITE);
        precedent = positions[i];
    }
    if retour && depart.is_some() {
        let dernier = distance(precedent, origine) * DETOUR;
        km += dernier;
        heure += minutes(dernier / VITESSE * 60.0);
    }
    let total = (heure - debut).num_microseconds().unwrap_or(0) as f64 / 60_000_000.0;
    Ok((etapes, sans, Total { km, minutes: total, fin: Some(heure) }))
}

/// Les étapes en tableau, comme la maquette les affiche.
pub fn tableau_etapes(etapes: &[Etape]) -> Tableau {
    let mut t = Tableau::new(&["Ordre", "Client", "Ville", "Arrivée vers", "Trajet (km)", "Téléphone", "Contact"]);
    t.lignes = etapes.iter().map(|e| vec![
        Value::from(e.ordre), Value::String(e.client.clone()), e.ville.clone(), Value::String(e.arrivee.format("%H:%M").to_string()),
        nombre(e.trajet_km), e.telephone.clone(), e.contact.clone(),
    ]).collect();
    t
}

/// Clients à moins de `PROCHE` km d'une étape, pas encore choisis et sans visite faite depuis `COUVERTURE` jours.
/// Colonnes : Client, Statut, Ville, CA 12 mois, Distance (km), Près de l'étape.
pub fn sur_le_chemin(base: &Base, f: &Filtre, etapes: &[Etape], choisis: &[String], aujourdhui: NaiveDate) -> R<Tableau> {
    let mut sortie = Tableau::new(&["Client", "Statut", "Ville", "CA 12 mois", "Distance (km)", "Près de l'étape"]);
    let (t, _) = fiches(base, f)?;
    if etapes.is_empty() {
        return Ok(sortie);
    }
    let mut derniere: BTreeMap<String, NaiveDate> = BTreeMap::new();
    for v in visites(base, None, false, aujourdhui)?.into_iter().filter(|v| v.etat == "Faite") {
        derniere.entry(v.client).and_modify(|d| *d = (*d).max(v.date)).or_insert(v.date);
    }
    let seuil = aujourdhui - Duration::days(COUVERTURE);
    let (client, statut, ville, ca) = (t.col("Client"), t.col("Statut"), t.col("Ville"), t.col("CA 12 mois"));
    let mut lignes: Vec<(f64, String, Vec<Value>)> = Vec::new();
    for (i, l) in t.lignes.iter().enumerate() {
        let nom = texte_de(&l[client]);
        let Some(ici) = position(&t, i) else { continue };
        if choisis.contains(&nom) || derniere.get(&nom).is_some_and(|d| *d >= seuil) {
            continue;
        }
        let (km, pres) = etapes
            .iter()
            .map(|e| (distance(ici, e.position) * DETOUR, &e.client))
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(b.1)))
            .expect("au moins une étape");
        if km <= PROCHE {
            let chiffre = reel(&l[ca]).unwrap_or(0.0);
            lignes.push((chiffre, nom.clone(), vec![Value::String(nom), l[statut].clone(), l[ville].clone(), l[ca].clone(),
                                                    nombre(dixieme(km)), Value::String(pres.clone())]));
        }
    }
    lignes.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    sortie.lignes = lignes.into_iter().map(|x| x.2).collect();
    Ok(sortie)
}

/// Adresse postale de la fiche : « 12 rue …, 44000 Nantes ».
fn adresse(base: &Base, client: &str) -> R<String> {
    let i = infos_client(base, client)?;
    let champ = |c: &str| i.get(c).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(String::from);
    let ville: Vec<String> = [champ("code_postal"), champ("ville")].into_iter().flatten().collect();
    let ville = Some(ville.join(" ")).filter(|v| !v.is_empty());
    Ok([champ("adresse"), ville].into_iter().flatten().collect::<Vec<_>>().join(", "))
}

/// Fichier .ics : un rendez-vous par étape, à ouvrir dans Outlook ou tout autre agenda. `cree` : heure de création, en UTC.
pub fn agenda(base: &Base, etapes: &[Etape], cree: NaiveDateTime) -> R<String> {
    let texte = |x: &str| x.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n");
    let moment = |d: NaiveDateTime| d.format("%Y%m%dT%H%M%S").to_string();
    let mut lignes: Vec<String> =
        ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Shonin//Tournee//FR", "CALSCALE:GREGORIAN"].map(String::from).to_vec();
    for e in etapes {
        let joints: Vec<String> = [&e.contact, &e.telephone]
            .into_iter()
            .filter_map(|v| match v {
                Value::Null => None,
                Value::String(s) if s.is_empty() => None,
                Value::String(s) => Some(s.clone()),
                autre => Some(autre.to_string()),
            })
            .collect();
        lignes.extend([
            "BEGIN:VEVENT".into(),
            format!("UID:shonin-{}-{}@local", moment(e.arrivee), e.ordre),
            format!("DTSTAMP:{}Z", cree.format("%Y%m%dT%H%M%S")),
            format!("DTSTART:{}", moment(e.arrivee)),
            format!("DTEND:{}", moment(e.arrivee + Duration::minutes(DUREE_VISITE))),
            format!("SUMMARY:{}", texte(&format!("Visite {}", e.client))),
            format!("LOCATION:{}", texte(&adresse(base, &e.client)?)),
            format!("DESCRIPTION:{}", texte(&joints.join(" · "))),
            "END:VEVENT".into(),
        ]);
    }
    lignes.push("END:VCALENDAR".into());
    Ok(lignes.join("\r\n") + "\r\n")
}
