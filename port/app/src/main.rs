//! Another Code: R nativ. `anothercode [ABBILD] [--data ORDNER] [--disc ORDNER] [--seconds N] [--press SKRIPT] [--mute] [--hidden]`
//! Aufbau nach lo12-recomp und FaceShip (GPL-3.0). `--seconds` beendet von selbst und schreibt jede Sekunde ein Bild nach `shots`.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(target_os = "android")]
mod android;
mod code;
mod controls;
mod hooks;
mod keys;
mod menu;
mod options;
mod puzzles;
mod qol;
mod remote;
mod script;
mod setup;
mod sound;
mod speaker;
#[cfg(windows)]
mod start;
mod steer;
#[cfg(windows)]
mod theme;
mod words;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use wii_hw::{GuestOs, Paths, Surround, boot};
use wii_runtime::Mem;

type AnyResult<T> = Result<T, Box<dyn std::error::Error>>;

const TITLE: &str = "Another Code: R";
const MAIN_THREAD_STACK: usize = 256 << 20;
const GUEST_OS: GuestOs = GuestOs { dispatch_interrupt: 0x801e_69e8, decrementer_callback: 0x801e_13b8 };
static FRAMES: AtomicU64 = AtomicU64::new(0);
static DRAWS: AtomicU64 = AtomicU64::new(0);

const GAME: wii_game::Game = wii_game::Game { title: TITLE, program: "anothercode", app_id: "anothercode", versions: &["RNOP01"], discord: None };

/// Wann die Konsole ein Bild zeigen würde. Das Spiel gibt es mal kurz vor, mal kurz nach einem Halbbildwechsel ab, und der nächste
/// Wechsel danach springt um ein Halbbild: Das Bild stand dann 50 statt 33 ms, das nächste 17. Auf der Konsole wartet das Spiel
/// so lange, dass die Abstände gleich bleiben. (Wie in Fragile Dreams; dort steht im Speicher, wie viele Halbbilder jedes Bild steht.)
#[derive(Default)]
struct Pace {
    last: Option<Instant>,
    /// Der Halbbildwechsel nach dem Bild davor, und wie viele Bilder nacheinander schneller kamen als 30 je Sekunde
    /// (doppeltes Spieltempo): Die hält nichts auf.
    next: Option<Instant>,
    quick: u32,
}

impl Pace {
    fn due(&mut self, next: Option<Instant>) -> Option<Instant> {
        const FIELD: f64 = 1.001 / 60.0;
        let next = next?;
        let since = |last: Instant| next.saturating_duration_since(last).as_secs_f64();
        self.quick = if self.next.is_some_and(|last| since(last) < 1.5 * FIELD) { self.quick + 1 } else { 0 };
        self.next = Some(next);
        let due = match self.last {
            Some(last) if self.quick < 3 => {
                let even = last + Duration::from_secs_f64(2.0 * FIELD);
                // (Nie mehr als ein Halbbild später: Sonst liefe das Bild dem Spiel hinterher.)
                let early = even.saturating_duration_since(next).as_secs_f64();
                if (0.2 * FIELD..1.2 * FIELD).contains(&early) { even } else { next }
            }
            _ => next,
        };
        self.last = Some(due);
        Some(due)
    }
}

struct Options {
    data: PathBuf,
    disc: PathBuf,
    /// Das Abbild für die Einrichtung (`--image`, oder auf das Programm gezogen).
    image: Option<PathBuf>,
    seconds: Option<u64>,
    press: Option<script::Script>,
    mute: bool,
    hidden: bool,
    windowed: bool,
    /// Zeigt die Touch-Bedienung immer, auch mit Pad.
    touch: bool,
    /// Schreibt den Ton des Spiels in eine WAV-Datei.
    sound_file: Option<PathBuf>,
    lines: Option<u32>,
    /// Aus `optionen.ini`.
    comfort: options::Options,
}

