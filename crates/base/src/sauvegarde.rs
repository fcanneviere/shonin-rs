//! Sauvegarde automatique : une copie de la base par jour, faite au démarrage avant de l'ouvrir.
//! Les `GARDER` dernières sont gardées. La copie se fait base fermée : elle est donc cohérente.

use std::path::{Path, PathBuf};

use chrono::NaiveDate;

/// Copies gardées : une semaine d'utilisation.
pub const GARDER: usize = 7;

const PREFIXE: &str = "shonin-";
const SUFFIXE: &str = ".duckdb";

/// Copie `base` dans `dossier` sous le nom `shonin-AAAA-MM-JJ.duckdb`, sauf si celle du jour existe déjà.
/// Le journal de DuckDB (`.wal`), s'il reste d'un arrêt brutal, est copié avec. Puis seules les `garder` plus récentes restent.
/// Rend la copie faite, ou `None` (pas de base, ou copie du jour déjà faite).
pub fn sauvegarder(base: &Path, dossier: &Path, jour: NaiveDate, garder: usize) -> std::io::Result<Option<PathBuf>> {
    if !base.is_file() {
        return Ok(None);
    }
    std::fs::create_dir_all(dossier)?;
    let copie = dossier.join(format!("{PREFIXE}{}{SUFFIXE}", jour.format("%Y-%m-%d")));
    let faite = if copie.exists() {
        None
    } else {
        copier(base, &copie)?;
        Some(copie)
    };
    elaguer(dossier, garder)?;
    Ok(faite)
}

/// Copie demandée par l'utilisateur, nommée `shonin-<nom>.duckdb` (une copie du même nom est remplacée).
/// La base doit être fermée pendant la copie. Puis seules les `garder` plus récentes restent : `usize::MAX` n'en efface aucune.
pub fn sauvegarder_sous(base: &Path, dossier: &Path, nom: &str, garder: usize) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dossier)?;
    let copie = dossier.join(format!("{PREFIXE}{nom}{SUFFIXE}"));
    if copie.exists() {
        std::fs::remove_file(&copie)?;
        let _ = std::fs::remove_file(wal(&copie));
    }
    copier(base, &copie)?;
    elaguer(dossier, garder)?;
    Ok(copie)
}

/// Les copies du dossier, la plus récente d'abord. Le nom porte la date : `shonin-AAAA-MM-JJ.duckdb` pour la copie du jour,
/// `shonin-AAAA-MM-JJ_HHhMM.duckdb` pour une copie demandée, rangée après celle du même jour.
pub fn copies(dossier: &Path) -> std::io::Result<Vec<PathBuf>> {
    if !dossier.is_dir() {
        return Ok(vec![]);
    }
    let mut copies: Vec<PathBuf> = std::fs::read_dir(dossier)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| est_copie(p)).collect();
    copies.sort_by(|a, b| b.cmp(a));
    Ok(copies)
}

/// Remet `copie` à la place de `base`, journal compris. La base doit être fermée.
/// L'ancienne base est d'abord mise de côté (`.avant-restauration`) et revient si la copie échoue.
pub fn restaurer(copie: &Path, base: &Path) -> std::io::Result<()> {
    if !copie.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "copie introuvable"));
    }
    let cote = base.with_extension("avant-restauration");
    let _ = std::fs::remove_file(&cote);
    let _ = std::fs::remove_file(wal(&cote));
    if base.is_file() {
        std::fs::rename(base, &cote)?;
    }
    if wal(base).is_file() {
        std::fs::rename(wal(base), wal(&cote))?;
    }
    let fait = (|| {
        std::fs::copy(copie, base)?;
        if wal(copie).is_file() {
            std::fs::copy(wal(copie), wal(base))?;
        }
        Ok(())
    })();
    if fait.is_err() {
        let _ = std::fs::remove_file(base);
        let _ = std::fs::remove_file(wal(base));
        let _ = std::fs::rename(&cote, base);
        let _ = std::fs::rename(wal(&cote), wal(base));
    } else {
        let _ = std::fs::remove_file(&cote);
        let _ = std::fs::remove_file(wal(&cote));
    }
    fait
}

fn wal(fichier: &Path) -> PathBuf {
    PathBuf::from(format!("{}.wal", fichier.display()))
}

