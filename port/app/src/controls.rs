//! Macht aus Tastatur, Maus, Pad oder Fingern die Fernbedienung dieses Spiels. Jedes Gerät reicht für sich: Zeiger, Laufen, alle
//! Knöpfe, Kippen und Schütteln. Die einfachen Knöpfe stehen in `keys.rs`, hier alles, was davon abhängt, was das Spiel gerade tut.

use std::f32::consts::PI;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;
use crate::puzzles::{self, Help, Puzzle};
use wii_input::touch::Control;
use wii_input::{Pad, Remote, button};
use wii_settings::{InputBind, Key, MouseButton, PadAxis, PadButton};

/// So weit kippt ein ganz gedrückter Stick oder ein weit gezogener Finger: nach rechts gedreht, nach vorn geneigt.
const FULL: [f32; 2] = [110.0 * PI / 180.0, 90.0 * PI / 180.0];
/// Tasten kippen stetig weiter, so schnell (je Sekunde) und höchstens so weit.
const KEYS_TURN: f32 = 150.0 * PI / 180.0;
/// So schräg für die schrägen Zeichen des RAS: ab 45 Grad gelten sie, über 90 nicht mehr.
const LEANT: f32 = 75.0 * PI / 180.0;
const MOST: [f32; 2] = [170.0 * PI / 180.0, 90.0 * PI / 180.0];
/// Die Maus: eine halbe Bildbreite.
const MOUSE_TURN: f32 = 120.0 * PI / 180.0;
/// So schnell folgt die Fernbedienung Stick und Finger und kehrt losgelassen in die Ruhelage zurück (Anteil je Sekunde).
const FOLLOWS: f32 = 14.0;
/// Anfassen und ziehen: eine halbe Bildbreite dreht so weit.
const GRIP_TURN: f32 = 150.0 * PI / 180.0;
/// Der Stößel im Mörser fällt heraus, wenn er zu weit zur Seite liegt.
const MORTAR_SIDE: f32 = 55.0 * PI / 180.0;
/// So lange bleibt der Würfel auf seiner Seite, wenn der Stick durch die Mitte geht, und so lange sammelt ein Dreiklang seine Knöpfe.
const POSE_KEPT: f32 = 0.8;
const CHORD: f32 = 0.25;
/// So lange darf der zweite Knopf eines Paars auf sich warten lassen (nach dem Loslassen des ersten), und so lange gelten dann beide.
const PAIR: f32 = 1.0;
const PAIR_HELD: f32 = 0.12;
/// Wie lange ein angetipptes Symbol auf die übrigen wartet.
const PICKED: f32 = 6.0;
/// Wo die Symbole auf dem Kästchen von puzzle055 stehen (wie der Zeiger, -1 bis 1), und welcher Knopf jedes ist.
const CASE: [([f32; 2], u32); 9] = [
    ([-0.658, -0.212], button::UP),
    ([-0.586, -0.270], button::RIGHT),
    ([-0.534, -0.202], button::DOWN),
    ([-0.608, -0.134], button::LEFT),
    ([-0.373, -0.197], button::A),
    ([-0.137, -0.290], button::PLUS),
    ([-0.129, -0.080], button::MINUS),
    ([0.068, -0.192], button::ONE),
    ([0.195, -0.197], button::TWO),
];
const TRIGGER: f32 = 0.35;
const STICK: f32 = 0.45;

static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
/// Wann das Spiel zuletzt Pfeile zum Laufen zeigte (Millisekunden seit `START`, 0 nie).
static WALKED: AtomicU64 = AtomicU64::new(0);
/// Wann das RAS zuletzt auf eine Knopffolge wartete (ebenso).
static CODED: AtomicU64 = AtomicU64::new(0);
/// Was es als Nächstes will.
static COMMAND: AtomicU32 = AtomicU32::new(0);
/// Welche Rätsel geladen sind: je Modulnummer ein Bit.
static PUZZLES: AtomicU64 = AtomicU64::new(0);

/// Module, die mit einem Stoß die Fernbedienung entlang arbeiten statt mit Schütteln: Seile sägen (057), 059 und 076.
const THRUSTS: [u32; 3] = [24, 25, 34];
/// puzzle061: Die Fernbedienung muss genau aufrecht stehen und darf dabei nicht rollen.
const UPRIGHT: u32 = 27;

/// Das Spiel zeigt gerade Pfeile, wohin man laufen kann.
pub fn walk_offered() {
    WALKED.store(START.elapsed().as_millis() as u64 + 1, Ordering::Relaxed);
}

/// Das RAS wartet gerade auf eine Knopffolge, und als Nächstes auf `command` (die Nummern der Sprungtabelle 80333d6c).
pub fn ras_offered(command: u32) {
    // `AC_PAD=1`: jeder neue Befehl, und wenn es nach einer Pause wieder wartet.
    if (COMMAND.swap(command, Ordering::Relaxed) != command || !lately(&CODED)) && std::env::var_os("AC_PAD").is_some() {
        eprintln!("[ras] wartet auf {command:x}");
    }
    CODED.store(START.elapsed().as_millis() as u64 + 1, Ordering::Relaxed);
}

