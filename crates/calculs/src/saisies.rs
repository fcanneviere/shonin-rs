//! Saisies faites dans la fenêtre : opérations commerciales, objectifs, conditions commerciales, et suppression d'un élément saisi.
//!
//! Chaque saisie a deux temps, comme dans la maquette (`app.py`) : `controler_…` rend le message à montrer
//! si la saisie est incomplète, puis `enregistrer_…` ajoute ou remplace l'élément.

use base::Base;

use crate::conditions::Condition;
use crate::suivi::{MESURES, Objectif, Operation, PORTEES};
use crate::R;

/// Une liste de noms passée en un seul texte : DuckDB la redécoupe (voir `liste`).
const LISTE: &str = "list_filter(string_split(?, chr(31)), lambda x: x <> '')";

fn liste(noms: &[String]) -> String {
    noms.iter().map(|n| n.trim()).filter(|n| !n.is_empty()).collect::<Vec<_>>().join("\u{1f}")
}

/// Tables où l'on peut supprimer un élément saisi (`base.SAISIES` dans la maquette).
pub const SAISIES: [&str; 4] = ["visites", "objectifs", "operations", "conditions"];

/// Ce qui manque à une opération, avec les mots de la maquette ; `None` si elle peut être enregistrée.
pub fn controler_operation(o: &Operation) -> Option<&'static str> {
    let produits = o.familles.iter().chain(&o.produits).any(|n| !n.trim().is_empty());
    if o.libelle.trim().is_empty() || !produits {
        return Some("Indiquez le nom, les deux dates et au moins une famille ou un produit.");
    }
    if o.debut > o.fin {
        return Some("La fin de l'opération est avant son début.");
    }
    None
}

/// Ajoute l'opération (`id` à 0) ou remplace celle qui porte cet identifiant. Rend son identifiant.
pub fn enregistrer_operation(base: &Base, o: &Operation) -> R<i64> {
    let valeurs: Vec<Box<dyn base::ToSql>> = vec![
        Box::new(o.libelle.trim().to_string()), Box::new(o.debut), Box::new(o.fin), Box::new(liste(&o.familles)), Box::new(liste(&o.produits)),
    ];
    if o.id == 0 {
        let t = base.requete(&format!("INSERT INTO operations (libelle, debut, fin, familles, produits) VALUES (?, ?, ?, {LISTE}, {LISTE}) RETURNING id"),
                             &valeurs)?;
        return Ok(t.lignes.first().and_then(|l| l[0].as_i64()).unwrap_or(0));
    }
    let mut v = valeurs;
    v.push(Box::new(o.id));
    base.executer(&format!("UPDATE operations SET libelle = ?, debut = ?, fin = ?, familles = {LISTE}, produits = {LISTE} WHERE id = ?"), &v)?;
    Ok(o.id)
}

/// Ce qui manque à un objectif, avec les mots de la maquette ; `None` s'il peut être enregistré.
/// Une cible nulle ou négative compte comme absente, comme dans la maquette (« Cible » part de 0).
pub fn controler_objectif(o: &Objectif) -> Option<&'static str> {
    if o.libelle.trim().is_empty() || o.cible.is_nan() || o.cible <= 0.0 {
        return Some("Indiquez le nom, la cible et les deux dates de la période.");
    }
    if o.debut > o.fin {
        return Some("La fin de la période est avant son début.");
    }
    if !MESURES.iter().any(|m| m.0 == o.mesure) {
        return Some("Choisissez la mesure de l'objectif.");
    }
    None
}

/// Ajoute l'objectif (`id` à 0) ou remplace celui qui porte cet identifiant. Rend son identifiant.
/// Une visite n'a ni famille ni produit : pour cette mesure, ces portées sont vidées.
pub fn enregistrer_objectif(base: &Base, o: &Objectif) -> R<i64> {
    let mut valeurs: Vec<Box<dyn base::ToSql>> =
        vec![Box::new(o.libelle.trim().to_string()), Box::new(o.debut), Box::new(o.fin), Box::new(o.mesure.clone()), Box::new(o.cible)];
    for p in PORTEES {
        let sans = o.mesure == "visites" && matches!(p, "familles" | "produits");
        valeurs.push(Box::new(if sans { String::new() } else { liste(o.portee(p)) }));
    }
    if o.id == 0 {
        let sql = format!("INSERT INTO objectifs (libelle, debut, fin, mesure, cible, {}) VALUES (?, ?, ?, ?, ?, {}) RETURNING id",
                          PORTEES.join(", "), [LISTE; 7].join(", "));
        return Ok(base.requete(&sql, &valeurs)?.lignes.first().and_then(|l| l[0].as_i64()).unwrap_or(0));
    }
    valeurs.push(Box::new(o.id));
    let champs: Vec<String> = PORTEES.iter().map(|p| format!("{p} = {LISTE}")).collect();
    base.executer(&format!("UPDATE objectifs SET libelle = ?, debut = ?, fin = ?, mesure = ?, cible = ?, {} WHERE id = ?", champs.join(", ")),
                  &valeurs)?;
    Ok(o.id)
}

