//! Das Komfort-Menü im Spiel: F2, beide Sticks gedrückt, auf dem Tablet ≡ oder die Zurück-Geste.

use crate::options::{LINES, Options};
use crate::words::t;
use egui::epaint::{ImageData, Primitive};
use egui::{Align2, Color32, FontId, Pos2, Rect, Rounding, Stroke, pos2, vec2};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use wii_render::pause::{Input, PauseMenu, Pointer, PointerButton, Triangles, Update};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Back,
    Controls,
    FullScreen,
    Lines,
    Smooth,
    Volume,
    Tempo,
    PointerSpeed,
    TouchSize,
    TouchOpacity,
    StartWindow,
    Quit,
}

const PHONE: bool = cfg!(target_os = "android");

fn rows() -> impl Iterator<Item = Row> {
    use Row::*;
    [Back, Controls, FullScreen, Lines, Smooth, Volume, Tempo, PointerSpeed, TouchSize, TouchOpacity, StartWindow, Quit]
        .into_iter()
        .filter(|row| match row {
            FullScreen | StartWindow => !PHONE,
            TouchSize | TouchOpacity => PHONE,
            _ => true,
        })
}

/// Was sich schon im Startfenster einstellen lässt.
#[cfg(windows)]
pub fn start_rows() -> impl Iterator<Item = Row> {
    rows().filter(|row| !matches!(row, Row::Back | Row::Controls | Row::Quit))
}

/// Der nächste Wert einer Liste, `up` aufwärts; am Ende bleibt er.
fn step(list: &[u32], value: u32, up: bool) -> u32 {
    let at = list.iter().position(|&v| v == value).unwrap_or(0);
    list[if up { (at + 1).min(list.len() - 1) } else { at.saturating_sub(1) }]
}

fn slide(value: u32, by: u32, least: u32, most: u32, up: bool) -> u32 {
    if up { (value + by).min(most) } else { value.saturating_sub(by).max(least) }
}

impl Row {
    pub fn label(self) -> &'static str {
        match self {
            Row::Back => t("Zurück zum Spiel", "Back to the game"),
            Row::Controls => t("Steuerung ansehen", "Show the controls"),
            Row::FullScreen => t("Vollbild", "Full screen"),
            Row::Lines => t("Auflösung", "Resolution"),
            Row::Smooth => t("Flüssigere Bewegungen", "Smoother motion"),
            Row::Volume => t("Lautstärke", "Volume"),
            Row::Tempo => t("Spieltempo", "Game speed"),
            Row::PointerSpeed => t("Zeigertempo", "Pointer speed"),
            Row::TouchSize => t("Größe der Knöpfe", "Button size"),
            Row::TouchOpacity => t("Deckkraft der Knöpfe", "Button opacity"),
            Row::StartWindow => t("Startfenster", "Start window"),
            Row::Quit => t("Spiel beenden", "Quit the game"),
        }
    }

    /// Ein Satz dazu, unten im Menü.
    pub fn hint(self) -> &'static str {
        match self {
            Row::Back | Row::Controls | Row::FullScreen | Row::Volume | Row::TouchSize | Row::TouchOpacity | Row::Lines => "",
            Row::Smooth => t("Zeichnet Bilder zwischen den 30 des Spiels, reagiert etwas später. Nur bei Spieltempo 1×.", "Draws pictures between the game's 30, answers a little later. Only at game speed 1×."),
            Row::Tempo => t("Alles läuft doppelt so schnell, auch die Filme.", "Everything runs twice as fast, the films too."),
            Row::PointerSpeed => t("Für Controller-Sticks und Pfeiltasten.", "For the controller's sticks and the arrow keys."),
            Row::StartWindow => t("Aus: Es geht gleich ins Spiel. Dort steht dieser Schalter im Menü (F2).", "Off: the game starts at once. This switch is in its menu too (F2)."),
            Row::Quit => t("Nicht Gespeichertes geht verloren.", "What is not saved is lost."),
        }
    }

    pub fn value(self, o: &Options) -> String {
        let on = |on: bool| if on { t("An", "On") } else { t("Aus", "Off") }.to_string();
        match self {
            Row::Back | Row::Controls | Row::Quit => String::new(),
            Row::FullScreen => on(o.full_screen),
            Row::StartWindow => on(o.start_window),
            Row::Lines => format!("{} {}", o.lines, t("Zeilen", "lines")),
            Row::Smooth => on(o.smooth),
            Row::Volume => format!("{} %", o.volume),
            Row::Tempo => format!("{}×", o.tempo),
            Row::PointerSpeed => format!("{} %", o.pointer_speed),
            Row::TouchSize => format!("{} %", o.touch_size),
            Row::TouchOpacity => format!("{} %", o.touch_opacity),
        }
    }

    pub fn change(self, o: &mut Options, up: bool) {
        match self {
            Row::Back | Row::Controls | Row::Quit => {}
            Row::FullScreen => o.full_screen = !o.full_screen,
            Row::StartWindow => o.start_window = !o.start_window,
            Row::Lines => o.lines = step(&LINES, o.lines, up),
            Row::Smooth => o.smooth = !o.smooth,
            Row::Volume => o.volume = slide(o.volume, 10, 0, 100, up),
            Row::Tempo => o.tempo = step(&[1, 2], o.tempo, up),
            Row::PointerSpeed => o.pointer_speed = slide(o.pointer_speed, 10, 40, 200, up),
            Row::TouchSize => o.touch_size = slide(o.touch_size, 10, 60, 160, up),
            Row::TouchOpacity => o.touch_opacity = slide(o.touch_opacity, 10, 20, 100, up),
        }
    }
}