/// Zwei Knöpfe zugleich, die das RAS will.
fn ras_pair(command: u32) -> u32 {
    use button::*;
    match command {
        0x16 => ONE | TWO,
        0x17 => A | B,
        0x18 | 0x1E => PLUS | MINUS,
        0x51 => A | TWO,
        0x52 => A | ONE,
        0x53 => PLUS | B,
        0x54 => MINUS | TWO,
        0x55 => B | TWO,
        0x56 => A | MINUS,
        0x57 => UP | PLUS,
        0x58 => B | ONE,
        0x59 => RIGHT | MINUS,
        0x5A => DOWN | TWO,
        _ => 0,
    }
}

/// Ganz herumdrehen: Das Zeichen ist nur eine halbe Umdrehung lang gelb, dann ist es wieder verloren. Ob es das gerade ist.
fn ras_is_full(command: u32, mem: wii_runtime::Mem) -> bool {
    matches!(command, 0x4A | 0x4B | 0x5D | 0x5E) && mem.r8(0x803c_aa32) != 0 && f32::from_bits(mem.r32(0x803c_aaf0)) > 6.0
}

/// Runde Zeichen: ganz herumdrehen, bis das Zeichen gelb ist, dann der Knopf darin.
fn ras_turns(command: u32) -> bool {
    matches!(command, 0x4A | 0x4B | 0x5D | 0x5E)
}

/// Schräge Zeichen: kippen und so halten, dann der Knopf darin. (Weiter gedreht als halb herum gilt es nicht mehr.)
fn ras_leans(command: u32) -> bool {
    matches!(command, 0xC..=0xF | 0x45..=0x47 | 0x49 | 0x5B | 0x5C)
}

fn lately(when: &AtomicU64) -> bool {
    let at = when.load(Ordering::Relaxed);
    at != 0 && (START.elapsed().as_millis() as u64 + 1).saturating_sub(at) < 200
}

fn loaded(modules: &[u32]) -> bool {
    let here = PUZZLES.load(Ordering::Relaxed);
    modules.iter().any(|module| here >> module & 1 != 0)
}

/// Was das Spiel gerade von den Bewegungen will.
#[derive(Clone, Copy, Default)]
struct Wants {
    walking: bool,
    /// Drehen ohne Anschlag: Ein Stick dreht stetig weiter, solange er zur Seite gedrückt ist.
    rolls: bool,
    upright: bool,
    thrusts: bool,
    help: Help,
    /// Wie schnell der Zeiger höchstens geht, während A gehalten wird.
    slow: Option<f32>,
    /// Der Stößel steckt im Mörser.
    pounding: bool,
    /// Zwei Knöpfe, die das RAS zugleich will: Einer nach dem anderen genügt.
    pair: u32,
    /// Weit genug gedreht: Sie bleibt liegen, bis der Knopf kommt.
    turned: bool,
}

impl Wants {
    fn now(puzzle: Option<Puzzle>) -> Wants {
        let (mut help, slow) = puzzle.map(puzzles::help).unwrap_or_default();
        let command = if lately(&CODED) { COMMAND.load(Ordering::Relaxed) } else { 0 };
        if ras_turns(command) {
            help = Help::Steady;
        } else if ras_leans(command) {
            help = Help::Lean;
        }
        let turns = puzzle.is_some_and(|puzzle| matches!(puzzle.id, 4 | 27));
        Wants {
            walking: lately(&WALKED),
            rolls: lately(&CODED) && !ras_leans(command) || turns,
            upright: loaded(&[UPRIGHT]),
            thrusts: loaded(&THRUSTS),
            help,
            slow,
            pounding: puzzle.is_some_and(|puzzle| puzzle.state == 0xB),
            pair: ras_pair(command),
            turned: false,
        }
    }

    /// Der linke Stick kippt, ohne dass man LT hält: Zu zeigen gibt es dabei nichts.
    fn stick_tilts(&self) -> bool {
        matches!(self.help, Help::Steady | Help::Lean | Help::Upright | Help::Poses) || self.help == Help::Mortar && self.pounding
    }
}

/// Ein Modul kam oder ging. Alle außer Karte (1) und Titel (40) sind Rätsel: Nur dort braucht man 1, 2, +, −, Kippen und
/// Schütteln, also zeigt der Touchscreen sie nur dort (und am RAS, siehe `read`).
pub fn module(number: u32, here: bool) {
    if !(2..40).contains(&number) {
        return;
    }
    if here {
        PUZZLES.fetch_or(1 << number, Ordering::Relaxed);
    } else {
        PUZZLES.fetch_and(!(1 << number), Ordering::Relaxed);
    }
}

/// Einmal beim Start.
pub fn set_up() {
    LazyStart::touch();
    wii_input::set_keys_point(true);
    wii_input::touch::set_pointing(true);
}