fn options() -> AnyResult<Options> {
    // Von Haus aus liegt alles neben dem Programm.
    let home = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("data"))).unwrap_or_else(|| "data".into());
    let mut o = Options { disc: home.join("game"), data: home, image: None, seconds: None, press: None, mute: false, hidden: false, windowed: false, touch: false, sound_file: None, lines: None, comfort: Default::default() };
    #[cfg(target_os = "android")]
    let mut args = {
        android::arguments().into_iter()
    };
    #[cfg(not(target_os = "android"))]
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--mute" => o.mute = true,
            "--hidden" => o.hidden = true,
            "--touch" => o.touch = true,
            "--fenster" | "--windowed" => o.windowed = true,
            _ if !flag.starts_with("--") => o.image = Some(flag.into()),
            _ => {
                let value = args.next().ok_or_else(|| format!("{flag}: a value is missing"))?;
                match flag.as_str() {
                    "--data" => o.data = value.into(),
                    "--disc" => o.disc = value.into(),
                    "--image" => o.image = Some(value.into()),
                    "--seconds" => o.seconds = Some(value.parse()?),
                    "--press" => o.press = Some(value.parse()?),
                    "--ton" => o.sound_file = Some(value.into()),
                    "--lines" => o.lines = Some(value.parse()?),
                    _ => return Err(format!("unknown: {flag}").into()),
                }
            }
        }
    }
    o.comfort = options::Options::read(&o.data);
    o.comfort.always_touch = o.touch;
    Ok(o)
}

#[cfg(not(target_os = "android"))]
fn main() -> AnyResult<()> {
    #[cfg(windows)]
    setup::sharp_windows();
    play().inspect_err(|e| {
        eprintln!("[error] {e}");
        if !std::env::args().any(|flag| flag == "--hidden") {
            setup::complain(&e.to_string());
        }
    })
}