/// Gehaltene Richtungen (hoch, runter, links, rechts): Nach kurzem Warten gelten sie immer wieder.
#[derive(Default)]
pub struct Hold([Option<Instant>; 4]);

impl Hold {
    const WAITS: Duration = Duration::from_millis(400);
    const EVERY: Duration = Duration::from_millis(70);

    /// Welche jetzt noch einmal gelten. `was`: was beim letzten Mal gehalten war.
    pub fn again(&mut self, now: [bool; 4], was: [bool; 4], time: Instant) -> [bool; 4] {
        std::array::from_fn(|i| {
            let due = &mut self.0[i];
            if !now[i] {
                *due = None;
            } else if !was[i] {
                *due = Some(time + Self::WAITS);
            } else if due.is_some_and(|due| due <= time) {
                *due = Some(time + Self::EVERY);
                return true;
            }
            false
        })
    }
}

pub struct Menu {
    data: PathBuf,
    mute: bool,
    /// Ein Testlauf: Sein Fenster bleibt neben dem Bildschirm.
    hidden: bool,
    options: Options,
    open: bool,
    /// Die Seite mit der Steuerung liegt über den Zeilen.
    help: bool,
    at: usize,
    last: wii_input::Nav,
    hold: Hold,
    ctx: egui::Context,
    /// Die Schriftzeichen, wie egui sie nach und nach anlegt.
    letters: (Vec<u8>, [usize; 2]),
    /// Wo die Zeilen zuletzt standen.
    places: Vec<Rect>,
    clicks: Vec<Pos2>,
}

impl Menu {
    pub fn new(data: PathBuf, options: Options, mute: bool, hidden: bool) -> Menu {
        Menu { data, mute, hidden, options, open: false, help: false, at: 0, last: Default::default(), hold: Hold::default(), ctx: egui::Context::default(), letters: (Vec::new(), [0; 2]), places: Vec::new(), clicks: Vec::new() }
    }

    /// Wählt oder ändert die Zeile und sagt, ob das Spiel enden soll.
    fn act(&mut self, row: Row, up: bool, chosen: bool) -> bool {
        match row {
            Row::Back if chosen => self.open = false,
            Row::Controls => self.help = chosen,
            Row::Quit => return chosen,
            _ => row.change(&mut self.options, up),
        }
        false
    }