struct LazyStart;
impl LazyStart {
    fn touch() {
        std::sync::LazyLock::force(&START);
    }
}

#[derive(Default)]
struct Hands {
    /// Wie die Fernbedienung gerade gehalten wird: nach rechts gedreht, nach vorn geneigt.
    tilt: [f32; 2],
    /// Als die mittlere Maustaste gedrückt wurde: wo der Zeiger stand, wo die Maus, und wie gekippt es da war.
    grabbed: Option<Grab>,
    /// Die rechte Maustaste schüttelte zuletzt und ist noch unten: Sie ist jetzt kein B.
    shook: bool,
    /// Wo der Zeiger stand, als A gedrückt wurde, solange es gedrückt ist.
    held_from: Option<[f32; 2]>,
    /// Der gebremste Zeiger, und wohin er noch unterwegs ist, wenn A schon losgelassen ist.
    slowed: Option<[f32; 2]>,
    /// Auf welcher Seite der Würfel liegt, und wie lange schon ohne Stick.
    pose: ([f32; 2], f32),
    /// Welche Symbole des Kästchens angetippt sind, und wie lange das letzte her ist.
    picked: (u32, f32),
    /// Die gesammelten Knöpfe eines Dreiklangs, und seit wann.
    chord: Option<(u32, f32)>,
    pair: Pair,
}

/// Ein Tastenpaar des RAS: Das Spiel nimmt es nur, wenn beide fast im selben Bild kommen, sonst sagt es ERROR.
#[derive(Default)]
struct Pair {
    /// Was davon schon gedrückt wurde, und wie lange nichts mehr davon gehalten wird.
    seen: u32,
    idle: f32,
    /// Was gerade als gemeinsam gedrückt gemeldet wird, und wie lange noch.
    both: (u32, f32),
    /// Danach noch gehalten: gilt nicht als neuer Druck.
    spent: u32,
}

#[derive(Clone, Copy)]
struct Grab {
    pointer: Option<[f32; 2]>,
    mouse: [f32; 2],
    tilt: [f32; 2],
}

/// Was die Geräte in diesem Augenblick tun, außer dem, was die Basis schon übersetzt.
struct Now<'a> {
    held: &'a [InputBind],
    pad: Option<Pad>,
    finger: Option<[f32; 2]>,
    /// Die Maus, auch neben dem Bild.
    mouse: Option<[f32; 2]>,
    wants: Wants,
    dt: f32,
}

impl Now<'_> {
    fn key(&self, key: Key) -> bool {
        self.held.contains(&InputBind::Key(key))
    }

    fn mouse(&self, button: MouseButton) -> bool {
        self.held.contains(&InputBind::Mouse(button))
    }

    fn tilts_by_keys(&self) -> bool {
        self.key(Key::ControlLeft) || self.key(Key::ControlRight)
    }

    fn tilts_by_pad(&self) -> bool {
        self.pad.is_some_and(|pad| pad.axis(PadAxis::LeftZ) > TRIGGER || pad.button(PadButton::LeftTrigger2))
    }

    fn left_stick(&self) -> [f32; 2] {
        self.pad.map_or([0.0; 2], |pad| pad.stick(true))
    }

    /// Wohin der linke Stick den Zeiger schiebt: überall, wo es nichts zu laufen gibt.
    fn lent(&self) -> [f32; 2] {
        if self.wants.walking || self.wants.stick_tilts() || self.tilts_by_pad() { [0.0; 2] } else { self.left_stick() }
    }
}

const WAYS: u32 = button::UP | button::DOWN | button::LEFT | button::RIGHT;

fn ways([x, y]: [f32; 2]) -> u32 {
    match (x.abs() > y.abs(), x.abs().max(y.abs()) > STICK) {
        (_, false) => 0,
        (true, _) => if x > 0.0 { button::RIGHT } else { button::LEFT },
        (false, _) => if y > 0.0 { button::UP } else { button::DOWN },
    }
}