/// Types de condition, et leur nom à l'écran (`base.GENRES_CONDITION` dans la maquette).
pub const GENRES_CONDITION: [(&str, &str); 3] = [("quantite", "Remise sur quantité"), ("montant", "Remise sur montant"), ("gratuite", "Unités gratuites")];

/// Pour qui vaut une condition : tous les clients, un groupement ou un client (le nom est dans la condition).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pour {
    Tous,
    Groupement,
    Client,
}

/// Ce qui manque à une condition, avec les mots de la maquette ; `None` si elle peut être enregistrée.
/// `limitee` : la durée est limitée, il faut alors les deux dates.
pub fn controler_condition(c: &Condition, pour: Pour, limitee: bool) -> Option<&'static str> {
    let nom = |n: &Option<String>| n.as_deref().is_some_and(|x| !x.trim().is_empty());
    if c.libelle.trim().is_empty() || (pour == Pour::Groupement && !nom(&c.groupement)) || (pour == Pour::Client && !nom(&c.client)) {
        return Some("Indiquez le nom, et le groupement ou le client choisi.");
    }
    if !GENRES_CONDITION.iter().any(|g| g.0 == c.genre) {
        return Some("Choisissez le type de condition.");
    }
    let gratuite = c.genre == "gratuite";
    if c.seuil.is_nan() || c.seuil <= 0.0 || (!gratuite && (c.remise.is_nan() || c.remise <= 0.0)) || (gratuite && !(c.offerts >= 1.0)) {
        return Some("Indiquez un seuil et une remise plus grands que zéro.");
    }
    if !gratuite && c.remise >= 100.0 {
        return Some("La remise doit rester sous 100 %.");
    }
    if limitee && (c.debut.is_none() || c.fin.is_none()) {
        return Some("Indiquez les deux dates.");
    }
    if let (Some(d), Some(f)) = (c.debut, c.fin) && d > f {
        return Some("La fin est avant le début.");
    }
    None
}

/// Ajoute la condition (`id` à 0) ou remplace celle qui porte cet identifiant. Rend son identifiant.
/// Seul le nom qui correspond à `pour` est gardé ; une remise pour les unités gratuites, ou des unités offertes pour une remise, sont ignorées.
pub fn enregistrer_condition(base: &Base, c: &Condition, pour: Pour, limitee: bool) -> R<i64> {
    let nom = |n: &Option<String>| n.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
    let client = if pour == Pour::Client { nom(&c.client) } else { None };
    let groupement = if pour == Pour::Groupement { nom(&c.groupement) } else { None };
    let gratuite = c.genre == "gratuite";
    let (debut, fin) = if limitee { (c.debut, c.fin) } else { (None, None) };
    let valeurs: Vec<Box<dyn base::ToSql>> = vec![
        Box::new(c.libelle.trim().to_string()), Box::new(client), Box::new(groupement), Box::new(liste(&c.familles)), Box::new(liste(&c.produits)),
        Box::new(c.genre.clone()), Box::new(c.seuil), Box::new(if gratuite { None } else { Some(c.remise) }),
        Box::new(if gratuite { Some(c.offerts) } else { None }), Box::new(debut), Box::new(fin),
        Box::new(c.remarque.as_deref().map(str::trim).filter(|r| !r.is_empty()).map(String::from)),
    ];
    let champs = ["libelle", "client", "groupement", "familles", "produits", "genre", "seuil", "remise", "offerts", "debut", "fin", "remarque"];
    let marque = |c: &str| if matches!(c, "familles" | "produits") { LISTE } else { "?" };
    if c.id == 0 {
        let sql = format!("INSERT INTO conditions ({}) VALUES ({}) RETURNING id", champs.join(", "),
                          champs.iter().map(|c| marque(c)).collect::<Vec<_>>().join(", "));
        return Ok(base.requete(&sql, &valeurs)?.lignes.first().and_then(|l| l[0].as_i64()).unwrap_or(0));
    }
    let mut v = valeurs;
    v.push(Box::new(c.id));
    let sql = format!("UPDATE conditions SET {} WHERE id = ?", champs.iter().map(|c| format!("{c} = {}", marque(c))).collect::<Vec<_>>().join(", "));
    base.executer(&sql, &v)?;
    Ok(c.id)
}