/// (Android fängt in `android.rs` an.)
fn play() -> AnyResult<()> {
    wii_game::set(GAME);
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut o = options()?;
    let (data, disc) = (o.data.clone(), o.disc.clone());
    std::fs::create_dir_all(data.join("shots")).map_err(|e| {
        format!("{}\n{}: {e}", words::t("Hier lässt sich nichts speichern. Lege das Programm in einen eigenen Ordner.", "Nothing can be saved here. Put the program into a folder of your own."), data.display())
    })?;
    #[cfg(windows)]
    {
        setup::only_one(&data)?;
        setup::keep_log(&data);
    }
    // `AC_START`: das Startfenster auch in einem Testlauf.
    #[cfg(windows)]
    if std::env::var_os("AC_CODE").is_none() {
        let stay = !o.hidden && o.press.is_none() && o.seconds.is_none() || std::env::var_os("AC_START").is_some();
        if (o.image.is_some() || setup::needed(&disc, &data) || stay && o.comfort.start_window) && !start::run(o.image.clone(), &disc, &data, o.hidden, stay, &mut o.comfort)? {
            return Ok(());
        }
    }
    #[cfg(not(any(windows, target_os = "android")))]
    if std::env::var_os("AC_CODE").is_none() && (o.image.is_some() || setup::needed(&disc, &data)) && !setup::run(o.image.clone(), &disc, &data, o.hidden)? {
        return Ok(());
    }
    // `AC_LOG=2`: auch jede Datei, die das Spiel liest.
    if let Some(level) = std::env::var("AC_LOG").ok().and_then(|n| n.parse().ok()) {
        wii_hw::diag::VERBOSITY.store(level, Ordering::Relaxed);
    }
    let dol = wii_dol::Dol::parse(std::fs::read(disc.join("sys/main.dol"))?)?;
    // Das Spiel zeichnet obere und untere Bildhälfte nacheinander (Kantenglättung der Wii).
    wii_hw::gx::HALVES.store(228, Ordering::Relaxed);
    let (boot_bin, bi2_bin, fst_bin, ios) = boot::read_boot_files(&disc)?;
    eprintln!("[spiel] {} IOS {ios:?}", String::from_utf8_lossy(&boot_bin[..6]));
    wii_hw::crash::install(wii_hw::crash::Config { dir: data.join("crashes"), version: env!("CARGO_PKG_VERSION").into(), settings: String::new() }, None);
    wii_render::on_failure(wii_hw::crash::report_error);
    let mem = Mem::new();
    wii_hw::crash::attach_memory(mem);
    for section in &dol.sections {
        mem.write_bytes(section.address, dol.section_bytes(section));
    }
    let ios_version = ios.ok_or("tmd.bin names no IOS")?;
    boot::setup(mem, &boot::BootImage { boot_bin: &boot_bin, bi2_bin: &bi2_bin, fst_bin: &fst_bin, ios_version });
    code::load(&data.join("code"))?;
    let _ = wii_hw::EXIT.set(wii_render::exit);
    wii_render::pause::set_pause_menu(Box::new(menu::Menu::new(data.clone(), o.comfort.clone(), o.mute, o.hidden)));
    let (display, mut sink) = wii_render::create(window(&o))?;
    // Die Sprache der Konsole wählt die Texte des Spiels.
    let paths = Paths { disc, nand: data.join("nand"), save_backups: None, language: Some(words::console_language()), surround: Surround::Off };
    #[cfg(target_os = "android")]
    if std::env::var_os("AC_KERNE").is_none_or(|v| v != "0") {
        let _ = wii_hw::GRAPHICS_THREAD.set(android::on_the_fastest_cores);
    }
    wii_hw::install(mem, GUEST_OS, paths, || {})?;
    sound::start(if o.mute { 0.0 } else { 1.0 }, o.sound_file.as_deref())?;
    o.comfort.apply(o.mute);
    wii_input::configure(o.comfort.settings().input);
    controls::set_up();
    if o.press.is_some() || o.hidden {
        script::take_over();
    }
    if let Some(file) = std::env::var_os("AC_STEUER") {
        steer::start(file.into(), mem);
    }
    let mut pace = Pace::default();
    wii_hw::set_frame_sink(Box::new(move |mut frame| {
        // (In manchen Rätseln kommt ein Bild in Teilen, weil das Spiel mitten darin eine Kopie liest: Nur der letzte zeigt es.)
        let shown = frame.commands.iter().any(|c| matches!(c, wii_hw::gx::Command::Present { .. }));
        frame.due = if shown { pace.due(wii_hw::next_field()) } else { wii_hw::next_field() };
        FRAMES.store(frame.picture, Ordering::Relaxed);
        let draws = frame.commands.iter().filter(|c| matches!(c, wii_hw::gx::Command::Draw(_))).count();
        DRAWS.fetch_add(draws as u64, Ordering::Relaxed);
        // `AC_DRAWS=1500`: was in diesem und den nächsten acht Bildern gezeichnet wird.
        if let Some(first) = std::env::var("AC_DRAWS").ok().and_then(|n| n.parse::<u64>().ok()).filter(|n| (*n..n + 9).contains(&frame.picture)) {
            eprintln!("[bild {}] {} Zeichnungen, {} neue Texturen, seit Anfang {}", frame.picture, draws, frame.uploads.len(), frame.picture - first);
            for command in frame.commands.iter().filter(|c| !matches!(c, wii_hw::gx::Command::Draw(_))) {
                eprintln!("    {command:?}");
            }
            // Je Zeichnung: Ausschnitt, Schere, Projektion, größte Textur.
            for command in &frame.commands {
                if let wii_hw::gx::Command::Draw(d) = command {
                    let at = d.blocks.xf_regs as usize + 0x20;
                    let projection: Vec<f32> = frame.consts.get(at..at + 7).unwrap_or_default().iter().map(|w| f32::from_bits(*w)).collect();
                    eprintln!("    z {:?} s {:?} p {projection:?} n {}", d.state.viewport.map(f32::from_bits), d.state.scissor, d.index_count);
                }
            }
            for t in &frame.uploads {
                eprintln!("    neue Textur {} {}x{}", t.id, t.width, t.height);
            }
        }
        sink(frame);
    }));
    wii_hw::set_field_gate(wii_render::frames_full);
    std::thread::Builder::new().name("guest main".into()).stack_size(MAIN_THREAD_STACK).spawn(move || {
        wii_hw::run_main_thread(dol.entry);
        eprintln!("ENDE: das Spiel ist zurückgekehrt");
        wii_render::exit(2);
    })?;
    std::thread::spawn(move || {
        let waited = &wii_hw::gx::WAITED;
        for second in 1.. {
            std::thread::sleep(Duration::from_secs(1));
            eprintln!("[{second:3} s] Bilder {} Zeichnungen {} Kopien {} Warten {}/{} ms", FRAMES.load(Ordering::Relaxed), DRAWS.load(Ordering::Relaxed), hooks::COPIES.load(Ordering::Relaxed), waited[0].load(Ordering::Relaxed), waited[1].load(Ordering::Relaxed) / 1000);
            if let Some(script) = &o.press {
                script.second(second);
            }
            // Hilfe bei Hängern: wo steht jeder Thread?
            if std::env::var("AC_THREADS").is_ok_and(|at| at.split(',').any(|s| s.parse() == Ok(second))) {
                wii_hw::diag::dump_threads(mem);
            }
            // `AC_SHOTS=5`: nur alle fünf Sekunden ein Bild, 0 für keines.
            let every = std::env::var("AC_SHOTS").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
            if o.seconds.is_some() && every > 0 && second % every == 0 {
                wii_render::shoot(data.join(format!("shots/{second:03}.png")));
            }
            if o.seconds == Some(second) {
                wii_hw::finish_saving();
                eprintln!("ENDE: Zeit um");
                wii_render::exit(0);
            }
        }
    });
    display.run()
}

