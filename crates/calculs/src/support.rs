//! Support de visite : une présentation Bento (`bento/slides`) que le commercial montre au client, dans le point de vente.
//!
//! Deux couches :
//! - les diapositives, vues par le client : ses produits habituels, les produits à lui proposer avec leurs arguments,
//!   les conditions et les paliers à sa portée, les opérations en cours ;
//! - les notes du présentateur, lues par le commercial seul : ce qu'il faut régler d'abord, les questions à poser, le risque.
//!
//! Rien d'interne ne va sur une diapositive : ni marge, ni prix plancher, ni impayé, ni risque, ni remise comparée.
//! Tout chiffre vient d'un calcul sur la base. Le fichier lui-même (le lecteur Bento) est assemblé par l'application.

use base::{Base, Filtre, euros, jour, nb};
use chrono::{Datelike, NaiveDate};
use serde_json::{Value, json};

use crate::analyses::{date_de, douze_mois, texte_de};
use crate::{Options, R, catalogue, competences, conditions, suivi};

/// Lignes de la table des produits habituels, en-tête compris.
const PRODUITS_MAX: usize = 7;
/// Produits à proposer, une diapositive chacun.
const PROPOSITIONS_MAX: usize = 3;
/// Une opération qui commence dans ces jours-là est annoncée.
const OPERATION_AVANT: i64 = 45;

const FOND: &str = "#FFFFFF";
const ENCRE: &str = "#1E2A3A";
const GRIS: &str = "#5B6673";
const ACCENT: &str = "#C8553D";
const CARTE: &str = "#F4F1EC";
const POLICE: &str = "'Segoe UI', system-ui, sans-serif";

