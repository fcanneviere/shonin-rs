//! Support de visite : la présentation calculée par `calculs::support`, mise dans une copie de Bento,
//! enregistrée dans « Documents\Shonin\Supports » puis ouverte dans une fenêtre de Shonin.
//!
//! Bento (MIT, https://github.com/nyblnet/bento) est un fichier HTML qui contient le lecteur, l'éditeur et le mode présentateur.
//! La version livrée est figée dans `ressources/bento` : en changer seulement après l'avoir essayée.
//! Bento cherche ses mises à jour sur internet à l'ouverture : une règle de sécurité ajoutée en tête du fichier
//! lui interdit toute connexion. Le fichier marche donc hors ligne et n'envoie rien.
//!
//! La fenêtre du support charge le fichier par le protocole `support` de Shonin (http://support.localhost/<fichier>),
//! sans réseau. Au démarrage, Shonin remet à Bento le fichier ouvert (comme le font ses versions natives) :
//! le bouton Enregistrer de Bento écrit alors directement dans ce fichier, sans fenêtre « Enregistrer sous ».
//! Dans cette fenêtre seulement, la règle de sécurité permet de joindre Shonin (`'self'`), et rien d'autre.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tauri::Manager;
use sha2::{Digest, Sha256};

use crate::{Etat, Reponse, aujourdhui, moi, texte};

const BENTO: &str = include_str!("../ressources/bento/Bento_Slides.bento.html");
const BLOC_VIDE: &str = r#"id="bento-doc"></script>"#;
const ENTETE: &str = r#"<meta charset="UTF-8" />"#;
const SANS_RESEAU: &str = r#"<meta http-equiv="Content-Security-Policy" content="connect-src 'none'" />"#;
/// La même règle dans la fenêtre de Shonin : Bento peut joindre Shonin pour enregistrer, et rien d'autre.
const VERS_SHONIN: &str = r#"<meta http-equiv="Content-Security-Policy" content="connect-src 'self'" />"#;
/// Adresse des supports dans la fenêtre (WebView2 sert le protocole `support` à cette adresse).
const ADRESSE: &str = "http://support.localhost/";

/// Remis à Bento avant son démarrage : le fichier ouvert, et l'enregistrement qui passe par Shonin.
/// `launchQueue` et `showSaveFilePicker` sont ce que Bento attend d'une application hôte (kernel/src/save.ts).
const POUR_BENTO: &str = r#"(() => {
  if (location.host !== 'support.localhost') return;
  const ouvert = decodeURIComponent(location.pathname.split('/').pop() || '');
  const fichier = (nom) => ({
    kind: 'file', name: nom,
    async getFile() {
      const r = await fetch('/' + encodeURIComponent(nom), { cache: 'no-store' });
      if (!r.ok) throw new Error(await r.text());
      // La date de modification du fichier sur le disque : Bento s'en sert pour voir si un autre programme l'a changé.
      const quand = Number(r.headers.get('X-Modifie-Le')) || 0;
      return new File([await r.text()], nom, { type: 'text/html', lastModified: quand });
    },
    async createWritable() {
      const morceaux = [];
      return {
        async write(d) { morceaux.push(d); },
        async close() {
          const r = await fetch('/' + encodeURIComponent(nom), { method: 'PUT', body: new Blob(morceaux) });
          if (!r.ok) throw new Error(await r.text());
        },
      };
    },
    async isSameEntry(autre) { return !!autre && autre.name === nom; },
    async queryPermission() { return 'granted'; },
    async requestPermission() { return 'granted'; },
  });
  window.showSaveFilePicker = async (o) => fichier((o && o.suggestedName) || ouvert);
  const file = { setConsumer(f) { f({ files: [fichier(ouvert)] }); } };
  try { Object.defineProperty(window, 'launchQueue', { value: file, configurable: true }); } catch (e) {}
})();"#;

/// Identité du document, au format attendu par Bento. Tirée de l'heure, du client et d'un compteur : deux supports n'ont pas la même.
fn identifiant(client: &str) -> String {
    static COMPTEUR: AtomicU64 = AtomicU64::new(0);
    let instant = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let h = Sha256::digest(format!("{client}|{instant}|{}|{}", std::process::id(), COMPTEUR.fetch_add(1, Ordering::Relaxed)));
    let x: String = h.iter().take(16).map(|o| format!("{o:02x}")).collect();
    format!("{}-{}-4{}-a{}-{}", &x[0..8], &x[8..12], &x[13..16], &x[17..20], &x[20..32])
}