impl Hands {
    fn play(&mut self, now: &Now, mut remote: Remote) -> Remote {
        let pressed = |any: bool, button: u32| if any { button } else { 0 };
        let pad = now.pad.unwrap_or_default();
        remote.buttons |= pressed(now.key(Key::Enter) || now.key(Key::NumpadEnter) || now.key(Key::KeyE), button::A);
        remote.buttons |= pressed(pad.axis(PadAxis::RightZ) > TRIGGER || pad.button(PadButton::RightTrigger2), button::A);
        remote.buttons |= pressed(now.key(Key::Escape), button::B);

        let side = |more: Key, less: Key| now.key(more) as i8 as f32 - now.key(less) as i8 as f32;
        let letters = [side(Key::KeyD, Key::KeyA), side(Key::KeyW, Key::KeyS)];
        let stick = now.left_stick();
        let follow = |from: f32, to: f32| from + (to - from) * (FOLLOWS * now.dt).min(1.0);
        let grab = if now.mouse(MouseButton::Middle) { self.grabbed.or(now.mouse.map(|mouse| Grab { pointer: remote.pointer, mouse, tilt: self.tilt })) } else { None };
        self.grabbed = grab;
        self.shook = now.mouse(MouseButton::Right) && (self.shook || now.mouse(MouseButton::Middle));
        if self.shook && !now.key(Key::Escape) && !now.key(Key::Backspace) && !pad.button(PadButton::East) {
            remote.buttons &= !button::B;
        }
        // (So weit, wie es an einem Stück geht; beim Drehen ohne Anschlag gibt es das nur nach vorn und hinten.)
        let most = if now.wants.rolls { [f32::INFINITY, MOST[1]] } else { MOST };
        let presses = remote.buttons & button::A != 0;
        let pressed_now = presses && self.held_from.is_none();
        self.held_from = if presses { self.held_from.or(remote.pointer).or(Some([0.0; 2])) } else { None };
        let was = self.tilt;
        let explicit = now.tilts_by_pad() || now.finger.is_some() || now.tilts_by_keys() || grab.is_some();
        if self.help(now, &mut remote, explicit, stick) {
            // (Das Rätsel hat seine eigene Bedienung.)
        } else if now.tilts_by_pad() || now.finger.is_some() {
            let to = now.finger.unwrap_or(stick);
            let main = usize::from(to[1].abs() > to[0].abs());
            if now.wants.rolls {
                // Nur eine Richtung auf einmal, sonst kippt sie beim Drehen mit.
                if to[main].abs() > 0.2 {
                    self.tilt[main] = (self.tilt[main] + to[main] * KEYS_TURN * now.dt).clamp(-most[main], most[main]);
                }
            } else {
                for i in 0..2 {
                    let to = match now.wants.upright {
                        true if i != main => 0.0,
                        true if to[i].abs() > 0.85 => to[i].signum(),
                        _ => to[i],
                    };
                    self.tilt[i] = follow(self.tilt[i], to * FULL[i]);
                }
            }
        } else if now.tilts_by_keys() {
            // (Sie gehören jetzt dem Kippen, nicht dem Laufen.)
            remote.buttons &= !WAYS;
            for i in 0..2 {
                self.tilt[i] = (self.tilt[i] + letters[i] * KEYS_TURN * now.dt).clamp(-most[i], most[i]);
            }
        } else if let Some(Grab { pointer, mouse: from, tilt }) = grab {
            if let Some(at) = now.mouse {
                self.tilt = [0, 1].map(|i| (tilt[i] + [at[0] - from[0], from[1] - at[1]][i] * MOUSE_TURN).clamp(-most[i], most[i]));
            }
            remote.pointer = pointer;
            // Mit der rechten Taste dazu: schütteln.
            remote.shake |= self.shook;
        } else {
            // Nach ganzen Drehungen liegt sie wieder, wie sie lag: Zurück geht es zur nächsten Ruhelage, nicht ganz zurück.
            self.tilt[0] = (self.tilt[0] + PI).rem_euclid(2.0 * PI) - PI;
            self.tilt = self.tilt.map(|v| if v.abs() < 0.01 { 0.0 } else { follow(v, 0.0) });
            if now.wants.walking {
                remote.buttons |= ways(stick);
            }
        }
        if now.wants.turned {
            self.tilt = [0.0; 2];
        }
        if now.wants.help == Help::Lean {
            // Das RAS zählt nur, was stetig aus der Ruhe kommt, und nichts über 90 Grad.
            let step = KEYS_TURN * now.dt;
            self.tilt = [0, 1].map(|i| (was[i] + (self.tilt[i].clamp(-LEANT, LEANT) - was[i]).clamp(-step, step)).clamp(-LEANT, LEANT));
        }
        remote.lean = (self.tilt != [0.0; 2]).then_some(self.tilt);
        remote.thrust = now.wants.thrusts;
        remote.shake |= now.wants.help == Help::Knock && pressed_now || now.wants.help == Help::Rub && presses;
        self.slow_down(now, &mut remote, pressed_now);
        self.together(now, &mut remote, pressed_now);
        self.pair.press(now, &mut remote);
        // Wohin geschüttelt wird, sagen dieselben Tasten und derselbe Stick.
        remote.stick = if letters != [0.0; 2] { letters } else { stick };
        remote
    }
}

