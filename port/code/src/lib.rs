//! Übersetzt main.dol aus dem Abbild des Spielers in Rust-Quelltext; `wii_library` baut daraus die Bibliothek.
//! Aufbau nach lo12-recomp (GPL-3.0, adriadam10).

use std::path::{Path, PathBuf};
pub use wii_library::Result;
use wii_library::Stamp;
use wii_recomp::{Analysis, Config, GenStats, RegionMap};

const CONFIG: &str = include_str!("../../ac.cfg");
/// In so viele Teile wird der Code zum gleichzeitigen Übersetzen zerlegt.
const PARTS: usize = 128;

/// Der Code, den das Spiel nachlädt (Titel, Karte, Rätsel). `debugmenu` und `test01` sind Reste der Entwickler: Sie gehören zu
/// einem anderen Hauptprogramm, und `debugmenu` trägt die Nummer von `map`.
fn modules(game: &Path) -> Result<Vec<Vec<u8>>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(game.join("files/REVOLUTION"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "rel") && !path.file_stem().is_some_and(|n| n == "debugmenu" || n == "test01") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files.into_iter().map(std::fs::read).collect::<std::io::Result<_>>()?)
}

pub fn translate(game: &Path, out: &Path) -> Result<GenStats> {
    let mut dol = wii_dol::Dol::parse(std::fs::read(game.join("sys/main.dol"))?)?;
    let config = Config::parse(CONFIG)?;
    let region = RegionMap::parse("game RNOP01\nrange 7e000000 81800000 0")?;
    let (modules, wanted) = wii_recomp::rel::link(&mut dol, &modules(game)?)?;
    let entries: Vec<u32> = config.entries.iter().copied().chain(wanted).chain(modules.iter().flat_map(|m| m.entries.clone())).collect();
    let analysis = Analysis::run_with(&dol, &entries);
    for addr in config.hooks.keys().chain(&config.noreturn) {
        if !analysis.entries.contains_key(addr) {
            return Err(format!("ac.cfg: {addr:#010x} ist kein Funktionsanfang").into());
        }
    }
    std::fs::create_dir_all(out)?;
    let options = wii_recomp::Options { parts: PARTS, config, region, modules };
    Ok(wii_recomp::generate(&analysis, out, &options)?)
}

pub fn stamp() -> Stamp {
    Stamp::of(&[CONFIG, include_str!("lib.rs")])
}

pub fn library(folder: &Path) -> PathBuf {
    stamp().library(folder)
}
