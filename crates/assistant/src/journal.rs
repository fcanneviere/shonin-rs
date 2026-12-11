//! Le journal de l'assistant : les questions posées et ce qui en a été fait, et ce qu'il dit de la qualité des réponses
//! (`qualite` de la maquette). Il reste sur la machine.

use base::Base;
use serde_json::{Value, json};

type R<T> = base::Resultat<T>;

/// Les questions, les plus récentes d'abord : moment, question, chemin, ligne « Calcul », réponse, fiche du modèle, attente, version.
pub fn questions(base: &Base) -> R<base::Tableau> {
    Ok(base.requete(r#"SELECT strftime(moment, '%Y-%m-%d %H:%M:%S') AS "Moment", question AS "Question", chemin AS "Chemin",
                              perimetre AS "Calcul", reponse AS "Réponse", fiche AS "Fiche du modèle", duree AS "Attente (s)",
                              version AS "Version"
                       FROM journal ORDER BY moment DESC"#, &[])?)
}

/// Par où passent les questions, l'attente du modèle, et combien de ses propositions sont confirmées.
/// Une proposition est confirmée si la même question est lancée d'un clic, avec le même outil, dans l'heure.
pub fn qualite(base: &Base) -> R<Value> {
    let chemins = base.requete("SELECT chemin, count(*) FROM journal WHERE chemin IS NOT NULL GROUP BY 1 ORDER BY 1", &[])?;
    let total: i64 = chemins.lignes.iter().filter_map(|l| l[1].as_i64()).sum();
    let regles: i64 = chemins.lignes.iter().filter(|l| l[0].as_str() == Some("règles")).filter_map(|l| l[1].as_i64()).sum();
    let (moyenne, max): (Option<f64>, Option<f64>) =
        base.ligne("SELECT avg(duree), max(duree) FROM journal WHERE chemin IN ('modèle', 'indisponible')", &[], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let t = base.requete("
        SELECT outil, count(*) AS proposees, count(*) FILTER (WHERE confirmee) AS confirmees FROM (
            SELECT p.outil, EXISTS (SELECT 1 FROM journal c WHERE c.chemin = 'confirmé' AND c.question = p.question AND c.outil = p.outil
                                    AND c.moment BETWEEN p.moment AND p.moment + INTERVAL 1 HOUR) AS confirmee
            FROM journal p WHERE p.chemin = 'modèle' AND p.outil IS NOT NULL)
        GROUP BY 1 ORDER BY 2 DESC, 1", &[])?;
    let propositions: Vec<Value> = t.lignes.iter().map(|l| {
        let outil = l[0].as_str().unwrap_or_default();
        let (p, c) = (l[1].as_i64().unwrap_or(0), l[2].as_i64().unwrap_or(0));
        json!({ "analyse": calculs::outil(outil).map_or(outil, |o| o.libelle), "proposees": p, "confirmees": c,
                "taux": if p > 0 { Some(c as f64 / p as f64) } else { None } })
    }).collect();
    let proposees: i64 = propositions.iter().filter_map(|p| p["proposees"].as_i64()).sum();
    let confirmees: i64 = propositions.iter().filter_map(|p| p["confirmees"].as_i64()).sum();
    Ok(json!({
        "total": total, "sans_modele": if total > 0 { Some(regles as f64 / total as f64) } else { None },
        "confirmees": if proposees > 0 { Some(confirmees as f64 / proposees as f64) } else { None },
        "duree_moyenne": moyenne, "duree_max": max, "propositions": propositions,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualite_du_journal() {
        let base = Base::en_memoire(false).unwrap();
        for (moment, question, outil, chemin, duree) in [
            ("2026-12-08 10:00:00", "CA de Moreau", None, "règles", None),
            ("2026-12-08 10:05:00", "qui baisse ?", Some("clients_en_baisse"), "modèle", Some(4.0)),
            ("2026-12-08 10:06:00", "qui baisse ?", Some("clients_en_baisse"), "confirmé", None),
            ("2026-12-08 11:00:00", "marges ?", Some("marges"), "modèle", Some(6.0)),
            ("2026-12-08 13:00:00", "marges ?", Some("marges"), "confirmé", None),
        ] {
            base.executer("INSERT INTO journal (moment, question, outil, chemin, duree) VALUES (?::TIMESTAMP, ?, ?, ?, ?)",
                          &[Box::new(moment), Box::new(question), Box::new(outil), Box::new(chemin), Box::new(duree)]).unwrap();
        }
        let q = qualite(&base).unwrap();
        assert_eq!((q["total"].as_i64(), q["sans_modele"].as_f64(), q["confirmees"].as_f64(), q["duree_moyenne"].as_f64(), q["duree_max"].as_f64()),
                   (Some(5), Some(0.2), Some(0.5), Some(5.0), Some(6.0)));
        // Confirmée dans l'heure pour la baisse ; deux heures après pour les marges : pas confirmée.
        let p = q["propositions"].as_array().unwrap();
        assert_eq!(p.iter().map(|x| (x["analyse"].as_str().unwrap(), x["confirmees"].as_i64().unwrap())).collect::<Vec<_>>(),
                   vec![("En baisse sur un an", 1), ("Marges", 0)]);
        let t = questions(&base).unwrap();
        assert_eq!((t.lignes.len(), t.lignes[0][1].as_str()), (5, Some("marges ?")));
    }
}