/// Le fichier Bento complet : la présentation dans son bloc, et aucune connexion permise.
pub fn assembler(mut doc: Value, client: &str) -> Reponse<String> {
    doc["docId"] = Value::String(identifiant(client));
    // Un `<` dans le bloc pourrait le fermer : Bento demande de l'écrire \u003c.
    let json = serde_json::to_string(&doc).map_err(texte)?.replace('<', "\\u003c");
    if BENTO.matches(BLOC_VIDE).count() != 1 || BENTO.matches(ENTETE).count() < 1 {
        return Err("La copie de Bento livrée n'a pas la forme attendue.".into());
    }
    Ok(BENTO.replacen(ENTETE, &format!("{ENTETE}\n    {SANS_RESEAU}"), 1)
        .replacen(BLOC_VIDE, &format!(r#"id="bento-doc">{json}</script>"#), 1))
}

/// Où sont les supports. `supports` : là où Shonin les écrit (« Documents\Shonin\Supports »).
/// `autres` : là où Bento enregistre les retouches, selon le navigateur (Documents, Téléchargements).
pub struct Dossiers {
    pub supports: PathBuf,
    pub autres: Vec<PathBuf>,
}

impl Dossiers {
    fn tous(&self) -> Vec<PathBuf> {
        std::iter::once(self.supports.clone()).chain(self.autres.iter().cloned()).collect()
    }
}

/// Documents et Téléchargements tels que Windows les connaît (OneDrive compris).
fn dossiers(app: &tauri::AppHandle) -> Reponse<Dossiers> {
    let documents = app.path().document_dir().map_err(texte)?;
    let mut autres = vec![documents.clone()];
    autres.extend(app.path().download_dir().ok());
    Ok(Dossiers { supports: documents.join("Shonin").join("Supports"), autres })
}

/// Un nom de fichier sans les caractères que Windows refuse.
fn nom_de_fichier(texte: &str) -> String {
    texte.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '-' } else { c }).collect::<String>().trim().to_string()
}

/// Un chemin libre : « nom.bento.html », sinon « nom (2).bento.html »… Un support retouché n'est jamais écrasé.
fn chemin_libre(dossier: &Path, nom: &str) -> PathBuf {
    let mut chemin = dossier.join(format!("{nom}.bento.html"));
    let mut n = 2;
    while chemin.exists() {
        chemin = dossier.join(format!("{nom} ({n}).bento.html"));
        n += 1;
    }
    chemin
}

/// Le document d'un fichier Bento : le contenu de son bloc `#bento-doc`.
pub fn lire_document(fichier: &str) -> Option<Value> {
    let debut = fichier.find(r#"id="bento-doc""#)?;
    let debut = debut + fichier[debut..].find('>')? + 1;
    let fin = debut + fichier[debut..].find("</script>")?;
    serde_json::from_str(&fichier[debut..fin]).ok()
}

/// Le support le plus récent de ce client, dans les dossiers donnés : celui que le commercial a retouché en dernier.
/// Reconnu à sa marque, pas à son nom de fichier. Les copies pour le client (en lecture seule) sont écartées.
/// `sujet` : seulement un support calculé ce jour-là (voir `calculs::support::sujet`).
pub fn dernier_support(dossiers: &[PathBuf], client: &str, sujet: Option<&str>) -> Option<(PathBuf, Value)> {
    let marque = calculs::support::marque(client);
    let mut trouves: Vec<(SystemTime, PathBuf, Value)> = Vec::new();
    for d in dossiers {
        let Ok(lus) = std::fs::read_dir(d) else { continue };
        for f in lus.flatten() {
            let chemin = f.path();
            if !chemin.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_lowercase().ends_with(".html")) {
                continue;
            }
            let Ok(contenu) = std::fs::read_to_string(&chemin) else { continue };
            let Some(doc) = lire_document(&contenu) else { continue };
            if marque_et_empreinte(&doc).0.as_deref() == Some(marque.as_str()) && doc["readonly"] != Value::Bool(true)
                && sujet.is_none_or(|s| doc["meta"]["subject"].as_str() == Some(s)) {
                let quand = f.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH);
                trouves.push((quand, chemin, doc));
            }
        }
    }
    trouves.into_iter().max_by_key(|x| x.0).map(|(_, c, d)| (c, d))
}

/// Séparateur entre la marque et l'empreinte, dans les mots-clés du support.
const EMPREINTE: &str = " · empreinte ";

/// Les mots-clés d'un support : sa marque (le client), puis l'empreinte des données dont il a été calculé.
/// Un support d'avant l'empreinte n'a que la marque.
fn marque_et_empreinte(doc: &Value) -> (Option<String>, Option<String>) {
    match doc["meta"]["keywords"].as_str() {
        None => (None, None),
        Some(m) => match m.split_once(EMPREINTE) {
            Some((marque, e)) => (Some(marque.to_string()), Some(e.to_string())),
            None => (Some(m.to_string()), None),
        },
    }
}