/// Texte sûr dans le HTML d'un élément.
fn html(texte: &str) -> String {
    texte.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Le texte de la préparation, sans les marques de mise en forme : pour les notes du présentateur.
fn brut(texte: &str) -> String {
    let mut s = String::with_capacity(texte.len());
    let mut car = texte.chars().peekable();
    while let Some(c) = car.next() {
        match c {
            '\\' => {
                if let Some(n) = car.next() {
                    s.push(n);
                }
            }
            '*' => {}
            _ => s.push(c),
        }
    }
    s.replace("  \n", "\n")
}

/// Morceaux de la préparation, par titre en gras en tête de bloc.
fn blocs(texte: &str) -> Vec<(String, String)> {
    texte.split("\n\n").fold(Vec::new(), |mut v: Vec<(String, String)>, b| {
        if let Some(reste) = b.strip_prefix("**") {
            let fin = reste.find("**").unwrap_or(reste.len());
            v.push((brut(&reste[..fin]), brut(b)));
        } else if let Some(dernier) = v.last_mut() {
            dernier.1 += &format!("\n\n{}", brut(b));
        } else {
            v.push((String::new(), brut(b)));
        }
        v
    })
}

fn texte(id: &str, x: i64, y: i64, w: i64, h: i64, contenu: &str, taille: i64, gras: i64, couleur: &str) -> Value {
    json!({ "id": id, "type": "text", "x": x, "y": y, "w": w, "h": h, "rotation": 0, "opacity": 1,
            "html": contenu, "fontSize": taille, "fontFamily": POLICE, "fontWeight": gras, "color": couleur,
            "align": "left", "valign": "top", "lineHeight": 1.2 })
}

fn rectangle(id: &str, x: i64, y: i64, w: i64, h: i64, couleur: &str, arrondi: i64) -> Value {
    json!({ "id": id, "type": "shape", "shape": "rect", "x": x, "y": y, "w": w, "h": h, "rotation": 0, "opacity": 1,
            "fill": couleur, "stroke": "none", "strokeWidth": 0, "radius": arrondi })
}

fn tableau(id: &str, y: i64, h: i64, colonnes: &[f64], lignes: Vec<Vec<String>>) -> Value {
    json!({ "id": id, "type": "table", "x": 96, "y": y, "w": 1088, "h": h, "rotation": 0, "opacity": 1, "header": true,
            "columns": colonnes.iter().map(|w| json!({ "w": w })).collect::<Vec<_>>(),
            "rows": lignes.into_iter().map(|l| json!({ "cells": l.into_iter().map(|c| json!({ "html": c })).collect::<Vec<_>>() }))
                .collect::<Vec<_>>(),
            "style": { "headerBg": ENCRE, "headerColor": "#FFFFFF", "zebra": "rgba(30,42,58,0.05)", "borderColor": "rgba(30,42,58,0.14)",
                       "borderWidth": 1, "cellPadX": 16, "cellPadY": 10, "fontSize": 20, "color": ENCRE, "radius": 10 },
            "fx": { "enter": "fade-up" } })
}

/// Diapositive de contenu : le nom du client en haut, la barre d'accent et le titre, qui glissent d'une diapositive à l'autre.
fn diapo(id: &str, client: &str, titre: &str, mut elements: Vec<Value>, notes: String) -> Value {
    let mut tout = vec![
        texte("client", 96, 40, 900, 28, &html(client), 16, 600, GRIS),
        rectangle("barre", 96, 76, 64, 6, ACCENT, 3),
        json!({ "id": "titre", "type": "text", "x": 96, "y": 96, "w": 1088, "h": 64, "rotation": 0, "opacity": 1, "role": "title",
                "html": html(titre), "fontSize": 44, "fontFamily": POLICE, "fontWeight": 800, "color": ENCRE,
                "align": "left", "valign": "top", "lineHeight": 1.15 }),
    ];
    tout.append(&mut elements);
    json!({ "id": id, "background": FOND, "transition": "morph", "notes": notes, "elements": tout })
}

/// Marque d'un support dans ses propriétés (mots-clés) : elle permet de retrouver le support d'un client,
/// même enregistré ailleurs après retouche.
pub fn marque(client: &str) -> String {
    format!("Shonin, support de visite : {client}")
}

/// Le sujet d'un support, dans ses propriétés : il donne le jour pour lequel il a été calculé.
pub fn sujet(jour_du_support: NaiveDate) -> String {
    format!("Visite du {}", jour(jour_du_support))
}

/// La copie à laisser au client : sans les notes du présentateur ni les commentaires, en lecture seule (Bento s'ouvre
/// directement en présentation). Le document vient du support, retouché ou non par le commercial.
pub fn copie_client(mut doc: Value) -> Value {
    if let Some(o) = doc.as_object_mut() {
        for cle in ["collab", "comments", "docId", "template"] {
            o.remove(cle);
        }
        o.insert("readonly".into(), json!(true));
    }
    for d in doc["slides"].as_array_mut().into_iter().flatten() {
        if let Some(o) = d.as_object_mut() {
            o.remove("notes");
            o.remove("comments");
        }
    }
    if let Some(t) = doc["title"].as_str() {
        doc["title"] = json!(format!("{t} (copie client)"));
    }
    doc
}

/// Le support de visite d'un client, au format `bento/slides`. `commercial` : le nom affiché sur la couverture.
pub fn support_visite(base: &Base, aujourdhui: NaiveDate, client: &str, commercial: &str) -> R<Value> {
    let o = Options { aujourdhui: Some(aujourdhui), ..Options::default() };
    let mut f = Filtre::periode(NaiveDate::from_ymd_opt(aujourdhui.year(), 1, 1).unwrap(), aujourdhui);
    f.client = vec![client.to_string()];
    let prepa = competences::preparer_visite(base, &f, &o)?;
    let morceaux = blocs(&prepa.texte);
    let morceau = |debut: &str| morceaux.iter().find(|(t, _)| t.starts_with(debut)).map(|(_, b)| b.clone());
    let mut diapos = Vec::new();
    let mut recap: Vec<String> = Vec::new();

    // Couverture. Ses notes : la préparation entière, pour la relire avant d'entrer.
    let briefing = morceaux.iter().map(|(_, b)| b.as_str()).collect::<Vec<_>>().join("\n\n");
    diapos.push(json!({ "id": "couverture", "background": ENCRE, "transition": "none", "notes": briefing, "elements": [
        texte("date", 96, 200, 1088, 32, &format!("Visite du {}", jour(aujourdhui)), 24, 600, "#E9C2B8"),
        rectangle("barre", 96, 250, 160, 8, ACCENT, 4),
        json!({ "id": "titre", "type": "text", "x": 96, "y": 284, "w": 1088, "h": 180, "rotation": 0, "opacity": 1, "role": "title",
                "html": html(client), "fontSize": 68, "fontFamily": POLICE, "fontWeight": 800, "color": "#FFFFFF",
                "align": "left", "valign": "top", "lineHeight": 1.1 }),
        texte("commercial", 96, 560, 1088, 32, &html(commercial), 22, 400, "#C9D1DB"),
    ]}));

    // Produits habituels : ce qu'il commande, et ce qui est à recommander. Les produits abandonnés restent dans les notes.
    let ruptures = catalogue::ruptures(base, aujourdhui)?;
    let mut a_recommander = Vec::new();
    if let Some(t) = &prepa.tableau {
        let (cp, cv, cq, cd) = (t.col("Produit"), t.col("À voir"), t.col("Quantité habituelle"), t.col("Dernière commande"));
        let gardes: Vec<&Vec<Value>> = t.lignes.iter().filter(|l| l[cv].as_str() != Some("Abandonné ?")).collect();
        if !gardes.is_empty() {
            let mut lignes = vec![vec!["Produit".into(), "Quantité habituelle".into(), "Dernière commande".into(), "".into()]];
            // La quantité habituelle est une médiane : arrondie à l'unité supérieure devant le client (8,5 → 9).
            for l in gardes.iter().take(PRODUITS_MAX) {
                let produit = texte_de(&l[cp]);
                let etat = match ruptures.get(&produit) {
                    Some(d) => format!("Indisponible jusqu'au {}", jour(*d)),
                    None if l[cv].as_str() == Some("À recommander") => "<b>À recommander</b>".into(),
                    None => String::new(),
                };
                if l[cv].as_str() == Some("À recommander") && !ruptures.contains_key(&produit) {
                    a_recommander.push(produit.clone());
                }
                lignes.push(vec![html(&produit), l[cq].as_f64().map_or(String::new(), |q| conditions::quantite(q.ceil())),
                                 date_de(&l[cd]).map_or(String::new(), jour), etat]);
            }
            let n = lignes.len() as i64;
            let hauteur = (56 * n).min(440);
            let mut elements = vec![tableau("produits", 196, hauteur, &[2.2, 1.2, 1.2, 1.6], lignes)];
            if gardes.len() > PRODUITS_MAX {
                elements.push(texte("suite", 96, 196 + hauteur + 12, 1088, 28, &format!("Et {}", nb((gardes.len() - PRODUITS_MAX) as i64,
                    "autre produit")), 18, 400, GRIS));
            }
            let notes = [morceau("En rupture"), morceau("Questions à poser")].into_iter().flatten().collect::<Vec<_>>().join("\n\n");
            diapos.push(diapo("habituels", client, "Vos produits habituels", elements, notes));
        }
    }
    if !a_recommander.is_empty() {
        recap.push(format!("<b>À recommander</b> : {}", html(&a_recommander.join(", "))));
    }

    // Produits à proposer : une diapositive chacun, avec les arguments du catalogue.
    let mut proposes = Vec::new();
    if prepa.tableau.is_some() {
        let options = Options { limite: Some(PROPOSITIONS_MAX + ruptures.len()), ..Options::default() };
        if let Some(t) = crate::analyses::produits_a_proposer(base, &f, &options)?.tableau {
            let (cp, cn) = (t.col("Produit"), t.col("Clients semblables acheteurs"));
            proposes = t.lignes.iter().map(|l| (texte_de(&l[cp]), l[cn].as_i64().unwrap_or(0)))
                .filter(|(p, _)| !ruptures.contains_key(p)).take(PROPOSITIONS_MAX).collect();
        }
    }
    for (i, (produit, acheteurs)) in proposes.iter().enumerate() {
        let infos = catalogue::infos_produit(base, produit)?;
        let mut ligne: Vec<String> = ["famille", "conditionnement"].iter().filter_map(|c| infos.texte(c)).collect();
        if let Some(p) = infos.nombre("prix") {
            ligne.push(format!("Prix tarif : {} HT", catalogue::prix(p)));
        }
        let mut elements = vec![texte("fiche", 96, 168, 1088, 30, &html(&ligne.join(" · ")), 22, 400, GRIS)];
        let args = base.requete("SELECT levier, caracteristique, avantage, preuve FROM arguments WHERE produit = ? ORDER BY rang LIMIT 3",
                                &[Box::new(produit.clone())])?;
        let mut preuves = Vec::new();
        if args.est_vide() {
            if let Some(p) = infos.texte("presentation") {
                elements.push(texte("presentation", 96, 232, 1088, 300, &html(&p), 26, 400, ENCRE));
            }
        }
        let n = args.lignes.len() as i64;
        let largeur = if n == 0 { 0 } else { (1088 - 34 * (n - 1)) / n };
        for (k, l) in args.lignes.iter().enumerate() {
            let x = 96 + k as i64 * (largeur + 34);
            let champ = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from);
            let mut carte = rectangle(&format!("carte{i}_{k}"), x, 232, largeur, 230, CARTE, 14);
            carte["fx"] = json!({ "enter": "fade-up", "order": k });
            elements.push(carte);
            let mut morceaux = Vec::new();
            if let Some(levier) = champ(&l[0]) {
                morceaux.push(texte(&format!("levier{i}_{k}"), x + 24, 256, largeur - 48, 26, &html(&levier.to_uppercase()), 16, 700, ACCENT));
            }
            morceaux.push(texte(&format!("avantage{i}_{k}"), x + 24, 290, largeur - 48, 110, &html(&texte_de(&l[2])), 26, 700, ENCRE));
            if let Some(c) = champ(&l[1]) {
                morceaux.push(texte(&format!("caracteristique{i}_{k}"), x + 24, 408, largeur - 48, 44, &html(&c), 18, 400, GRIS));
            }
            for mut m in morceaux {
                m["fx"] = json!({ "enter": "fade-up", "order": k });
                elements.push(m);
            }
            if let Some(p) = champ(&l[3]) {
                preuves.push(format!("Preuve : {p}"));
            }
        }
        if *acheteurs > 0 {
            elements.push(texte("adopte", 96, 500, 1088, 32, &format!("Déjà choisi par {} aux habitudes d'achat proches des vôtres",
                                                                       nb(*acheteurs, "client")), 22, 600, ACCENT));
        }
        let mut notes = vec![format!("Question : « Utilisez-vous {produit} ? Si oui, chez qui l'achetez-vous ? »")];
        notes.extend(preuves);
        diapos.push(diapo(&format!("proposition{i}"), client, produit, elements, notes.join("\n")));
    }
    if !proposes.is_empty() {
        recap.push(format!("<b>À découvrir</b> : {}", html(&proposes.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>().join(", "))));
    }

    // Conditions commerciales qui le concernent, et les paliers à sa portée.
    let liste = conditions::applicables(base, client, aujourdhui)?;
    if !liste.is_empty() {
        let mut lignes = vec![vec!["Condition".into(), "Avantage".into(), "Sur".into(), "Pour vous".into()]];
        let mut notes = Vec::new();
        for c in liste.iter().take(PRODUITS_MAX) {
            let b = conditions::bilan(base, client, c)?;
            let portee = match b.avis {
                "proche" | "regrouper" => {
                    recap.push(format!("<b>{}</b> : {}", html(&c.libelle), html(&b.levier)));
                    format!("<b>{}</b>", html(&b.levier))
                }
                "souvent" => "Vous en profitez déjà".into(),
                _ => String::new(),
            };
            let validite = conditions::validite(c);
            let sur = if c.debut.is_none() && c.fin.is_none() { conditions::perimetre(c) } else { format!("{}, {validite}", conditions::perimetre(c)) };
            lignes.push(vec![html(&c.libelle), html(&conditions::avantage(c)), html(&sur), portee]);
            notes.push(format!("{} : {}", c.libelle, b.phrase));
        }
        let n = lignes.len() as i64;
        diapos.push(diapo("conditions", client, "Vos conditions", vec![tableau("conditions", 196, (90 * n).min(440), &[1.6, 1.2, 1.6, 1.8], lignes)],
                          notes.join("\n")));
    }

    // Opérations en cours, ou qui commencent bientôt.
    let operations: Vec<suivi::Operation> = suivi::liste_operations(base)?.into_iter()
        .filter(|op| op.fin >= aujourdhui && (op.debut - aujourdhui).num_days() <= OPERATION_AVANT).collect();
    if !operations.is_empty() {
        let mut lignes = vec![vec!["Opération".into(), "Période".into(), "Sur".into()]];
        for op in operations.iter().take(PRODUITS_MAX) {
            let sur: Vec<&String> = op.familles.iter().chain(&op.produits).collect();
            lignes.push(vec![html(&op.libelle), format!("du {} au {}", jour(op.debut), jour(op.fin)),
                             html(&sur.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "))]);
        }
        let n = lignes.len() as i64;
        diapos.push(diapo("operations", client, "En ce moment", vec![tableau("operations", 196, (70 * n).min(440), &[1.6, 1.4, 2.0], lignes)], String::new()));
    }

    // Pour conclure : ce qui a été proposé, en une diapositive.
    if !recap.is_empty() {
        let n = recap.len() as i64;
        let corps = recap.iter().map(|x| format!("• {x}")).collect::<Vec<_>>().join("<br><br>");
        let notes = morceau("Questions à poser").map(|q| q.lines().filter(|l| l.starts_with("Avant de partir")).collect::<Vec<_>>().join("\n"))
            .unwrap_or_default();
        diapos.push(diapo("recapitulatif", client, "Pour résumer", vec![texte("resume", 96, 196, 1088, 70 * n + 40, &corps, 26, 400, ENCRE)], notes));
    }

    // En réserve, montrée seulement s'il la demande : ses commandes des 12 derniers mois, mois par mois.
    if prepa.tableau.is_some() {
        let an = douze_mois(base)?;
        let t = base.requete("SELECT strftime(date_vente, '%Y-%m') AS m, sum(montant)::DOUBLE FROM commandes
                              WHERE client = ? AND date_vente BETWEEN ? AND ? GROUP BY 1",
                             &[Box::new(client.to_string()), Box::new(an.debut), Box::new(an.fin)])?;
        let par_mois: std::collections::BTreeMap<String, f64> = t.lignes.iter().map(|l| (texte_de(&l[0]), l[1].as_f64().unwrap_or(0.0))).collect();
        const MOIS: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
        let (mut noms, mut valeurs) = (Vec::new(), Vec::new());
        let mut d = NaiveDate::from_ymd_opt(an.debut.year(), an.debut.month(), 1).unwrap();
        while d <= an.fin {
            noms.push(format!("{} {}", MOIS[d.month0() as usize], d.year() % 100));
            valeurs.push(par_mois.get(&d.format("%Y-%m").to_string()).copied().unwrap_or(0.0).round());
            d = d.checked_add_months(chrono::Months::new(1)).unwrap();
        }
        let total: f64 = par_mois.values().sum();
        let graphique = json!({ "id": "graphique", "type": "chart", "x": 96, "y": 196, "w": 1088, "h": 420, "rotation": 0, "opacity": 1,
            "preset": "bar", "option": {
                "xAxis": { "type": "category", "data": noms }, "yAxis": { "type": "value", "axisLabel": { "formatter": "{value} €" } },
                "series": [{ "type": "bar", "name": "Commandé HT", "data": valeurs, "itemStyle": { "color": ENCRE, "borderRadius": 4 } }],
                "tooltip": { "trigger": "item", "formatter": "{b} : {c} €" } },
            "fx": { "enter": "fade-up" } });
        let legende = texte("legende", 96, 630, 1088, 28, &format!("Montants commandés HT {}, {} au total",
                            base::du_au(an.debut, an.fin), euros(total)), 16, 400, GRIS);
        let mut reserve = diapo("achats", client, "Vos commandes sur 12 mois", vec![graphique, legende],
                                "En réserve : à montrer seulement si le client le demande.".into());
        reserve["hidden"] = json!(true);
        diapos.push(reserve);
    }

    Ok(json!({
        "format": "bento/slides", "version": 1,
        "title": format!("Visite {client} {}", jour(aujourdhui)),
        "size": { "width": 1280, "height": 720 },
        "theme": { "background": FOND, "color": ENCRE, "accent": ACCENT, "fontFamily": POLICE },
        "meta": { "author": commercial, "subject": sujet(aujourdhui), "keywords": marque(client) },
        "slides": diapos,
    }))
}

// --- Plan du support ---------------------------------------------------------------------
//
// Le plan liste les diapositives d'un support, retouches comprises : le commercial (ou l'assistant, pour lui) choisit
// lesquelles montrer et dans quel ordre. Retirer une diapositive la masque (`hidden` de Bento) : elle reste dans le
// fichier, hors du diaporama, et peut revenir. La couverture reste la première et toujours montrée.

/// Genre d'une diapositive, tiré de son identifiant : ce que l'assistant désigne quand il remplit le plan.
pub fn genre(id: &str) -> &'static str {
    match id {
        "couverture" => "couverture",
        "habituels" => "habituels",
        "conditions" => "conditions",
        "operations" => "operations",
        "recapitulatif" => "recapitulatif",
        "achats" => "achats",
        _ if id.starts_with("proposition") => "proposition",
        _ => "ajoutee",
    }
}

/// Le texte d'un élément, sans balises.
fn sans_balises(html: &str) -> String {
    let mut s = String::new();
    let mut dans = false;
    for c in html.chars() {
        match c {
            '<' => dans = true,
            '>' => dans = false,
            _ if !dans => s.push(c),
            _ => {}
        }
    }
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").trim().to_string()
}

/// Le plan d'un support : une ligne par diapositive, dans l'ordre (`id`, `genre`, `titre`, `montree`).
/// Les variantes d'une diapositive (`stateOf`) n'y sont pas : elles suivent leur diapositive.
pub fn plan(doc: &Value) -> Vec<Value> {
    doc["slides"].as_array().into_iter().flatten().filter(|d| d.get("stateOf").is_none()).filter_map(|d| {
        let id = d["id"].as_str()?;
        let titre = d["elements"].as_array().into_iter().flatten()
            .find(|e| e["role"] == "title" || e["id"] == "titre").and_then(|e| e["html"].as_str()).map(sans_balises)
            .filter(|t| !t.is_empty()).unwrap_or_else(|| "Diapositive ajoutée".into());
        let g = genre(id);
        let titre = match g {
            "couverture" => format!("Couverture : {titre}"),
            "proposition" => format!("À proposer : {titre}"),
            "achats" => format!("{titre} (si le client le demande)"),
            _ => titre,
        };
        Some(json!({ "id": id, "genre": g, "titre": titre, "montree": d["hidden"] != Value::Bool(true) }))
    }).collect()
}

/// Applique un plan à un support : `choix` donne, dans l'ordre voulu, chaque diapositive et si elle est montrée.
/// Il doit reprendre toutes les diapositives du plan, une fois chacune, la couverture en premier et montrée.
pub fn appliquer_plan(mut doc: Value, choix: &[(String, bool)]) -> Result<Value, String> {
    let actuel: Vec<String> = plan(&doc).iter().filter_map(|d| d["id"].as_str().map(String::from)).collect();
    let mut voulus: Vec<&String> = choix.iter().map(|(id, _)| id).collect();
    voulus.sort();
    let mut tries: Vec<&String> = actuel.iter().collect();
    tries.sort();
    if voulus != tries {
        return Err("Le support a changé depuis l'affichage du plan : rouvrez le plan.".into());
    }
    if actuel.first().map(String::as_str) == Some("couverture") && choix.first() != Some(&("couverture".to_string(), true)) {
        return Err("La couverture reste la première diapositive, et toujours montrée.".into());
    }
    let mut diapos: Vec<Value> = doc["slides"].as_array().cloned().unwrap_or_default();
    let mut nouvelles = Vec::with_capacity(diapos.len());
    for (id, montree) in choix {
        let Some(i) = diapos.iter().position(|d| d["id"].as_str() == Some(id.as_str()) && d.get("stateOf").is_none()) else { continue };
        let mut d = diapos.remove(i);
        match (montree, d.as_object_mut()) {
            (true, Some(o)) => { o.remove("hidden"); }
            (false, Some(o)) => { o.insert("hidden".into(), json!(true)); }
            _ => {}
        }
        // Ses variantes la suivent.
        let variantes: Vec<Value> = diapos.iter().filter(|v| v["stateOf"].as_str() == Some(id.as_str())).cloned().collect();
        diapos.retain(|v| v["stateOf"].as_str() != Some(id.as_str()));
        nouvelles.push(d);
        nouvelles.extend(variantes);
    }
    nouvelles.extend(diapos); // des variantes sans parent connu : gardées, à la fin
    doc["slides"] = Value::Array(nouvelles);
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_sans_mise_en_forme() {
        assert_eq!(brut(concat!(r"**Impayés** : 1\ 200 € \(3 factures\)", "  \nsuite")), "Impayés : 1 200 € (3 factures)\nsuite");
        let b = blocs("Coordonnées\n\n**À régler d'abord**\n\n- un\n\n**Points à aborder**\n\n1. deux\n\nsuite");
        assert_eq!(b.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["", "À régler d'abord", "Points à aborder"]);
        assert_eq!(b[2].1, "Points à aborder\n\n1. deux\n\nsuite");
    }

    #[test]
    fn copie_sans_notes() {
        let doc = json!({ "title": "Visite X", "docId": "a", "collab": { "room": "r" }, "comments": [1],
                          "slides": [{ "id": "s1", "notes": "impayés", "comments": [2], "elements": [] }] });
        let c = copie_client(doc);
        assert_eq!(c, json!({ "title": "Visite X (copie client)", "readonly": true, "slides": [{ "id": "s1", "elements": [] }] }));
    }

    #[test]
    fn plan_puis_application() {
        let titre = |t: &str| json!({ "id": "titre", "role": "title", "html": t });
        let doc = json!({ "slides": [
            { "id": "couverture", "elements": [titre("Café &amp; Co")] },
            { "id": "habituels", "elements": [titre("Vos produits habituels")] },
            { "id": "proposition0", "elements": [titre("Eau pétillante x6")] },
            { "id": "s-ajout", "elements": [{ "id": "t", "html": "<b>Ma diapo</b>", "role": "title" }] },
            { "id": "etat", "stateOf": "s-ajout", "elements": [] },
            { "id": "achats", "hidden": true, "elements": [titre("Vos commandes sur 12 mois")] },
        ]});
        let p = plan(&doc);
        assert_eq!(p.iter().map(|d| d["titre"].as_str().unwrap()).collect::<Vec<_>>(),
                   ["Couverture : Café & Co", "Vos produits habituels", "À proposer : Eau pétillante x6", "Ma diapo",
                    "Vos commandes sur 12 mois (si le client le demande)"]);
        assert_eq!(p.iter().map(|d| d["genre"].as_str().unwrap()).collect::<Vec<_>>(),
                   ["couverture", "habituels", "proposition", "ajoutee", "achats"]);
        assert_eq!(p[4]["montree"], false);

        let choix = |l: &[(&str, bool)]| l.iter().map(|(i, m)| (i.to_string(), *m)).collect::<Vec<_>>();
        let nouveau = appliquer_plan(doc.clone(), &choix(&[("couverture", true), ("proposition0", true), ("s-ajout", true),
                                                           ("achats", true), ("habituels", false)])).unwrap();
        let ids: Vec<&str> = nouveau["slides"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["couverture", "proposition0", "s-ajout", "etat", "achats", "habituels"]);
        assert_eq!(nouveau["slides"][5]["hidden"], true);
        assert!(nouveau["slides"][4].get("hidden").is_none());
        // Le contenu retouché est gardé tel quel.
        assert_eq!(nouveau["slides"][2]["elements"], doc["slides"][3]["elements"]);

        // Un plan qui oublie ou invente une diapositive, ou qui déplace la couverture, est refusé.
        assert!(appliquer_plan(doc.clone(), &choix(&[("couverture", true), ("habituels", true)])).is_err());
        assert!(appliquer_plan(doc.clone(), &choix(&[("couverture", true), ("habituels", true), ("proposition0", true), ("s-ajout", true),
                                                     ("achats", true), ("inventee", true)])).is_err());
        assert!(appliquer_plan(doc, &choix(&[("habituels", true), ("couverture", true), ("proposition0", true), ("s-ajout", true),
                                             ("achats", true)])).is_err());
    }

    #[test]
    fn echappe_le_html() {
        assert_eq!(html("Pain <spécial> & co"), "Pain &lt;spécial&gt; &amp; co");
    }
}