impl Hands {
    /// Die eigene Bedienung des Rätsels. Gibt zurück, ob sie die Fernbedienung gerade hält.
    fn help(&mut self, now: &Now, remote: &mut Remote, explicit: bool, stick: [f32; 2]) -> bool {
        // Wie weit bei gedrücktem A gezogen wurde, nach rechts.
        let drawn = self.held_from.zip(remote.pointer).map_or(0.0, |(from, at)| at[0] - from[0]);
        let near = |from: f32, to: f32| from + (to - from) * (FOLLOWS * now.dt).min(1.0);
        match now.wants.help {
            Help::Grip if !explicit && self.held_from.is_some() => {
                self.tilt = [(drawn * GRIP_TURN).clamp(-MOST[0], MOST[0]), 0.0];
                true
            }
            // Losgelassen liegt sie gleich wieder gerade: Beim nächsten Anfassen zählt, wie sie dann liegt.
            Help::Grip if !explicit => {
                self.tilt = [0.0; 2];
                true
            }
            Help::Steady if !explicit => {
                let side = if stick[0].abs() > 0.3 { stick[0] } else { (drawn / 0.3).clamp(-1.0, 1.0) };
                if side.abs() > 0.3 {
                    self.tilt = [self.tilt[0] + side * KEYS_TURN * now.dt, 0.0];
                    return true;
                }
                false
            }
            Help::Mortar if !explicit && (self.held_from.is_some() || now.wants.pounding) => {
                let side = if now.wants.pounding && stick[0].abs() > 0.2 { stick[0] } else { (drawn / 0.3).clamp(-1.0, 1.0) };
                self.tilt = [near(self.tilt[0], side * MORTAR_SIDE), near(self.tilt[1], -FULL[1])];
                true
            }
            // Wie mit LT, nur ohne: so weit, wie der Stick gedrückt ist.
            Help::Lean if !explicit && stick[0].hypot(stick[1]) > 0.3 => {
                self.tilt = [near(self.tilt[0], stick[0] * FULL[0]), near(self.tilt[1], stick[1] * FULL[1])];
                true
            }
            // (Auch mit LT oder Tilt: Aufstellen zieht man nach oben, und nach unten geht es genauso.)
            Help::Upright if now.finger.unwrap_or(stick)[1].abs() > 0.4 => {
                self.tilt = [0.0, near(self.tilt[1], -FULL[1])];
                true
            }
            Help::Poses if !now.tilts_by_keys() && !now.mouse(MouseButton::Middle) => {
                let to = now.finger.unwrap_or(stick);
                let main = usize::from(to[1].abs() > to[0].abs());
                let mut pose = [0.0; 2];
                if remote.shake {
                    pose[0] = PI;
                } else if to[main].abs() > 0.5 {
                    pose[main] = PI / 2.0 * to[main].signum();
                }
                remote.shake = false;
                self.pose.1 = if pose == [0.0; 2] { self.pose.1 + now.dt } else { 0.0 };
                if pose != [0.0; 2] || self.pose.1 > POSE_KEPT {
                    self.pose.0 = pose;
                }
                self.tilt = self.pose.0;
                true
            }
            _ => false,
        }
    }

    /// Einige Rätsel zählen, wie lange man zieht. Der Zeiger geht dort bei gedrücktem A höchstens so schnell, wie sie es wollen, und A bleibt
    /// gedrückt, bis er angekommen ist.
    fn slow_down(&mut self, now: &Now, remote: &mut Remote, pressed_now: bool) {
        let (Some(most), Some(to)) = (now.wants.slow, remote.pointer) else {
            self.slowed = None;
            return;
        };
        let presses = remote.buttons & button::A != 0;
        let mut at = match self.slowed {
            Some(at) if !pressed_now => at,
            _ if presses => to,
            _ => return,
        };
        let way = [to[0] - at[0], to[1] - at[1]];
        let far = way[0].hypot(way[1]);
        let step = (most * now.dt).min(far);
        if far > 0.0 {
            at = [0, 1].map(|i| at[i] + way[i] / far * step);
        }
        let there = far - step < 0.01;
        self.slowed = (presses || !there).then_some(at);
        if self.slowed.is_some() {
            remote.pointer = Some(at);
            remote.buttons |= button::A;
        }
    }

    /// Ein Dreiklang: Was kurz nacheinander gedrückt wird, kommt gemeinsam an.
    fn together(&mut self, now: &Now, remote: &mut Remote, pressed_now: bool) {
        if now.wants.help != Help::Chord || remote.buttons == 0 && self.chord.is_none_or(|(_, since)| since > CHORD + 0.2) {
            self.chord = None;
            self.picked.1 += now.dt;
            return;
        }
        // Das Kästchen liegt quer: Was auf dem Bild oben ist, ist an der Fernbedienung rechts. Das Steuerkreuz folgt dem Bild.
        let turned = [(button::UP, button::RIGHT), (button::RIGHT, button::DOWN), (button::DOWN, button::LEFT), (button::LEFT, button::UP)];
        let ways = turned.iter().fold(0, |ways, &(seen, meant)| if remote.buttons & seen != 0 { ways | meant } else { ways });
        remote.buttons = remote.buttons & !WAYS | ways;
        // Oder man tippt die Symbole nacheinander an: Beim dritten kommen alle drei gemeinsam an.
        let symbol = remote.pointer.filter(|_| remote.buttons & button::A != 0).and_then(|at| {
            CASE.iter().find(|(place, _)| ((at[0] - place[0]) / 0.05).abs().max((at[1] - place[1]) / 0.07).abs() <= 1.0).map(|&(_, button)| button)
        });
        self.picked.1 += now.dt;
        if self.picked.1 > PICKED {
            self.picked.0 = 0;
        }
        if let Some(symbol) = symbol {
            // (Das A darauf ist nur der Tipp, solange es gehalten wird.)
            remote.buttons &= !button::A;
            if pressed_now {
                self.picked = (self.picked.0 | symbol, 0.0);
            }
            if self.picked.0.count_ones() == 3 {
                self.chord = Some((std::mem::take(&mut self.picked.0), CHORD));
            }
        }
        if remote.buttons == 0 && self.chord.is_none_or(|(_, since)| since > CHORD + 0.2) {
            self.chord = None;
            return;
        }
        let (all, since) = self.chord.unwrap_or_default();
        let all = if since <= CHORD { all | remote.buttons } else { all };
        self.chord = Some((all, since + now.dt));
        remote.buttons = if since > CHORD { all } else { 0 };
    }
}

