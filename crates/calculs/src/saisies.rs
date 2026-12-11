//! Saisies faites dans la fenêtre : opérations commerciales, et suppression d'un élément saisi.
//!
//! Chaque saisie a deux temps, comme dans la maquette (`app.py`) : `controler_…` rend le message à montrer
//! si la saisie est incomplète, puis `enregistrer_…` ajoute ou remplace l'élément.

use base::Base;

use crate::suivi::Operation;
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
    fn operation_incomplete_refusee() {
        let o = Operation { id: 0, libelle: "Promotion".into(), debut: jour("2027-03-01"), fin: jour("2027-03-15"), familles: vec![], produits: vec![] };
        assert!(controler_operation(&o).is_some());
        let o = Operation { familles: vec!["Fromages".into()], fin: jour("2027-02-01"), ..o };
        assert_eq!(controler_operation(&o), Some("La fin de l'opération est avant son début."));
    }
}