    fn draw(&mut self, size: [f32; 2], pixels_per_point: f32) -> (Vec<Triangles>, bool) {
        let [w, h] = size.map(|v| v / pixels_per_point);
        let all: Vec<Row> = rows().collect();
        let Menu { ctx, options, at, places, help, .. } = self;
        let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))), max_texture_side: Some(2048), ..Default::default() };
        // (Nicht als Vergrößerung: Die rechnete egui in die Größe des Schirms ein, und der Rand schnitte das Menü ab.)
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(pixels_per_point);
        let output = ctx.run(input, |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            // Nachtblau und Mondlicht.
            let (gold, blue, pale) = (Color32::from_rgb(214, 190, 120), Color32::from_rgb(142, 184, 226), Color32::from_rgb(226, 232, 230));
            painter.rect_filled(Rect::from_min_size(Pos2::ZERO, vec2(w, h)), Rounding::ZERO, Color32::from_black_alpha(140));
            let s = (h / 720.0).max(0.45);
            let width = (if *help { 980.0 * s } else { 640.0 * s }).max(w * 0.42).min(w * 0.96);
            let head = 58.0 * s;
            let foot = 48.0 * s;
            let row = ((h * 0.94 - head - foot) / all.len() as f32).min(44.0 * s);
            let tall = head + foot + row * all.len() as f32;
            let panel = Rect::from_center_size(pos2(w / 2.0, h / 2.0), vec2(width, tall));
            painter.rect(panel, Rounding::same(6.0 * s), Color32::from_rgba_unmultiplied(16, 22, 40, 240), Stroke::new(2.0 * s, gold));
            painter.text(panel.min + vec2(22.0 * s, head * 0.5), Align2::LEFT_CENTER, if *help { t("Steuerung", "Controls") } else { t("Einstellungen", "Settings") }, FontId::proportional(28.0 * s), gold);
            places.clear();
            if *help {
                controls_page(&painter, panel, head, foot, s, [gold, blue, pale]);
                if let Some((german, english)) = crate::controls::hint() {
                    let at = pos2(panel.min.x + panel.width() * 0.2, panel.min.y + head * 0.5);
                    painter.text(at, Align2::LEFT_CENTER, t(german, english), FontId::proportional((panel.width() * 0.0165).min(17.0 * s)), Color32::WHITE);
                }
                return;
            }
            for (i, &item) in all.iter().enumerate() {
                let place = Rect::from_min_size(panel.min + vec2(10.0 * s, head + row * i as f32), vec2(width - 20.0 * s, row));
                places.push(place);
                let here = i == *at;
                if here {
                    painter.rect_filled(place.shrink2(vec2(0.0, 1.5 * s)), Rounding::same(4.0 * s), Color32::from_rgb(40, 56, 92));
                }
                let font = FontId::proportional((row * 0.52).min(22.0 * s));
                painter.text(place.left_center() + vec2(14.0 * s, 0.0), Align2::LEFT_CENTER, item.label(), font.clone(), if here { Color32::WHITE } else { pale });
                let value = item.value(options);
                if !value.is_empty() {
                    let middle = pos2(place.max.x - width * 0.19, place.center().y);
                    painter.text(middle, Align2::CENTER_CENTER, value, font.clone(), blue);
                    let color = if here { blue } else { blue.gamma_multiply(0.4) };
                    for side in [-1.0_f32, 1.0] {
                        let tip = middle + vec2(side * width * 0.165, 0.0);
                        let back = -side * row * 0.2;
                        painter.add(egui::Shape::convex_polygon(vec![tip, tip + vec2(back, -row * 0.18), tip + vec2(back, row * 0.18)], color, Stroke::NONE));
                    }
                }
            }
            let hint = all.get(*at).map_or("", |row| row.hint());
            painter.text(pos2(panel.center().x, panel.max.y - foot * 0.5), Align2::CENTER_CENTER, hint, FontId::proportional((15.0 * s).max(9.0)), pale.gamma_multiply(0.8));
        });
        let mut new_letters = false;
        for (_, delta) in &output.textures_delta.set {
            let ImageData::Font(image) = &delta.image else { continue };
            let bytes = image.pixels.iter().map(|&v| (v.clamp(0.0, 1.0).powf(0.55) * 255.0).round() as u8);
            match delta.pos {
                None => self.letters = (bytes.collect(), image.size),
                Some([x, y]) => {
                    let wide = self.letters.1[0];
                    for (i, byte) in bytes.enumerate() {
                        self.letters.0[(y + i / image.size[0]) * wide + x + i % image.size[0]] = byte;
                    }
                }
            }
            new_letters = true;
        }
        let triangles = self.ctx.tessellate(output.shapes, output.pixels_per_point).into_iter().filter_map(|clipped| {
            let Primitive::Mesh(mesh) = clipped.primitive else { return None };
            let p = pixels_per_point;
            let clip = clipped.clip_rect;
            Some(Triangles {
                clip: [clip.min.x * p, clip.min.y * p, clip.max.x * p, clip.max.y * p],
                vertices: mesh.vertices.iter().map(|v| ([v.pos.x * p, v.pos.y * p], [v.uv.x, v.uv.y], v.color.to_srgba_unmultiplied())).collect(),
                indices: mesh.indices,
            })
        });
        (triangles.collect(), new_letters)
    }
}

