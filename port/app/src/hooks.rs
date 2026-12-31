//! Threads und Ausgaben. Nach lo12-recomp und FaceShip (GPL-3.0).

use crate::code::original;
use wii_hw::report::{self, GuestArgs};
use wii_hw::sched;
use wii_runtime::cpu::MSR_EE;
use wii_runtime::{Cpu, GuestFn, module_loaded, module_unloaded};

pub const HOOKS: [(&str, GuestFn); 10] = [
    ("ras_code", hle_ras_code),
    ("film_read", hle_film_read),
    ("walk_by_pointer", hle_walk_by_pointer),
    ("copy_tex", hle_copy_tex),
    ("os_link", hle_os_link),
    ("os_unlink", hle_os_unlink),
    ("os_save_context", hle_os_save_context),
    ("os_load_context", hle_os_load_context),
    ("os_init_context", hle_os_init_context),
    ("os_report", hle_os_report),
];

/// Wie viele Bilder bisher in den Speicher des Spiels gingen.
pub static COPIES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

extern "C" fn hle_os_save_context(c: &mut Cpu) {
    let context = c.r[3];
    original(0x801e_28b4, c);
    sched::context_saved(context);
}

extern "C" fn hle_os_load_context(c: &mut Cpu) {
    sched::load_context(c);
}

extern "C" fn hle_os_init_context(c: &mut Cpu) {
    let context = c.r[3];
    original(0x801e_2a98, c);
    sched::context_initialized(context);
}

extern "C" fn hle_os_report(c: &mut Cpu) {
    let text = report::format(c.mem, c.r[3], &mut GuestArgs::new(c, 4));
    eprintln!("[spiel] {}", text.trim_end_matches('\n'));
}

/// `GXCopyTex(ziel, löschen)`. Viele dieser Bilder liest das Spiel selbst: die Trefferflächen der Objekte im Detailmodus, die Vorschau
/// eines Spielstands, Fotos. Sie müssen also wirklich in seinen Speicher. Das kostet je Kopie ein Warten auf die Grafikkarte, deshalb
/// bleiben die, die jedes Bild neu entstehen und nur als Textur dienen, dort: Überblendungen, Leuchten und der Schatten der Figur.
extern "C" fn hle_copy_tex(c: &mut Cpu) {
    const ONLY_TEXTURES: [std::ops::Range<u32>; 3] = [0x8003_0df8..0x8003_0f08, 0x800a_520c..0x800a_5614, 0x800f_e8d0..0x800f_ee90];
    // Das ganze Bild. Eine Überblendung aus dem Drehbuch kopiert es im nächsten Bild von Hand (800e2ebc); dieses Byte kündigt sie an.
    const SCREEN: [std::ops::Range<u32>; 3] = [0x8002_a048..0x8002_a974, 0x8002_a974..0x8002_ad24, 0x8002_b594..0x8002_b81c];
    const DISSOLVE: u32 = 0x8041_5e45;
    let from = |ranges: &[std::ops::Range<u32>]| ranges.iter().any(|range| range.contains(&c.lr));
    if !from(&ONLY_TEXTURES) && (!from(&SCREEN) || c.mem.r8(DISSOLVE) != 0) {
        // Die Trefferkarte entsteht jedes Bild neu: Die von vor zwei, drei Bildern genügt (fast immer), und niemand wartet auf die Grafikkarte.
        const HIT_MAP: std::ops::Range<u32> = 0x8002_97c4..0x8002_994c;
        // Erst was schon wartet: Sonst nähme eine ältere Kopie an dieselbe Stelle die Ansage für sich.
        wii_hw::settle_graphics();
        if HIT_MAP.contains(&c.lr) && !crate::puzzles::wants_fresh_hits(c.mem) {
            wii_hw::gx::read_by_game_late(c.r[3]);
        } else {
            wii_hw::gx::read_by_game(c.r[3]);
        }
        COPIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    // `AC_COPIES=1`: jede neue Stelle, die ein Bild kopiert, und wohin.
    static SEEN: std::sync::Mutex<Vec<(u32, u32)>> = std::sync::Mutex::new(Vec::new());
    if std::env::var_os("AC_COPIES").is_some() {
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if !seen.contains(&(c.lr, c.r[3])) {
            seen.push((c.lr, c.r[3]));
            eprintln!("[kopie] von {:08x} nach {:08x}", c.lr, c.r[3]);
        }
    }
    original(0x8020_7a60, c);
}

/// Jedes Bild, solange das RAS auf seine Knopffolge wartet.
extern "C" fn hle_ras_code(c: &mut Cpu) {
    crate::controls::ras_offered(c.r[4]);
    original(0x800c_3c6c, c);
}

/// Der Filmspieler bestellt das nächste Stück und merkt sich erst danach, dass er es bestellt hat. Käme die Antwort dazwischen, wartete er
/// für immer. Also darf ihn dabei nichts unterbrechen. (r4 = 0: Er wartet selbst auf die Scheibe, das geht nur mit Unterbrechungen.)
extern "C" fn hle_film_read(c: &mut Cpu) {
    let enabled = c.msr & MSR_EE;
    if c.r[4] == 0 || enabled == 0 {
        return original(0x8010_d158, c);
    }
    c.set_msr(c.msr & !MSR_EE);
    original(0x8010_d158, c);
    c.set_msr(c.msr | enabled);
}

/// Jedes Bild beim Laufen: Zeigt der Zeiger auf einen der Pfeile am Rand? In +0x20bc steht, welche es gibt (4 links, 8 rechts).
extern "C" fn hle_walk_by_pointer(c: &mut Cpu) {
    let arrows = c.r[3] + 0x20bc;
    original(0x8007_9c48, c);
    if c.mem.r32(arrows) & 0xF != 0 {
        crate::controls::walk_offered();
    }
}

/// `OSLink(modul, bss)`: Das Spiel hat eine `.rel` gelesen und an ihren Platz gebunden. Ab jetzt stehen ihre Adressen für den
/// vorab übersetzten Code; erkannt wird sie an der Nummer in ihrem Kopf.
extern "C" fn hle_os_link(c: &mut Cpu) {
    let module = c.r[3];
    original(0x801e_728c, c);
    if c.r[3] == 0 {
        eprintln!("[modul] bei {module:08x} abgelehnt");
        return;
    }
    let number = c.mem.r32(module);
    let known = module_loaded(&number.to_string(), module);
    crate::controls::module(number, true);
    eprintln!("[modul] {number} bei {module:08x}{}", if known { "" } else { ": NICHT ÜBERSETZT" });
}

extern "C" fn hle_os_unlink(c: &mut Cpu) {
    let module = c.r[3];
    original(0x801e_74d0, c);
    if let Some(number) = module_unloaded(module) {
        eprintln!("[modul] {number} entladen");
        crate::controls::module(number.parse().unwrap_or(0), false);
    }
}
