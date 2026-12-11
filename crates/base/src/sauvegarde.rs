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
        // Copie sous un autre nom, renommée à la fin : une copie interrompue ne passe pas pour bonne.
        let en_cours = copie.with_extension("en-cours");
        std::fs::copy(base, &en_cours)?;
        let wal = PathBuf::from(format!("{}.wal", base.display()));
        let copie_wal = PathBuf::from(format!("{}.wal", copie.display()));
        if wal.is_file() {
            std::fs::copy(&wal, &copie_wal)?;
        }
        std::fs::rename(&en_cours, &copie)?;
        Some(copie)
    };
    let mut copies: Vec<PathBuf> = std::fs::read_dir(dossier)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(PREFIXE) && n.ends_with(SUFFIXE)))
        .collect();
    copies.sort();
    for vieille in copies.iter().take(copies.len().saturating_sub(garder)) {
        std::fs::remove_file(vieille)?;
        let _ = std::fs::remove_file(format!("{}.wal", vieille.display()));
    }
    Ok(faite)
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
}