/// Empreinte de tout ce que le support montre et de ses notes : elle change dès qu'une donnée de ce client change.
fn empreinte(doc: &Value) -> String {
    let h = Sha256::digest(serde_json::to_string(doc).unwrap_or_default());
    h.iter().take(8).map(|o| format!("{o:02x}")).collect()
}

/// Le support du jour, calculé maintenant, avec son empreinte.
fn calculer(base: &base::Base, client: &str) -> Reponse<(Value, String)> {
    let doc = calculs::support::support_visite(base, aujourdhui(base)?, client, &moi(base)?).map_err(texte)?;
    let e = empreinte(&doc);
    Ok((doc, e))
}

/// Ce que fait « Support à montrer ».
#[derive(Debug, PartialEq)]
pub enum Ouverture {
    /// Rien encore aujourd'hui : un support vient d'être calculé.
    Nouveau(PathBuf),
    /// Le support du jour, retouches comprises : ses données n'ont pas changé (ou le commercial a choisi de le garder).
    Rouvert(PathBuf),
    /// Le support du jour existe, mais des données de ce client ont changé depuis : au commercial de choisir.
    AChoisir(PathBuf),
}

/// Le support du jour de ce client. `choix` : « garder » le support retouché, ou repartir d'un « nouveau » ;
/// sans choix, Shonin rouvre le support du jour si ses données n'ont pas changé, et demande sinon.
pub fn support_du_jour(base: &base::Base, dossiers: &Dossiers, client: &str, choix: Option<&str>) -> Reponse<Ouverture> {
    let sujet = calculs::support::sujet(aujourdhui(base)?);
    let existant = dernier_support(&dossiers.tous(), client, Some(&sujet));
    let (doc, e) = calculer(base, client)?;
    match (existant, choix) {
        (Some((chemin, _)), Some("garder")) => Ok(Ouverture::Rouvert(chemin)),
        (Some((chemin, ancien)), None) => match marque_et_empreinte(&ancien).1 {
            Some(avant) if avant != e => Ok(Ouverture::AChoisir(chemin)),
            _ => Ok(Ouverture::Rouvert(chemin)),
        },
        _ => Ok(Ouverture::Nouveau(enregistrer(doc, &e, &dossiers.supports, client, base)?)),
    }
}

/// Calcule le support d'un client et l'enregistre dans `dossier`. Renvoie son chemin.
pub fn creer_support(base: &base::Base, dossier: &Path, client: &str) -> Reponse<PathBuf> {
    let (doc, e) = calculer(base, client)?;
    enregistrer(doc, &e, dossier, client, base)
}

fn enregistrer(mut doc: Value, empreinte: &str, dossier: &Path, client: &str, base: &base::Base) -> Reponse<PathBuf> {
    doc["meta"]["keywords"] = Value::String(format!("{}{EMPREINTE}{empreinte}", calculs::support::marque(client)));
    let jour = aujourdhui(base)?;
    std::fs::create_dir_all(dossier).map_err(texte)?;
    let chemin = chemin_libre(dossier, &format!("{} {}", nom_de_fichier(client), jour.format("%Y-%m-%d")));
    std::fs::write(&chemin, assembler(doc, client)?).map_err(texte)?;
    Ok(chemin)
}

/// La copie pour le client, tirée de son dernier support, enregistrée à côté des supports. Renvoie son chemin.
pub fn creer_copie(dossiers: &Dossiers, client: &str) -> Reponse<PathBuf> {
    let (source, doc) = dernier_support(&dossiers.tous(), client, None)
        .ok_or_else(|| format!("Aucun support trouvé pour {client} : préparez-le d'abord avec « Support à montrer »."))?;
    let nom = source.file_name().and_then(|n| n.to_str()).unwrap_or("support").trim_end_matches(".html").trim_end_matches(".bento").to_string();
    std::fs::create_dir_all(&dossiers.supports).map_err(texte)?;
    let chemin = chemin_libre(&dossiers.supports, &format!("{nom} - pour le client"));
    std::fs::write(&chemin, assembler(calculs::support::copie_client(doc), client)?).map_err(texte)?;
    Ok(chemin)
}