/// Supprime un élément saisi. Une table hors de `SAISIES` est refusée.
pub fn supprimer(base: &Base, table: &str, id: i64) -> R<()> {
    if !SAISIES.contains(&table) {
        return Err(crate::Erreur::Option(format!("suppression refusée : {table}")));
    }
    base.executer(&format!("DELETE FROM {table} WHERE id = ?"), &[Box::new(id)])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suivi::liste_operations;
    use chrono::NaiveDate;

    fn jour(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn operation_ajoutee_modifiee_puis_supprimee() {
        let base = Base::en_memoire(false).unwrap();
        let mut o = Operation { id: 0, libelle: " Quinzaine du comté ".into(), debut: jour("2027-03-01"), fin: jour("2027-03-15"),
                                familles: vec![], produits: vec!["Comté 12 mois".into(), " ".into()] };
        assert_eq!(controler_operation(&o), None);
        o.id = enregistrer_operation(&base, &o).unwrap();
        let lues = liste_operations(&base).unwrap();
        assert_eq!(lues.len(), 1);
        assert_eq!((lues[0].libelle.as_str(), lues[0].produits.clone(), lues[0].familles.len()), ("Quinzaine du comté", vec!["Comté 12 mois".to_string()], 0));

        o.familles = vec!["Fromages".into()];
        o.fin = jour("2027-03-20");
        enregistrer_operation(&base, &o).unwrap();
        let lues = liste_operations(&base).unwrap();
        assert_eq!((lues.len(), lues[0].fin, lues[0].familles.clone()), (1, jour("2027-03-20"), vec!["Fromages".to_string()]));

        supprimer(&base, "operations", o.id).unwrap();
        assert!(liste_operations(&base).unwrap().is_empty());
        assert!(supprimer(&base, "lignes", 1).is_err());
    }

    #[test]
    fn objectif_ajoute_modifie_puis_supprime() {
        use crate::suivi::liste_objectifs;
        let base = Base::en_memoire(false).unwrap();
        let mut portees: [Vec<String>; 7] = Default::default();
        portees[PORTEES.iter().position(|p| *p == "familles").unwrap()] = vec!["Surgelés".into()];
        portees[PORTEES.iter().position(|p| *p == "villes").unwrap()] = vec!["Nantes".into(), "".into()];
        let mut o = Objectif { id: 0, libelle: "Surgelés à Nantes".into(), debut: jour("2027-01-01"), fin: jour("2027-12-31"),
                               mesure: "ca".into(), cible: 25_000.0, portees };
        assert_eq!(controler_objectif(&o), None);
        o.id = enregistrer_objectif(&base, &o).unwrap();
        let lu = &liste_objectifs(&base).unwrap()[0];
        assert_eq!((lu.portee("familles").clone(), lu.portee("villes").clone(), lu.portee("clients").len(), lu.cible),
                   (vec!["Surgelés".to_string()], vec!["Nantes".to_string()], 0, 25_000.0));

        // Des visites : la famille est retirée.
        o.mesure = "visites".into();
        o.cible = 120.0;
        enregistrer_objectif(&base, &o).unwrap();
        let tous = liste_objectifs(&base).unwrap();
        assert_eq!((tous.len(), tous[0].mesure.as_str(), tous[0].portee("familles").len(), tous[0].portee("villes").len()), (1, "visites", 0, 1));

        supprimer(&base, "objectifs", o.id).unwrap();
        assert!(liste_objectifs(&base).unwrap().is_empty());
    }

    #[test]
    fn objectif_incomplet_refuse() {
        let o = Objectif { id: 0, libelle: "CA".into(), debut: jour("2027-01-01"), fin: jour("2027-12-31"), mesure: "ca".into(), cible: 0.0,
                           portees: Default::default() };
        assert_eq!(controler_objectif(&o), Some("Indiquez le nom, la cible et les deux dates de la période."));
        assert_eq!(controler_objectif(&Objectif { cible: 10.0, mesure: "marge".into(), ..o.clone() }), Some("Choisissez la mesure de l'objectif."));
        assert_eq!(controler_objectif(&Objectif { cible: 10.0, libelle: " ".into(), ..o }),
                   Some("Indiquez le nom, la cible et les deux dates de la période."));
    }

    fn condition(libelle: &str, genre: &str, seuil: f64, remise: f64, offerts: f64) -> Condition {
        Condition { id: 0, libelle: libelle.into(), client: None, groupement: None, familles: vec![], produits: vec![], genre: genre.into(), seuil,
                    remise, offerts, debut: None, fin: None, remarque: None }
    }

    #[test]
    fn condition_ajoutee_modifiee_puis_supprimee() {
        use crate::conditions::liste;
        let base = Base::en_memoire(false).unwrap();
        // Un 12+1 pour un client : la remise saisie avant de changer de type est ignorée, le groupement aussi.
        let mut c = Condition { client: Some("Bistrot du Port".into()), groupement: Some("Resto Plus".into()), produits: vec!["Beurre doux 5 kg".into()],
                                remarque: Some("  ".into()), debut: Some(jour("2027-01-01")), fin: Some(jour("2027-06-30")),
                                ..condition(" 12+1 beurre ", "gratuite", 12.0, 3.0, 1.0) };
        assert_eq!(controler_condition(&c, Pour::Client, true), None);
        c.id = enregistrer_condition(&base, &c, Pour::Client, true).unwrap();
        let lue = &liste(&base).unwrap()[0];
        assert_eq!((lue.libelle.as_str(), lue.client.as_deref(), lue.groupement.as_deref(), lue.remise, lue.offerts, lue.remarque.as_deref(), lue.fin),
                   ("12+1 beurre", Some("Bistrot du Port"), None, 0.0, 1.0, None, Some(jour("2027-06-30"))));
        let remise: Option<f64> = base.ligne("SELECT remise FROM conditions", &[], |r| r.get(0)).unwrap();
        assert_eq!(remise, None);

        // Devient une remise sur montant pour tous, sans durée.
        c.genre = "montant".into();
        c.seuil = 500.0;
        enregistrer_condition(&base, &c, Pour::Tous, false).unwrap();
        let tous = liste(&base).unwrap();
        assert_eq!((tous.len(), tous[0].client.clone(), tous[0].remise, tous[0].debut), (1, None, 3.0, None));
        let offerts: Option<f64> = base.ligne("SELECT offerts FROM conditions", &[], |r| r.get(0)).unwrap();
        assert_eq!(offerts, None);

        supprimer(&base, "conditions", c.id).unwrap();
        assert!(liste(&base).unwrap().is_empty());
    }

    #[test]
    fn condition_incomplete_refusee() {
        let c = condition("Remise", "quantite", 10.0, 3.0, 0.0);
        assert_eq!(controler_condition(&c, Pour::Tous, false), None);
        assert_eq!(controler_condition(&c, Pour::Client, false), Some("Indiquez le nom, et le groupement ou le client choisi."));
        assert_eq!(controler_condition(&Condition { remise: 0.0, ..c.clone() }, Pour::Tous, false),
                   Some("Indiquez un seuil et une remise plus grands que zéro."));
        assert_eq!(controler_condition(&Condition { genre: "gratuite".into(), ..c.clone() }, Pour::Tous, false),
                   Some("Indiquez un seuil et une remise plus grands que zéro."));
        assert_eq!(controler_condition(&Condition { debut: Some(jour("2027-01-01")), ..c.clone() }, Pour::Tous, true), Some("Indiquez les deux dates."));
        assert_eq!(controler_condition(&Condition { debut: Some(jour("2027-02-01")), fin: Some(jour("2027-01-01")), ..c.clone() }, Pour::Tous, true),
                   Some("La fin est avant le début."));
        assert_eq!(controler_condition(&Condition { remise: 100.0, ..c }, Pour::Tous, false), Some("La remise doit rester sous 100 %."));
    }

    #[test]
    fn operation_incomplete_refusee() {
        let o = Operation { id: 0, libelle: "Promotion".into(), debut: jour("2027-03-01"), fin: jour("2027-03-15"), familles: vec![], produits: vec![] };
        assert!(controler_operation(&o).is_some());
        let o = Operation { familles: vec!["Fromages".into()], fin: jour("2027-02-01"), ..o };
        assert_eq!(controler_operation(&o), Some("La fin de l'opération est avant son début."));
    }
}
