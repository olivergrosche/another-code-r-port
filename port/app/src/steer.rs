//! Bedienung eines laufenden Spiels für Tests: `AC_STEUER=DATEI`. Jede Zeile, die an die Datei angehängt wird, ist ein
//! Schritt wie bei `--press` (`A`, `lean0/1`, `_B`, `tempo3`), `warte 500` (Millisekunden) oder `bild PFAD`.

use crate::script::Step;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::Duration;

static CALLS: std::sync::Mutex<Vec<Vec<u32>>> = std::sync::Mutex::new(Vec::new());

pub fn calls(c: &mut wii_runtime::Cpu) {
    for call in std::mem::take(&mut *CALLS.lock().unwrap()) {
        let Some((&address, arguments)) = call.split_first() else { continue };
        eprintln!("[ruf] {address:08x} -> {:08x}", crate::qol::call(c, address, arguments));
    }
}

static MEM: std::sync::OnceLock<wii_runtime::Mem> = std::sync::OnceLock::new();

pub fn start(file: PathBuf, mem: wii_runtime::Mem) {
    let _ = MEM.set(mem);
    std::thread::spawn(move || {
        let mut at = 0;
        loop {
            std::thread::sleep(Duration::from_millis(20));
            let Ok(mut open) = std::fs::File::open(&file) else { continue };
            if open.seek(SeekFrom::Start(at)).is_err() {
                continue;
            }
            let mut lines = BufReader::new(open);
            let mut line = String::new();
            while lines.read_line(&mut line).is_ok_and(|n| n > 0) && line.ends_with('\n') {
                at += line.len() as u64;
                run(line.trim());
                line.clear();
            }
        }
    });
}

fn run(line: &str) {
    match line.split_once(' ') {
        Some(("warte", time)) => std::thread::sleep(Duration::from_millis(time.parse().unwrap_or(0))),
        // `lies 80440550 4`: so viele Wörter aus dem Speicher des Spiels. `setz 80440550 ffffffff`: ein Wort dorthin.
        Some(("lies", what)) => {
            let mut parts = what.split(' ');
            let at = parts.next().and_then(|at| u32::from_str_radix(at, 16).ok());
            let count = parts.next().and_then(|n| n.parse().ok()).unwrap_or(1);
            if let (Some(at), Some(mem)) = (at, MEM.get()) {
                let words: Vec<String> = (0..count).map(|i| format!("{:08x}", mem.r32(at + 4 * i))).collect();
                eprintln!("[lies] {at:08x}: {}", words.join(" "));
            }
        }
        Some(("setz", what)) => {
            let mut parts = what.split(' ').filter_map(|v| u32::from_str_radix(v, 16).ok());
            if let (Some(at), Some(value), Some(mem)) = (parts.next(), parts.next(), MEM.get()) {
                mem.w32(at, value);
            }
        }
        // `ruf 800e629c 80440598 0 1`: ruft eine Funktion des Spiels beim nächsten Bild auf.
        Some(("ruf", what)) => CALLS.lock().unwrap().push(what.split(' ').filter_map(|v| u32::from_str_radix(v, 16).ok()).collect()),
        // `datei 92bc1520 46000 ../work/y.bin`: so viele Bytes in eine Datei.
        Some(("datei", what)) => {
            let mut parts = what.split(' ');
            let mut hex = || parts.next().and_then(|v| u32::from_str_radix(v, 16).ok());
            if let (Some(at), Some(size), Some(mem)) = (hex(), hex(), MEM.get()) {
                let written = parts.next().zip(mem.bytes(at, size)).map(|(path, bytes)| std::fs::write(path, bytes));
                eprintln!("[datei] {at:08x}: {written:?}");
            }
        }
        // Wie von echten Geräten: `taste KeyW 800`, `klick Left 200` (Millisekunden), `maus 0.3/0.4` (Anteil des Bildes) und
        // `pad LeftStickX=1 South 500` (`pad LeftStickX=1 halten 500`: bleibt gehalten). Das echte Pad zählt von da an nicht mehr.
        Some((device @ ("taste" | "klick" | "maus" | "pad"), what)) => device_step(device, what),
        Some(("bild", path)) => wii_render::shoot(path.into()),
        _ => match Step::parse(line) {
            Some(step) => {
                step.play(Duration::from_millis(120));
                std::thread::sleep(Duration::from_millis(80));
            }
            None => eprintln!("[steuer] unbekannt: {line}"),
        },
    }
}

fn device_step(device: &str, what: &str) {
    use wii_input::Pad;
    use wii_settings::{Key, MouseButton, PadAxis, PadButton};
    let mut words: Vec<&str> = what.split(' ').collect();
    let time = Duration::from_millis(words.last().and_then(|w| w.parse().ok()).inspect(|_| _ = words.pop()).unwrap_or(120));
    let mut pad = Pad::default();
    if device != "pad" {
        wii_input::pretend(pad);
    }
    match device {
        "taste" => {
            let keys: Vec<Key> = words.iter().filter_map(|w| Key::from_name(w)).collect();
            keys.iter().for_each(|&k| wii_input::key(k, true));
            std::thread::sleep(time);
            keys.iter().for_each(|&k| wii_input::key(k, false));
        }
        "klick" => {
            let Some(button) = words.first().and_then(|w| MouseButton::from_name(w)) else { return };
            wii_input::mouse_button(button, true);
            std::thread::sleep(time);
            wii_input::mouse_button(button, false);
        }
        "maus" => {
            let at = words.first().and_then(|w| w.split_once('/')).and_then(|(x, y)| Some([x.parse::<f32>().ok()? * 2.0 - 1.0, y.parse::<f32>().ok()? * 2.0 - 1.0]));
            wii_input::cursor(at);
        }
        _ => {
            for word in words {
                match word.split_once('=') {
                    Some((axis, value)) => _ = PadAxis::from_name(axis).zip(value.parse().ok()).map(|(a, v)| pad.set_axis(a, v)),
                    None => _ = PadButton::from_name(word).map(|b| pad.set_button(b, true)),
                }
            }
            wii_input::pretend(pad);
            std::thread::sleep(time);
            // (Mit `halten` bleibt es so bis zum nächsten Schritt: Stick halten und dabei drücken.)
            if what.contains("halten") {
                return;
            }
            wii_input::pretend(Pad::default());
        }
    }
    std::thread::sleep(Duration::from_millis(60));
}