/// Ouvre dans sa fenêtre le support du jour de ce client (voir `support_du_jour`).
/// Renvoie le chemin du fichier, s'il a été rouvert plutôt que calculé, et s'il faut d'abord demander au commercial.
#[tauri::command]
pub async fn support_visite(app: tauri::AppHandle, etat: tauri::State<'_, Etat>, client: String, choix: Option<String>)
    -> Reponse<serde_json::Value> {
    let dossiers = dossiers(&app)?;
    let ouverture = {
        let base = etat.base.lock().map_err(texte)?;
        support_du_jour(&base, &dossiers, &client, choix.as_deref())?
    };
    let (chemin, rouvert) = match ouverture {
        Ouverture::Nouveau(c) => (c, false),
        Ouverture::Rouvert(c) => (c, true),
        // Rien n'est ouvert : la fiche demande au commercial.
        Ouverture::AChoisir(c) => return Ok(serde_json::json!({ "chemin": c.display().to_string(), "a_choisir": true })),
    };
    let chemin = ranger(&dossiers, chemin)?;
    ouvrir_fenetre(&app, &chemin, &client)?;
    Ok(serde_json::json!({ "chemin": chemin.display().to_string(), "rouvert": rouvert, "a_choisir": false }))
}

/// Un support retouché ailleurs (avant la fenêtre Shonin) est d'abord rangé dans « Supports » : c'est le seul dossier
/// que la fenêtre lit et écrit.
fn ranger(dossiers: &Dossiers, chemin: PathBuf) -> Reponse<PathBuf> {
    if chemin.parent() == Some(dossiers.supports.as_path()) {
        return Ok(chemin);
    }
    let nom = chemin.file_name().and_then(|n| n.to_str()).unwrap_or("support.bento.html");
    let copie = chemin_libre(&dossiers.supports, nom.trim_end_matches(".html").trim_end_matches(".bento"));
    std::fs::create_dir_all(&dossiers.supports).map_err(texte)?;
    std::fs::copy(&chemin, &copie).map_err(texte)?;
    Ok(copie)
}

/// Remplace le document d'un fichier Bento, sans toucher au reste du fichier (son lecteur, sa règle de sécurité).
pub fn remplacer_document(fichier: &str, doc: &Value) -> Reponse<String> {
    let debut = fichier.find(r#"id="bento-doc""#).ok_or("bloc du document absent")?;
    let debut = debut + fichier[debut..].find('>').ok_or("bloc du document illisible")? + 1;
    let fin = debut + fichier[debut..].find("</script>").ok_or("bloc du document illisible")?;
    let json = serde_json::to_string(doc).map_err(texte)?.replace('<', "\\u003c");
    Ok(format!("{}{json}{}", &fichier[..debut], &fichier[fin..]))
}

/// Le plan du support du jour de ce client (calculé s'il n'existe pas encore) : ses diapositives, dans l'ordre.
pub fn plan_du_jour(base: &base::Base, dossiers: &Dossiers, client: &str) -> Reponse<(PathBuf, Vec<Value>)> {
    let sujet = calculs::support::sujet(aujourdhui(base)?);
    let chemin = match dernier_support(&dossiers.tous(), client, Some(&sujet)) {
        Some((c, _)) => ranger(dossiers, c)?,
        None => creer_support(base, &dossiers.supports, client)?,
    };
    let doc = lire_document(&std::fs::read_to_string(&chemin).map_err(texte)?).ok_or("support illisible")?;
    Ok((chemin, calculs::support::plan(&doc)))
}

/// Applique un plan à un support de « Supports » et l'enregistre. Les retouches restent : seuls l'ordre et ce qui est montré changent.
pub fn appliquer(supports: &Path, chemin: &Path, choix: &[(String, bool)]) -> Reponse<()> {
    if chemin.parent() != Some(supports) {
        return Err("Ce support n'est pas dans le dossier des supports.".into());
    }
    let fichier = std::fs::read_to_string(chemin).map_err(texte)?;
    let doc = lire_document(&fichier).ok_or("support illisible")?;
    let doc = calculs::support::appliquer_plan(doc, choix)?;
    std::fs::write(chemin, remplacer_document(&fichier, &doc)?).map_err(texte)
}

/// Le plan du support du jour, pour le régler dans la fiche du client.
#[tauri::command]
pub async fn plan_support(app: tauri::AppHandle, etat: tauri::State<'_, Etat>, client: String) -> Reponse<Value> {
    let dossiers = dossiers(&app)?;
    let base = etat.base.lock().map_err(texte)?;
    let (chemin, diapos) = plan_du_jour(&base, &dossiers, &client)?;
    Ok(serde_json::json!({ "chemin": chemin.display().to_string(), "diapos": diapos }))
}

/// Applique le plan réglé, puis montre le support à jour dans sa fenêtre.
#[tauri::command]
pub async fn appliquer_plan_support(app: tauri::AppHandle, client: String, chemin: String, choix: Vec<(String, bool)>) -> Reponse<()> {
    let dossiers = dossiers(&app)?;
    let chemin = PathBuf::from(chemin);
    appliquer(&dossiers.supports, &chemin, &choix)?;
    // Déjà affiché : rechargé, pour lire le fichier à jour. Sinon, ouvert.
    let nom = chemin.file_name().and_then(|n| n.to_str()).ok_or("nom de fichier illisible")?;
    let adresse = tauri::Url::parse(ADRESSE).and_then(|u| u.join(nom)).map_err(texte)?;
    if let Some(f) = app.get_webview_window("support").filter(|f| f.url().ok().as_ref() == Some(&adresse)) {
        f.eval("location.reload()").map_err(texte)?;
        f.set_focus().ok();
        return Ok(());
    }
    ouvrir_fenetre(&app, &chemin, &client)
}

/// Une phrase du commercial sur le plan (« juste les nouveautés ») : le modèle remplit une fiche, Rust l'applique au plan
/// affiché, sans rien enregistrer. Le commercial voit le plan proposé et ce qui change, puis l'applique ou non.
/// Le modèle ne reçoit que la phrase : ni le plan, ni les données du client.
#[tauri::command]
pub async fn demande_plan_support(modele: tauri::State<'_, crate::modele::Modele>, demande: String, diapos: Vec<Value>)
    -> Reponse<Value> {
    let demande = demande.trim();
    if demande.is_empty() {
        return Err("Dites ce que vous voulez changer, par exemple « enlève les conditions ».".into());
    }
    let fiche = modele.traduire_support(demande)?;
    match assistant::support::appliquer(&diapos, &fiche, demande) {
        Ok(p) => Ok(serde_json::json!({ "choix": p.choix, "changements": p.changements, "remarques": p.remarques, "fiche": fiche })),
        // Dans le doute, Shonin dit pourquoi et ne change rien.
        Err(message) => Ok(serde_json::json!({ "refus": message, "fiche": fiche })),
    }
}

/// Ouvre un support de « Supports » dans la fenêtre des supports, ou l'y montre si elle l'affiche déjà.
fn ouvrir_fenetre(app: &tauri::AppHandle, chemin: &Path, client: &str) -> Reponse<()> {
    let nom = chemin.file_name().and_then(|n| n.to_str()).ok_or("nom de fichier illisible")?;
    let adresse = tauri::Url::parse(ADRESSE).and_then(|u| u.join(nom)).map_err(texte)?;
    if let Some(f) = app.get_webview_window("support") {
        if f.url().ok().as_ref() != Some(&adresse) {
            f.navigate(adresse).map_err(texte)?;
        }
        f.set_title(&format!("Support de visite — {client}")).ok();
        f.unminimize().ok();
        f.set_focus().ok();
        return Ok(());
    }
    tauri::WebviewWindowBuilder::new(app, "support", tauri::WebviewUrl::External(adresse))
        .title(format!("Support de visite — {client}"))
        .inner_size(1280.0, 800.0)
        .maximized(true)
        .initialization_script(POUR_BENTO)
        // La fenêtre ne quitte jamais les supports : un lien vers internet n'y mène nulle part.
        .on_navigation(|u| u.host_str() == Some("support.localhost") || u.scheme() == "about")
        .build()
        .map_err(texte)?;
    Ok(())
}

/// Un nom de fichier seul, sans dossier : le protocole ne sert et n'écrit que dans « Supports ».
fn nom_permis(chemin_url: &str) -> Option<String> {
    let brut = chemin_url.trim_start_matches('/');
    let mut octets = Vec::new();
    let b = brut.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let h = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|x| u8::from_str_radix(x, 16).ok())?;
            octets.push(h);
            i += 3;
        } else {
            octets.push(b[i]);
            i += 1;
        }
    }
    let nom = String::from_utf8(octets).ok()?;
    let interdit = nom.is_empty() || nom.contains(['/', '\\', ':']) || nom.contains("..") || !nom.to_lowercase().ends_with(".html");
    (!interdit).then_some(nom)
}