/// Was womit geht: auf dem Tablet Finger und Controller, am PC Tastatur, Maus und Controller.
fn controls_page(painter: &egui::Painter, panel: Rect, head: f32, foot: f32, s: f32, [gold, blue, pale]: [Color32; 3]) {
    let pad = ["Controller", t("rechter Stick", "right stick"), "A, RB, RT", "B", t("linker Stick, Steuerkreuz", "left stick, D-pad"), t("LT + linker Stick", "LT + left stick"), "LB", "Start", t("View, X, Y", "View, X, Y"), t("beide Sticks halten", "hold both sticks")];
    let what = ["", t("Zeiger", "Pointer"), t("Wählen (A)", "Choose (A)"), t("Zurück (B)", "Back (B)"), t("Laufen", "Walk"), t("Kippen", "Tilt"), t("Schütteln", "Shake"), "DAS (+)", "−, 1, 2", t("Dieses Menü", "This menu")];
    let columns: Vec<[&str; 10]> = if PHONE {
        vec![what, [t("Finger", "Finger"), t("antippen, ziehen", "tap, drag"), t("antippen, halten", "tap, hold"), "B", t("Pfeil am Rand halten", "hold an arrow"), t("Tilt halten, ziehen", "hold Tilt, drag"), "Shake", t("Symbol unten rechts", "symbol, lower right"), t("− 1 2 Kreuz (Rätsel)", "− 1 2 cross (puzzles)"), t("Knopf oben links", "button, top left")], pad]
    } else {
        vec![
            what,
            [t("Tastatur", "Keyboard"), t("Pfeiltasten", "arrow keys"), t("Leertaste, Enter, E", "Space, Enter, E"), t("Esc, Rücktaste", "Esc, Backspace"), "W A S D", t("Strg + W A S D", "Ctrl + W A S D"), "F", "Tab", "Q, 1, 2", "F2"],
            [t("Maus", "Mouse"), t("bewegen", "move"), t("links", "left"), t("rechts", "right"), t("Pfeil am Rand halten", "hold an arrow"), t("Mitte halten, ziehen", "hold middle, drag"), t("Mitte + rechts", "middle + right"), t("Symbol unten rechts", "symbol, lower right"), t("Seitentasten: 1, 2", "side buttons: 1, 2"), ""],
            pad,
        ]
    };
    let row = (panel.height() - head - foot) / 10.0;
    let first = 0.2;
    for (c, column) in columns.iter().enumerate() {
        let x = if c == 0 { 0.03 } else { first + (0.98 - first) * (c - 1) as f32 / (columns.len() - 1) as f32 };
        for (i, text) in column.iter().enumerate() {
            let color = if i == 0 { gold } else if c == 0 { pale } else { blue };
            painter.text(panel.min + vec2(panel.width() * x, head + row * (i as f32 + 0.5)), Align2::LEFT_CENTER, *text, FontId::proportional((row * 0.42).min(16.0 * s)), color);
        }
    }
    painter.text(pos2(panel.center().x, panel.max.y - foot * 0.5), Align2::CENTER_CENTER, if PHONE { t("Zurück: antippen (Controller: A, B)", "Back: tap (controller: A, B)") } else { t("Zurück: Enter, Esc oder Klick (Controller: A, B)", "Back: Enter, Esc or a click (controller: A, B)") }, FontId::proportional((15.0 * s).max(9.0)), pale.gamma_multiply(0.8));
}

impl PauseMenu for Menu {
    fn is_open(&self) -> bool {
        self.open
    }

    fn open(&mut self, open: bool) {
        self.open = open;
        self.help = false;
        self.clicks.clear();
        self.hold = Hold::default();
        // Was beim Öffnen gehalten wird, ist noch keine Wahl.
        self.last = wii_input::Nav { up: true, down: true, left: true, right: true, accept: true, back: true, ..Default::default() };
    }

    fn pointer(&mut self, pointer: Pointer) {
        if let Pointer::Button { at, button: PointerButton::Primary, down: true } = pointer {
            self.clicks.push(pos2(at[0], at[1]));
        }
    }