impl Pair {
    fn press(&mut self, now: &Now, remote: &mut Remote) {
        let pair = now.wants.pair;
        self.spent &= remote.buttons;
        if self.both.1 > 0.0 {
            self.both.1 -= now.dt;
            self.spent |= remote.buttons & self.both.0;
            remote.buttons |= self.both.0;
            return;
        }
        remote.buttons &= !self.spent;
        let held = remote.buttons & pair;
        self.idle = if held == 0 { self.idle + now.dt } else { 0.0 };
        self.seen = if self.idle > PAIR { 0 } else { self.seen & pair | held };
        remote.buttons &= !pair;
        if pair != 0 && self.seen == pair {
            self.both = (pair, PAIR_HELD);
            self.spent |= held;
            self.seen = 0;
            remote.buttons |= pair;
        }
    }
}

static HANDS: Mutex<(Hands, Option<Instant>)> = Mutex::new((Hands { tilt: [0.0; 2], grabbed: None, shook: false, held_from: None, slowed: None, pose: ([0.0; 2], 0.0), picked: (0, 0.0), chord: None, pair: Pair { seen: 0, idle: 0.0, both: (0, 0.0), spent: 0 } }, None));

/// Welches Rätsel zuletzt lief, 0 für keins.
static HINT: AtomicU32 = AtomicU32::new(0);

/// Ein Satz zum laufenden Rätsel, auf Deutsch und Englisch.
pub fn hint() -> Option<(&'static str, &'static str)> {
    puzzles::hint(Puzzle { id: HINT.load(Ordering::Relaxed), ..Puzzle::default() })
}