fn est_copie(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(PREFIXE) && n.ends_with(SUFFIXE))
}

/// Copie sous un autre nom, renommée à la fin : une copie interrompue ne passe pas pour bonne.
fn copier(base: &Path, copie: &Path) -> std::io::Result<()> {
    let en_cours = copie.with_extension("en-cours");
    std::fs::copy(base, &en_cours)?;
    if wal(base).is_file() {
        std::fs::copy(wal(base), wal(copie))?;
    }
    std::fs::rename(&en_cours, copie)
}

/// Seules les `garder` copies les plus récentes restent.
fn elaguer(dossier: &Path, garder: usize) -> std::io::Result<()> {
    for vieille in copies(dossier)?.iter().skip(garder) {
        std::fs::remove_file(vieille)?;
        let _ = std::fs::remove_file(wal(vieille));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour(j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, j).unwrap()
    }

    #[test]
    fn une_copie_par_jour_et_les_plus_recentes_gardees() {
        let dossier = std::env::temp_dir().join(format!("shonin-essai-sauvegarde-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let base = dossier.join("base.duckdb");
        let copies = dossier.join("sauvegardes");

        assert_eq!(sauvegarder(&base, &copies, jour(1), 3).unwrap(), None, "pas de base, pas de copie");
        std::fs::write(&base, "v1").unwrap();
        std::fs::write(format!("{}.wal", base.display()), "journal").unwrap();
        let premiere = sauvegarder(&base, &copies, jour(1), 3).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&premiere).unwrap(), "v1");
        assert_eq!(std::fs::read_to_string(format!("{}.wal", premiere.display())).unwrap(), "journal");

        // Arrêt normal ensuite : plus de journal à côté de la base.
        std::fs::remove_file(format!("{}.wal", base.display())).unwrap();
        std::fs::write(&base, "v2").unwrap();
        assert_eq!(sauvegarder(&base, &copies, jour(1), 3).unwrap(), None, "une seule copie par jour");
        assert_eq!(std::fs::read_to_string(&premiere).unwrap(), "v1");

        for j in 2..=5 {
            sauvegarder(&base, &copies, jour(j), 3).unwrap().unwrap();
        }
        let mut restent: Vec<String> = std::fs::read_dir(&copies).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        restent.sort();
        assert_eq!(restent, ["shonin-2026-12-03.duckdb", "shonin-2026-12-04.duckdb", "shonin-2026-12-05.duckdb"]);
        std::fs::remove_dir_all(&dossier).unwrap();
    }

    #[test]
    fn copie_demandee_puis_restauree() {
        let dossier = std::env::temp_dir().join(format!("shonin-essai-restauration-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let base = dossier.join("base.duckdb");
        let copies_dossier = dossier.join("sauvegardes");
        std::fs::write(&base, "lundi").unwrap();
        sauvegarder(&base, &copies_dossier, jour(7), 3).unwrap().unwrap();
        std::fs::write(&base, "lundi soir").unwrap();
        let soir = sauvegarder_sous(&base, &copies_dossier, "2026-12-07_18h30", 3).unwrap();
        std::fs::write(&base, "mardi").unwrap();
        sauvegarder(&base, &copies_dossier, jour(8), 3).unwrap().unwrap();
        let noms: Vec<String> = copies(&copies_dossier).unwrap().iter().map(|p| p.file_name().unwrap().to_string_lossy().into()).collect();
        assert_eq!(noms, ["shonin-2026-12-08.duckdb", "shonin-2026-12-07_18h30.duckdb", "shonin-2026-12-07.duckdb"], "la plus récente d'abord");

        std::fs::write(format!("{}.wal", base.display()), "journal de mardi").unwrap();
        restaurer(&soir, &base).unwrap();
        assert_eq!(std::fs::read_to_string(&base).unwrap(), "lundi soir");
        assert!(!wal(&base).exists(), "le journal de la base remplacée ne doit pas être rejoué sur la copie");
        assert!(!base.with_extension("avant-restauration").exists());
        assert!(restaurer(&dossier.join("absente.duckdb"), &base).is_err());
        assert_eq!(std::fs::read_to_string(&base).unwrap(), "lundi soir", "une copie absente ne touche pas à la base");
        std::fs::remove_dir_all(&dossier).unwrap();
    }
}