    fn update(&mut self, input: Input) -> Update {
        let before = self.options.clone();
        let mut last = std::mem::replace(&mut self.last, input.nav);
        let four = |nav: &wii_input::Nav| [nav.up, nav.down, nav.left, nav.right];
        let [up, down, left, right] = self.hold.again(four(&input.nav), four(&last), Instant::now());
        // Gehalten hält die Wahl am Ende an, und nur Werte in Prozent laufen weiter.
        let count = rows().count();
        let slides = rows().nth(self.at).is_some_and(|row| row.value(&self.options).ends_with('%'));
        last.up &= !(up && self.at > 0);
        last.down &= !(down && self.at + 1 < count);
        last.left &= !(left && slides);
        last.right &= !(right && slides);
        let nav = input.nav;
        let all: Vec<Row> = rows().collect();
        let mut quit = false;
        if self.help {
            // Bestätigen, Zurück und jeder Klick führen zurück zu den Zeilen.
            let away = !std::mem::take(&mut self.clicks).is_empty() || nav.accept && !last.accept || nav.back && !last.back;
            self.help = !away;
            let (triangles, new_letters) = self.draw(input.size, input.pixels_per_point);
            return Update { triangles, picture: new_letters.then(|| self.letters.clone()), ..Update::default() };
        }
        if nav.up && !last.up {
            self.at = (self.at + all.len() - 1) % all.len();
        }
        if nav.down && !last.down {
            self.at = (self.at + 1) % all.len();
        }
        for (now, was, up, chosen) in [(nav.left, last.left, false, false), (nav.right, last.right, true, false), (nav.accept, last.accept, true, true)] {
            if now && !was {
                quit |= self.act(all[self.at], up, chosen);
            }
        }
        if nav.back && !last.back {
            self.open = false;
        }
        for click in std::mem::take(&mut self.clicks) {
            let Some(i) = self.places.iter().position(|place| place.contains(click)) else { continue };
            self.at = i;
            // Rechts der Wert: links davon kleiner, sonst größer. Zeilen ohne Wert gelten ganz.
            let place = self.places[i];
            let up = click.x >= place.max.x - (place.width() + 20.0) * 0.19;
            quit |= self.act(all[i], up, true);
        }
        let mut update = Update { quit, ..Update::default() };
        if self.options != before {
            self.options.apply(self.mute);
            self.options.save(&self.data);
            let (was, now) = (before.settings(), self.options.settings());
            update.changed = Some(Box::new((was, now)));
            update.cover = (!self.hidden && self.options.full_screen != before.full_screen).then_some(self.options.full_screen);
        }
        if !self.open {
            return update;
        }
        let (triangles, new_letters) = self.draw(input.size, input.pixels_per_point);
        update.triangles = triangles;
        update.picture = new_letters.then(|| self.letters.clone());
        update
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn down_held_goes_to_the_last_row_and_stays_there() {
        let mut menu = Menu::new(std::env::temp_dir().join("fd-gehalten"), Options::default(), true, true);
        menu.open(true);
        let mut hold = |menu: &mut Menu, down: bool, time: u64| {
            let end = Instant::now() + Duration::from_millis(time);
            while Instant::now() < end {
                let nav = wii_input::Nav { down, ..Default::default() };
                menu.update(Input { nav, pad: true, size: [1280.0, 720.0], pixels_per_point: 1.0 });
                std::thread::sleep(Duration::from_millis(8));
            }
        };
        hold(&mut menu, false, 20);
        hold(&mut menu, true, 200);
        assert_eq!(menu.at, 1);
        hold(&mut menu, true, 400 + 90 * rows().count() as u64);
        assert_eq!(menu.at, rows().count() - 1);
    }

    #[test]
    fn a_held_direction_goes_on_after_a_moment() {
        let (mut hold, start) = (Hold::default(), Instant::now());
        let (down, none) = ([false, true, false, false], [false; 4]);
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(hold.again(down, none, at(0)), none);
        assert_eq!(hold.again(down, down, at(390)), none);
        assert_eq!(hold.again(down, down, at(400)), down);
        assert_eq!(hold.again(down, down, at(450)), none);
        assert_eq!(hold.again(down, down, at(470)), down);
        // Was schon beim Öffnen gehalten war, gilt nicht.
        assert_eq!(Hold::default().again(down, down, at(9000)), none);
    }

    #[test]
    fn values_stop_at_their_ends_and_every_row_can_be_drawn() {
        let mut o = Options::default();
        for _ in 0..20 {
            Row::Volume.change(&mut o, false);
            Row::Lines.change(&mut o, true);
        }
        assert_eq!((o.volume, o.lines), (0, 2160));
        let mut menu = Menu::new(std::env::temp_dir(), o, true, true);
        menu.open(true);
        let (triangles, letters) = menu.draw([1920.0, 1080.0], 2.0);
        assert!(letters && !triangles.is_empty() && menu.places.len() == rows().count());
        // Nichts wird abgeschnitten, und nichts liegt daneben.
        let (triangles, _) = menu.draw([1920.0, 1200.0], 1.5);
        for part in &triangles {
            assert!(part.clip[2] >= 1919.0 && part.clip[3] >= 1199.0, "{:?}", part.clip);
            assert!(part.vertices.iter().all(|(at, ..)| at[0] <= 1922.0 && at[1] <= 1202.0));
        }
    }
}