/// Die Fernbedienung, wie sie jetzt gehalten wird. Einmal je Lesen des Spiels.
pub fn read(mem: wii_runtime::Mem) -> Remote {
    let puzzle = puzzles::now(mem);
    HINT.store(if lately(&CODED) { puzzles::RAS } else { puzzle.map_or(0, |puzzle| puzzle.id) }, Ordering::Relaxed);
    // Was im Menü des Ports gedrückt wird, gehört dem Menü, auch noch beim Loslassen.
    let menu = wii_input::is_menu_open();
    let (held, pad) = if menu { Default::default() } else { (wii_input::held(), wii_input::pad()) };
    // `AC_PAD=1`: was vom Pad ankommt, bei jeder Änderung.
    static SAID: Mutex<String> = Mutex::new(String::new());
    static SAYS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("AC_PAD").is_some());
    if *SAYS {
        let now = format!("{:?} Menü {menu}", wii_input::pad());
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if *said != now {
            eprintln!("[pad] {now}");
            *said = now;
        }
    }
    let mut wants = Wants::now(puzzle);
    wants.turned = lately(&CODED) && ras_is_full(COMMAND.load(Ordering::Relaxed), mem);
    wii_input::touch::set_on_lift(puzzles::presses_on_lift(puzzle));
    wii_input::touch::set_diagonals(wants.help == Help::Chord);
    let ras = lately(&CODED);
    static RAS_WAS: AtomicU32 = AtomicU32::new(0);
    if RAS_WAS.swap(ras as u32, Ordering::Relaxed) != ras as u32 && *SAYS {
        eprintln!("[ras] Tasten {ras}");
    }
    let show = if ras { puzzles::Buttons { numbers: true, tilt: true, shake: false, cross: true } } else { puzzle.map(puzzles::buttons).unwrap_or_default() };
    let without: Vec<_> = [(show.numbers, Control::One), (show.numbers, Control::Two), (show.tilt, Control::Tilt), (show.shake, Control::Spin)].into_iter().filter(|(shown, _)| !shown).map(|(_, control)| control).collect();
    wii_input::touch::set_without(&without);
    wii_input::touch::set_all_of_it(show != puzzles::Buttons::default(), show.cross);
    let mut hands = HANDS.lock().unwrap_or_else(|e| e.into_inner());
    let dt = hands.1.replace(Instant::now()).map_or(0.0, |at| at.elapsed().as_secs_f32().min(0.1));
    let now = Now { held: &held, pad, finger: if menu { None } else { wii_input::touch_tilt() }, mouse: wii_input::mouse_at(), wants, dt };
    wii_input::push_pointer(now.lent());
    let remote = wii_input::sample();
    hands.0.play(&now, remote)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now<'a>(held: &'a [InputBind], pad: Pad, walking: bool) -> Now<'a> {
        Now { held, pad: Some(pad), finger: None, mouse: None, wants: Wants { walking, ..Wants::default() }, dt: 0.1 }
    }

    #[test]
    fn the_left_stick_walks_where_one_can_and_points_elsewhere() {
        let mut pad = Pad::default();
        pad.set_axis(PadAxis::LeftStickX, 1.0);
        let play = |now: Now| (Hands::default().play(&now, Remote::default()).buttons, now.lent());
        assert_eq!(play(now(&[], pad, true)), (button::RIGHT, [0.0, 0.0]));
        assert_eq!(play(now(&[], pad, false)), (0, [1.0, 0.0]));
        // Mit LT kippt er, und nichts sonst.
        pad.set_axis(PadAxis::LeftZ, 1.0);
        assert_eq!(play(now(&[], pad, true)), (0, [0.0, 0.0]));
        let mut hands = Hands::default();
        for _ in 0..9 {
            hands.play(&now(&[], pad, true), Remote::default());
        }
        assert!((hands.tilt[0] - FULL[0]).abs() < 0.01 && hands.tilt[1] == 0.0);
        // Losgelassen kehrt sie zurück, und das Spiel sieht eine ruhende Fernbedienung.
        for _ in 0..9 {
            hands.play(&now(&[], Pad::default(), true), Remote::default());
        }
        assert_eq!(hands.play(&now(&[], Pad::default(), true), Remote::default()).lean, None);
    }

    #[test]
    fn keys_and_mouse_tilt_without_walking_or_pointing() {
        let keys = [InputBind::Key(Key::ControlLeft), InputBind::Key(Key::KeyD)];
        let mut hands = Hands::default();
        let walks = Remote { buttons: button::RIGHT | button::A, ..Remote::default() };
        assert_eq!(hands.play(&now(&keys, Pad::default(), true), walks).buttons, button::A);
        assert!((hands.tilt[0] - KEYS_TURN * 0.1).abs() < 1e-4);
        let middle = [InputBind::Mouse(MouseButton::Middle)];
        let mut hands = Hands::default();
        let at = |x: f32, y: f32| Remote { pointer: Some([x, y]), ..Remote::default() };
        let mouse = |x: f32, y: f32| Now { mouse: Some([x, y]), ..now(&middle, Pad::default(), true) };
        hands.play(&mouse(0.7, 0.2), at(0.2, 0.2));
        // (Der Zeiger springt vom Stick zur Maus: Es zählt nur, wie weit die Maus ging, auch über den Rand.)
        let remote = hands.play(&mouse(1.2, 0.1), at(0.9, 0.1));
        assert_eq!(remote.pointer, Some([0.2, 0.2]), "der Zeiger bleibt stehen");
        assert!((hands.tilt[0] - 0.5 * MOUSE_TURN).abs() < 1e-4 && (hands.tilt[1] - 0.1 * MOUSE_TURN).abs() < 1e-4);
        // Beide Tasten schütteln; geht die mittlere zuerst hoch, ist die rechte noch kein B.
        let right = InputBind::Mouse(MouseButton::Right);
        let b = Remote { buttons: button::B, ..Remote::default() };
        let both = [middle[0], right];
        let shaken = hands.play(&Now { mouse: Some([0.0; 2]), ..now(&both, Pad::default(), false) }, b);
        assert!(shaken.shake && shaken.buttons == 0);
        assert_eq!(hands.play(&now(&[right], Pad::default(), false), b).buttons, 0);
        hands.play(&now(&[], Pad::default(), false), Remote::default());
        assert_eq!(hands.play(&now(&[right], Pad::default(), false), b).buttons, button::B);
    }

    #[test]
    fn a_finger_stands_it_up_whichever_way_it_draws() {
        for up in [0.9, -0.9] {
            let mut hands = Hands::default();
            for _ in 0..40 {
                hands.play(&Now { finger: Some([0.1, up]), wants: Wants { upright: true, help: Help::Upright, ..Wants::default() }, ..now(&[], Pad::default(), false) }, Remote::default());
            }
            assert!(hands.tilt[0] == 0.0 && (hands.tilt[1] + FULL[1]).abs() < 1e-3, "{:?}", hands.tilt);
        }
    }

    #[test]
    fn the_touch_screen_shows_what_the_puzzle_needs() {
        let of = |id, variant| puzzles::buttons(Puzzle { id, variant, ..Puzzle::default() });
        assert_eq!(of(35, 0), puzzles::Buttons::default());
        assert!(of(28, 0).tilt && !of(28, 0).shake);
        assert!(of(55, 0).cross && of(55, 0).numbers);
        // Der Spiegel: einmal zustoßen, einmal die Folge, bei der Kippen nur schadet.
        assert!(of(76, 10).shake && !of(76, 20).tilt && of(76, 20).numbers);
        assert!(puzzles::presses_on_lift(Some(Puzzle { id: 76, variant: 10, ..Puzzle::default() })));
    }

    #[test]
    fn a_slanted_sign_is_leant_to_and_not_turned_past() {
        let mut pad = Pad::default();
        pad.set_axis(PadAxis::LeftStickX, -1.0);
        let wants = Wants { help: Help::Lean, ..Wants::default() };
        let mut hands = Hands::default();
        for _ in 0..60 {
            hands.play(&Now { wants, ..now(&[], pad, false) }, Remote::default());
        }
        assert!((hands.tilt[0] + LEANT).abs() < 1e-3 && hands.tilt[1] == 0.0, "{:?}", hands.tilt);
        // Auch ein Finger, der Tilt ganz hinauszieht, und nie in einem Satz.
        for _ in 0..60 {
            let before = hands.tilt[0];
            hands.play(&Now { wants, finger: Some([1.0, 0.0]), ..now(&[], Pad::default(), false) }, Remote::default());
            assert!((hands.tilt[0] - before).abs() <= KEYS_TURN * 0.1 + 1e-3);
        }
        assert!((hands.tilt[0] - LEANT).abs() < 1e-3, "{:?}", hands.tilt);
        assert!(ras_leans(0x49) && !ras_turns(0x49) && ras_turns(0x5D) && !ras_leans(0x5D));
    }

    #[test]
    fn a_turn_that_is_enough_stays_where_it_is() {
        let mut pad = Pad::default();
        pad.set_axis(PadAxis::LeftStickX, 1.0);
        let mut hands = Hands::default();
        let mut lean = |turned: bool| hands.play(&Now { wants: Wants { rolls: true, help: Help::Steady, turned, ..Wants::default() }, ..now(&[], pad, false) }, Remote::default()).lean;
        assert!(lean(false).is_some());
        assert_eq!([lean(true), lean(true)], [None; 2]);
        assert!(lean(false).is_some());
    }

    #[test]
    fn a_pair_of_buttons_may_come_one_after_the_other() {
        let mut hands = Hands::default();
        let mut read = |buttons: u32, pair: u32| {
            let wants = Wants { pair, ..Wants::default() };
            hands.play(&Now { wants, dt: 0.05, ..now(&[], Pad::default(), false) }, Remote { buttons, ..Remote::default() }).buttons
        };
        let (one, two, both) = (button::ONE, button::TWO, button::ONE | button::TWO);
        assert_eq!([read(one, both), read(0, both), read(0, both)], [0; 3], "der erste allein meldet nichts");
        assert_eq!([read(two, both), read(two, both)], [both; 2]);
        // Noch gehalten, während schon der nächste Befehl dran ist: kein neuer Druck.
        read(two, 0);
        read(two, 0);
        assert_eq!([read(two, 0), read(two, 0)], [0; 2]);
        read(0, 0);
        assert_eq!(read(two, 0), two);
        // Zu lange her, und ein falscher Knopf bleibt ein falscher Knopf.
        read(0, both);
        read(one, both);
        for _ in 0..25 {
            read(0, both);
        }
        assert_eq!(read(two, both), 0);
        assert_eq!(read(button::PLUS, both), button::PLUS);
    }

    #[test]
    fn turning_without_a_stop_and_standing_upright() {
        let mut pad = Pad::default();
        pad.set_axis(PadAxis::LeftZ, 1.0);
        pad.set_axis(PadAxis::LeftStickX, 1.0);
        let mut hands = Hands::default();
        let rolls = Wants { rolls: true, ..Wants::default() };
        for _ in 0..30 {
            hands.play(&Now { wants: rolls, ..now(&[], pad, false) }, Remote::default());
        }
        assert!((hands.tilt[0] - 30.0 * 0.1 * KEYS_TURN).abs() < 1e-3, "450 Grad: {}", hands.tilt[0]);
        // Losgelassen: die kurze Strecke zur nächsten Ruhelage.
        hands.play(&Now { wants: rolls, ..now(&[], Pad::default(), false) }, Remote::default());
        assert!(hands.tilt[0].abs() <= PI / 2.0 + 1e-3);
        // Aufrecht: ein nicht ganz gerade gezogener Stick genügt.
        pad.set_axis(PadAxis::LeftStickX, 0.25);
        pad.set_axis(PadAxis::LeftStickY, -0.93);
        let mut hands = Hands::default();
        for _ in 0..40 {
            hands.play(&Now { wants: Wants { upright: true, ..Wants::default() }, ..now(&[], pad, false) }, Remote::default());
        }
        assert!(hands.tilt[0] == 0.0 && (hands.tilt[1] + FULL[1]).abs() < 1e-3, "{:?}", hands.tilt);
    }
}