fn reponse(statut: u16, type_contenu: &str, corps: Vec<u8>) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder().status(statut).header("Content-Type", type_contenu)
        .header("Cache-Control", "no-store").body(corps).expect("réponse valide")
}

/// Date de modification du fichier, en millisecondes : le « tampon » que Bento compare avant d'écrire.
fn modifie_le(chemin: &Path) -> u128 {
    std::fs::metadata(chemin).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis())
}

/// Le protocole `support` : lire un support de « Supports » (GET), ou l'enregistrer (PUT) quand Bento le demande.
pub fn protocole(supports: &Path, requete: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let texte_brut = "text/plain; charset=utf-8";
    let Some(nom) = nom_permis(requete.uri().path()) else {
        return reponse(404, texte_brut, "Fichier inconnu.".as_bytes().to_vec());
    };
    let chemin = supports.join(&nom);
    match requete.method().as_str() {
        "GET" => match std::fs::read_to_string(&chemin) {
            Ok(html) => {
                // Les deux règles ont la même longueur : la taille vue par Bento reste celle du fichier.
                let html = if html.contains(SANS_RESEAU) { html.replacen(SANS_RESEAU, VERS_SHONIN, 1) } else { html };
                let mut r = reponse(200, "text/html; charset=utf-8", html.into_bytes());
                r.headers_mut().insert("X-Modifie-Le", modifie_le(&chemin).to_string().parse().expect("nombre"));
                r
            }
            Err(_) => reponse(404, texte_brut, format!("Support introuvable : {nom}").into_bytes()),
        },
        "PUT" => {
            let Ok(html) = String::from_utf8(requete.body().clone()) else {
                return reponse(400, texte_brut, "Contenu illisible.".as_bytes().to_vec());
            };
            if lire_document(&html).is_none_or(|d| d["format"] != "bento/slides") {
                return reponse(400, texte_brut, "Ce n'est pas une présentation Bento.".as_bytes().to_vec());
            }
            // Sur le disque, le fichier retrouve sa règle : aucune connexion, où qu'il soit ouvert.
            let html = html.replacen(VERS_SHONIN, SANS_RESEAU, 1);
            match std::fs::create_dir_all(supports).and_then(|_| std::fs::write(&chemin, html)) {
                Ok(()) => reponse(200, texte_brut, Vec::new()),
                Err(e) => reponse(500, texte_brut, format!("Enregistrement impossible : {e}").into_bytes()),
            }
        }
        _ => reponse(405, texte_brut, Vec::new()),
    }
}