fn window(o: &Options) -> wii_render::Options {
    use wii_settings::{Vsync, WindowMode};
    let between = o.comfort.smooth;
    wii_render::Options {
        title: TITLE.into(),
        settings: wii_render::Settings {
            aspect: 16.0 / 9.0,
            lines: Some(o.lines.unwrap_or(o.comfort.lines)),
            msaa: 1,
            anisotropy: 8,
            vsync: if o.hidden && !between { Vsync::Off } else { Vsync::On },
            interpolate: between,
            frame_cap: o.comfort.settings().graphics.framerate_cap,
            frame_cap_custom: o.comfort.settings().graphics.framerate_custom,
            // `AC_BILDER=ordner,900,960[,0.5]`: jedes Spielbild dieser Nummern als PNG; mit Anteil erst das Zwischenbild, dann das Spielbild selbst.
            dump: std::env::var("AC_BILDER").ok().and_then(|what| {
                let mut parts = what.split(',');
                let (dir, from, to) = (parts.next()?.into(), parts.next()?.parse().ok()?, parts.next()?.parse().ok());
                let blend = parts.next().and_then(|share| share.parse().ok());
                Some(wii_render::Dump { dir, every: 1, from, to, blend, steps: if blend.is_some() { vec![1.0] } else { Vec::new() } })
            }),
            cache_dir: Some(o.data.join("cache")),
            ..wii_render::example_settings()
        },
        aspect_from_window: false,
        display: wii_settings::DisplaySettings { window_mode: if !o.comfort.full_screen || o.windowed || o.hidden { WindowMode::Windowed } else { WindowMode::Borderless }, width: if o.hidden { 1280 } else { 1600 }, height: if o.hidden { 720 } else { 900 }, ..Default::default() },
        validation: false,
        background: o.hidden,
        overlay: Default::default(),
        game_files: o.disc.join("files"),
        vr: None,
        settings_file: None,
        start_settings: Some(o.comfort.settings()),
        hd_keys: None,
        hd_pack_built: false,
        texture_pack_files: None,
        menu_host: None,
        hdr_calibration: false,
        early_start: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_keep_their_distance_when_the_game_hands_them_over_around_a_field() {
        let start = Instant::now();
        let field = |n: f64| start + Duration::from_secs_f64(n * 1.001 / 60.0);
        let mut pace = Pace::default();
        // Der Wechsel nach der Abgabe: mal ein Halbbild früher, mal später.
        let due: Vec<_> = [2.0, 5.0, 6.0, 8.0, 11.0, 12.0, 14.0].iter().map(|&n| pace.due(Some(field(n))).unwrap()).collect();
        for pair in due[1..].windows(2) {
            assert!(((pair[1] - pair[0]).as_secs_f64() - 2.0 * 1.001 / 60.0).abs() < 1e-6, "{pair:?}");
        }
        // Eine echte Pause bleibt eine, und lauter schnelle Bilder werden nicht aufgehalten.
        assert_eq!(pace.due(Some(field(30.0))), Some(field(30.0)));
        let quick: Vec<_> = (31..40).map(|n| pace.due(Some(field(f64::from(n)))).unwrap()).collect();
        assert_eq!(quick[3..], (34..40).map(|n| field(f64::from(n))).collect::<Vec<_>>()[..]);
    }
}