/// Le dossier « Supports », pour le protocole.
pub fn dossier_supports(app: &tauri::AppHandle) -> Option<PathBuf> {
    dossiers(app).ok().map(|d| d.supports)
}

/// Prépare la copie à laisser au client et la montre dans l'explorateur, prête à joindre à un courriel.
#[tauri::command]
pub async fn copie_pour_le_client(app: tauri::AppHandle, client: String) -> Reponse<String> {
    let chemin = creer_copie(&dossiers(&app)?, &client)?;
    std::process::Command::new("explorer.exe").arg(format!("/select,{}", chemin.display())).spawn().map_err(texte)?;
    Ok(chemin.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assemble_sans_reseau() {
        let doc = serde_json::json!({ "format": "bento/slides", "title": "</script><b>", "slides": [] });
        let f = assembler(doc, "Café").unwrap();
        assert_eq!(f.matches(SANS_RESEAU).count(), 1);
        assert!(!f.contains(BLOC_VIDE));
        assert!(f.contains(r#""title":"\u003c/script>\u003cb>""#));
        assert!(!f.contains("</script><b>"));
        let debut = f.find(r#"id="bento-doc">"#).unwrap();
        assert!(f.find(SANS_RESEAU).unwrap() < debut);
    }

    #[test]
    fn identifiants_au_bon_format() {
        let a = identifiant("x");
        assert_eq!(a.len(), 36);
        assert_eq!(a.split('-').map(str::len).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
        assert_ne!(a, identifiant("x"));
    }

    #[test]
    fn noms_de_fichier_acceptes() {
        assert_eq!(nom_de_fichier("Café \"Le Balto\" / Nord"), "Café -Le Balto- - Nord");
    }

    #[test]
    fn support_puis_copie_pour_le_client() {
        let racine = std::env::temp_dir().join(format!("shonin-supports-{}", identifiant("essai")));
        let telechargements = racine.join("Telechargements");
        let dossiers = Dossiers { supports: racine.join("Supports"), autres: vec![racine.clone(), telechargements.clone()] };
        std::fs::create_dir_all(&telechargements).unwrap();
        let base = base::Base::en_memoire(true).unwrap();
        let client = "Boulangerie des Halles";
        assert!(creer_copie(&dossiers, client).is_err());

        let premier = creer_support(&base, &dossiers.supports, client).unwrap();
        let second = creer_support(&base, &dossiers.supports, client).unwrap();
        assert_ne!(premier, second, "un support existant n'est jamais écrasé");
        assert!(second.display().to_string().ends_with("(2).bento.html"));
        let doc = lire_document(&std::fs::read_to_string(&premier).unwrap()).unwrap();
        assert!(doc["slides"][0]["notes"].as_str().is_some_and(|n| !n.is_empty()));

        // Le commercial retouche le support et Bento l'enregistre dans Téléchargements : c'est celui-là qui sert.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let mut retouche = doc.clone();
        retouche["slides"][1]["elements"][2]["html"] = Value::String("Retouché".into());
        let retouche_chemin = telechargements.join("Visite.bento.html");
        std::fs::write(&retouche_chemin, assembler(retouche, client).unwrap()).unwrap();

        let copie = creer_copie(&dossiers, client).unwrap();
        assert!(copie.starts_with(&dossiers.supports));
        let fichier = std::fs::read_to_string(&copie).unwrap();
        assert!(fichier.contains(SANS_RESEAU));
        let c = lire_document(&fichier).unwrap();
        assert_eq!(c["readonly"], true);
        assert_eq!(c["slides"][1]["elements"][2]["html"], "Retouché");
        assert!(c["slides"].as_array().unwrap().iter().all(|d| d.get("notes").is_none()));
        // La copie elle-même n'est jamais prise pour un support.
        assert_eq!(dernier_support(&[dossiers.supports.clone()], client, None).unwrap().0.file_name().unwrap().to_str().unwrap(),
                   second.file_name().unwrap().to_str().unwrap());
        // `SHONIN_SUPPORT_SORTIE=<dossier>` : garder le support et la copie, pour les regarder.
        if let Some(d) = std::env::var_os("SHONIN_SUPPORT_SORTIE").map(PathBuf::from) {
            std::fs::create_dir_all(&d).unwrap();
            std::fs::copy(&premier, d.join("support.html")).unwrap();
            std::fs::copy(&copie, d.join("copie.html")).unwrap();
        }
        std::fs::remove_dir_all(&racine).ok();
    }

    #[test]
    fn le_bouton_rouvre_le_support_retouche_du_jour() {
        let racine = std::env::temp_dir().join(format!("shonin-supports-{}", identifiant("jour")));
        let dossiers = Dossiers { supports: racine.join("Documents").join("Shonin").join("Supports"), autres: vec![racine.join("Documents")] };
        let base = base::Base::en_memoire(true).unwrap();
        let client = "Café Central";
        let chemin = |o: Ouverture| match o { Ouverture::Nouveau(c) | Ouverture::Rouvert(c) | Ouverture::AChoisir(c) => c };

        let premier = support_du_jour(&base, &dossiers, client, None).unwrap();
        assert!(matches!(premier, Ouverture::Nouveau(_)));
        let premier = chemin(premier);
        // Le commercial retouche et l'enregistre : rien n'a changé dans la base, le bouton le rouvre sans rien demander.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let retouche = racine.join("Documents").join("Café Central retouché.bento.html");
        std::fs::copy(&premier, &retouche).unwrap();
        assert_eq!(support_du_jour(&base, &dossiers, client, None).unwrap(), Ouverture::Rouvert(retouche.clone()));

        // Une visite est notée : les données de ce client ont changé, Shonin demande au lieu de choisir.
        base.executer("INSERT INTO visites (client, date_visite, type, commercial, compte_rendu) VALUES ('Café Central', DATE '2026-12-08', 'Visite', \
                       'Claire Morel', 'Veut goûter la limonade')", &[]).unwrap();
        assert_eq!(support_du_jour(&base, &dossiers, client, None).unwrap(), Ouverture::AChoisir(retouche.clone()));
        assert_eq!(support_du_jour(&base, &dossiers, client, Some("garder")).unwrap(), Ouverture::Rouvert(retouche.clone()));
        let neuf = support_du_jour(&base, &dossiers, client, Some("nouveau")).unwrap();
        assert!(matches!(&neuf, Ouverture::Nouveau(c) if *c != premier) && retouche.exists());
        // Le support neuf porte les données à jour : il est rouvert sans question.
        assert_eq!(support_du_jour(&base, &dossiers, client, None).unwrap(), Ouverture::Rouvert(chemin(neuf)));

        // Un support d'un autre jour n'est pas rouvert : ses chiffres ont pu changer.
        let ancien = assembler(serde_json::json!({ "meta": { "keywords": calculs::support::marque("Café de la Gare"),
                                                             "subject": "Visite du 01/01/2026" }, "slides": [] }), "x").unwrap();
        std::fs::create_dir_all(&dossiers.supports).unwrap();
        std::fs::write(dossiers.supports.join("ancien.bento.html"), ancien).unwrap();
        assert!(matches!(support_du_jour(&base, &dossiers, "Café de la Gare", None).unwrap(), Ouverture::Nouveau(_)));
        std::fs::remove_dir_all(&racine).ok();
    }

    #[test]
    fn noms_hors_du_dossier_refuses() {
        assert_eq!(nom_permis("/Caf%C3%A9%20Central%202026-12-08.bento.html").as_deref(), Some("Café Central 2026-12-08.bento.html"));
        for mauvais in ["/..%2F..%2Fsecret.html", "/a%5Cb.html", "/C:%5Cx.html", "/x.exe", "/", "/%ZZ.html"] {
            assert_eq!(nom_permis(mauvais), None, "{mauvais}");
        }
    }

    #[test]
    fn la_fenetre_lit_et_enregistre_dans_supports() {
        let dossier = std::env::temp_dir().join(format!("shonin-protocole-{}", identifiant("p")));
        std::fs::create_dir_all(&dossier).unwrap();
        let doc = serde_json::json!({ "format": "bento/slides", "title": "Essai", "slides": [] });
        std::fs::write(dossier.join("Essai.bento.html"), assembler(doc, "x").unwrap()).unwrap();
        let requete = |methode: &str, corps: Vec<u8>| tauri::http::Request::builder().method(methode)
            .uri("http://support.localhost/Essai.bento.html").body(corps).unwrap();

        // La fenêtre reçoit le fichier avec la règle qui lui permet de joindre Shonin, et rien d'autre.
        let lu = protocole(&dossier, &requete("GET", vec![]));
        assert_eq!(lu.status(), 200);
        assert!(lu.headers()["X-Modifie-Le"].to_str().unwrap().parse::<u128>().unwrap() > 0);
        assert_eq!(SANS_RESEAU.len(), VERS_SHONIN.len());
        let html = String::from_utf8(lu.body().clone()).unwrap();
        assert!(html.contains(VERS_SHONIN) && !html.contains(SANS_RESEAU));

        // Bento enregistre : le fichier sur le disque retrouve la règle « aucune connexion ».
        let retouche = html.replace(r#""title":"Essai""#, r#""title":"Retouché""#);
        assert_eq!(protocole(&dossier, &requete("PUT", retouche.into_bytes())).status(), 200);
        let disque = std::fs::read_to_string(dossier.join("Essai.bento.html")).unwrap();
        assert!(disque.contains(SANS_RESEAU) && !disque.contains(VERS_SHONIN));
        assert_eq!(lire_document(&disque).unwrap()["title"], "Retouché");

        // Autre chose qu'une présentation Bento est refusé, et le fichier reste intact.
        assert_eq!(protocole(&dossier, &requete("PUT", b"<html>rien</html>".to_vec())).status(), 400);
        assert_eq!(lire_document(&std::fs::read_to_string(dossier.join("Essai.bento.html")).unwrap()).unwrap()["title"], "Retouché");
        std::fs::remove_dir_all(&dossier).ok();
    }

    #[test]
    fn plan_applique_au_support_retouche() {
        let racine = std::env::temp_dir().join(format!("shonin-plan-{}", identifiant("plan")));
        let dossiers = Dossiers { supports: racine.join("Supports"), autres: vec![] };
        let base = base::Base::en_memoire(true).unwrap();
        let client = "Boulangerie des Halles";
        let (chemin, diapos) = plan_du_jour(&base, &dossiers, client).unwrap();
        assert_eq!(diapos[0]["id"], "couverture");
        // Une retouche faite dans Bento, avant le plan.
        let fichier = std::fs::read_to_string(&chemin).unwrap();
        let mut doc = lire_document(&fichier).unwrap();
        doc["slides"][1]["elements"][2]["html"] = Value::String("Retouché".into());
        std::fs::write(&chemin, remplacer_document(&fichier, &doc).unwrap()).unwrap();

        // Le commercial retire les conditions et met la première proposition juste après la couverture.
        let mut choix: Vec<(String, bool)> = diapos.iter().map(|d| (d["id"].as_str().unwrap().to_string(), d["montree"].as_bool().unwrap()))
            .filter(|(id, _)| id != "proposition0").collect();
        choix.insert(1, ("proposition0".into(), true));
        for c in choix.iter_mut().filter(|c| c.0 == "conditions") {
            c.1 = false;
        }
        appliquer(&dossiers.supports, &chemin, &choix).unwrap();
        let apres = std::fs::read_to_string(&chemin).unwrap();
        assert!(apres.contains(SANS_RESEAU), "le fichier garde sa règle");
        let (_, nouveau) = plan_du_jour(&base, &dossiers, client).unwrap();
        assert_eq!(nouveau[1]["id"], "proposition0");
        assert_eq!(nouveau.iter().find(|d| d["id"] == "conditions").unwrap()["montree"], false);
        let doc = lire_document(&apres).unwrap();
        assert!(doc["slides"].as_array().unwrap().iter().any(|d| d["elements"][2]["html"] == "Retouché"), "la retouche est gardée");
        // Un fichier hors du dossier des supports n'est jamais modifié.
        assert!(appliquer(&racine, &chemin, &choix).is_err());
        std::fs::remove_dir_all(&racine).ok();
    }
}
