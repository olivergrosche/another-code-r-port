//! Was die einzelnen Rätsel von den Bewegungen der Fernbedienung wollen, und womit man es ohne sie tut: Das Naheliegende soll gehen.
//! Anfassen und ziehen dreht, A stößt oder rüttelt, wo A sonst nichts tut. LT und Stick (Touch: Tilt) und Schütteln gehen immer auch.

use wii_runtime::Mem;

/// Welches Rätsel gerade läuft (Nummer wie in `Puzzle_NNN.acrscr`), und wo sein Objekt liegt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Puzzle {
    pub id: u32,
    /// Sein Zustand, seine Fassung und die Felder, von denen seine Hilfe abhängt.
    pub state: u32,
    pub variant: u32,
    pub turning_over: bool,
    pub peeling: bool,
}

const NONE: u32 = 0x64;

/// Das Objekt des Rätsels, solange eins aus einem eigenen Modul läuft.
fn object(mem: Mem) -> Option<u32> {
    let at = mem.r32(0x803d_b124);
    (0x8000_0000..0x9400_0000 - 0x4_0000).contains(&at).then_some(at)
}

pub fn now(mem: Mem) -> Option<Puzzle> {
    let id = mem.r32(0x8054_c478);
    if id == NONE || id == 0 {
        return None;
    }
    let field = |offset: u32| object(mem).map_or(0, |at| mem.r32(at + offset));
    let peel = id == 28;
    Some(Puzzle {
        id,
        state: field(8),
        variant: field(0x13710),
        turning_over: peel && field(0x13848) == 0 && field(0x1384c) == 0,
        peeling: peel && field(0x13848) == 1,
    })
}

/// puzzle071 will, dass man etwas an die Fernbedienung steckt (auf der Wii den Nunchuk). In diesem Zustand steckt es dort von selbst.
pub fn plugged_in(mem: Mem) -> bool {
    now(mem).is_some_and(|puzzle| puzzle.id == 71 && puzzle.variant == 0) && object(mem).is_some_and(|at| mem.r8(at + 0x13851) == 2)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Help {
    #[default]
    None,
    /// Etwas anfassen (A) und zur Seite ziehen dreht es.
    Grip,
    /// Der Stick oder ein gezogener Finger dreht stetig weiter.
    Steady,
    /// Der Stick kippt auch ohne LT, so weit er gedrückt ist.
    Lean,
    /// Der Mörser: Beim Anfassen hält die Fernbedienung von selbst nach oben, der Stick oder ein gezogener Finger wiegt sie.
    Mortar,
    /// Hinstellen: Der Stick stellt sie aufrecht, ob nach oben oder unten gedrückt.
    Upright,
    /// Ein Würfel mit sechs Seiten: Der Stick kippt gleich auf die Seite, mit LB (Shake) auf den Kopf.
    Poses,
    /// A stößt einmal zu.
    Knock,
    /// A rüttelt, solange man es hält.
    Rub,
    /// Mehrere Knöpfe zugleich: Was kurz nacheinander gedrückt wird, kommt gemeinsam an.
    Chord,
}

/// Wie das Rätsel zu bedienen ist, und wie schnell der Zeiger höchstens geht, während A gehalten wird (halbe Bilder je Sekunde): Einige
/// zählen, wie lange man zieht, und lassen los, wenn man zu schnell ist.
pub fn help(puzzle: Puzzle) -> (Help, Option<f32>) {
    match puzzle.id {
        1 | 2 | 37 => (Help::Grip, None),
        // (Der Schlauch schlägt am Hahn an, wenn man ihn hochreißt.)
        25 => (Help::Grip, Some(0.4)),
        // (Der Deckel der Spieluhr fällt zu, wenn man ihn hochreißt.)
        4 => (Help::Grip, Some(0.7)),
        28 if puzzle.turning_over => (Help::Grip, None),
        28 if puzzle.peeling => (Help::None, Some(0.25)),
        27 => (Help::Steady, None),
        11 => (Help::Mortar, None),
        61 => (Help::Upright, None),
        41 => (Help::Poses, None),
        42 | 59 => (Help::Knock, None),
        76 if puzzle.variant == 10 => (Help::Knock, None),
        10 | 57 => (Help::Rub, None),
        55 => (Help::Chord, None),
        35 => (Help::None, Some(0.6)),
        5 => (Help::None, Some(0.3)),
        // (Die Zettel zählen die Bilder, in denen man zieht.)
        81 => (Help::None, Some(0.6)),
        _ => (Help::None, None),
    }
}

/// Bei diesen darf die Trefferkarte nicht von vor zwei Bildern sein: 042 wechselt sie mit seinem Zustand, in 059 bewegt sich das Ziel.
pub fn wants_fresh_hits(mem: Mem) -> bool {
    now(mem).is_some_and(|puzzle| matches!(puzzle.id, 42 | 59))
}

/// Hier zielt man, bevor man drückt: Ein liegender Finger zeigt nur, und A kommt beim Abheben.
pub fn presses_on_lift(puzzle: Option<Puzzle>) -> bool {
    // (076: Der Stab braucht eine Weile bis zum Finger. Sofort zugestoßen, träfe er noch die alte Stelle.)
    puzzle.is_some_and(|puzzle| puzzle.id == 8 || puzzle.id == 76 && puzzle.variant == 10)
}

/// Welche der Tasten, die nur manche Rätsel brauchen, der Touchscreen zeigt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Buttons {
    pub numbers: bool,
    pub tilt: bool,
    pub shake: bool,
    pub cross: bool,
}

/// (Nach dem, was die Module lesen: `tools/eingaben.py`.)
pub fn buttons(puzzle: Puzzle) -> Buttons {
    let (tilt, shake) = (Buttons { tilt: true, ..Buttons::default() }, Buttons { shake: true, ..Buttons::default() });
    match puzzle.id {
        1 | 2 | 4 | 25 | 27 | 28 | 37 | 61 | 73 | 81 => tilt,
        11 | 32 | 41 => Buttons { shake: true, ..tilt },
        10 | 42 | 57 | 59 | 69 => shake,
        76 if puzzle.variant == 10 => shake,
        // (Kippen nähme hier den Strahl vom Spiegel.)
        76 => Buttons { numbers: true, ..Buttons::default() },
        55 => Buttons { numbers: true, cross: true, ..tilt },
        71 => Buttons { numbers: true, cross: true, ..Buttons::default() },
        // Kapitel 1 hat ein Modul für alle, das jeden Knopf liest: Welches davon was braucht, ist nicht untersucht.
        6 | 12 | 14 | 34 | 36 | 50..=52 => Buttons { numbers: true, tilt: true, shake: true, cross: true },
        // Alles andere geht mit dem Finger auf dem Bild.
        _ => Buttons::default(),
    }
}

/// Statt einer Rätselnummer: ein Schloss, das man mit dem RAS öffnet.
pub const RAS: u32 = 200;

/// Ein Satz für die Seite „Steuerung ansehen“.
pub fn hint(puzzle: Puzzle) -> Option<(&'static str, &'static str)> {
    Some(match puzzle.id {
        1 | 4 | 25 | 37 => ("Dieses Rätsel: anfassen (A halten) und zur Seite ziehen dreht. Loslassen, neu anfassen, weiterdrehen.", "This puzzle: hold A on it and drag sideways to turn. Let go, grip again, turn on."),
        2 => ("Dieses Rätsel: eine Lamelle nach unten ziehen, oder den Stab anfassen und zur Seite ziehen.", "This puzzle: pull a slat down, or hold the rod and drag sideways."),
        5 | 35 => ("Dieses Rätsel: A halten und langsam ziehen.", "This puzzle: hold A and drag slowly."),
        10 | 57 | 69 => ("Dieses Rätsel: schütteln und dabei bleiben (LB, F, Shake).", "This puzzle: keep shaking (LB, F, Shake)."),
        11 => ("Dieses Rätsel: Stößel mit A greifen, dann den linken Stick hin und her, auf Touch ziehen.", "This puzzle: grab the pestle with A, then rock the left stick, or drag a finger, from side to side."),
        27 => ("Dieses Rätsel: linken Stick zur Seite halten, auf Touch zur Seite ziehen und halten.", "This puzzle: hold the left stick to one side, or drag a finger sideways and hold."),
        28 => ("Dieses Rätsel: anfassen und zur Seite ziehen wendet den Deckel. Die Karte langsam abziehen.", "This puzzle: hold and drag sideways to turn the cover over. Peel the card off slowly."),
        41 => ("Dieses Rätsel: linker Stick kippt auf eine Seite, mit LB auf den Kopf. Touch: Tilt ziehen, mit Shake auf den Kopf.", "This puzzle: the left stick tips it, with LB it is upside down. Touch: drag Tilt, with Shake upside down."),
        42 | 59 | 76 => ("Dieses Rätsel: zeigen und mit A zustoßen.", "This puzzle: point and press A to thrust."),
        55 => ("Dieses Rätsel: die drei Symbole nacheinander antippen (zeigen und A).", "This puzzle: tap the three symbols one after the other (point and A)."),
        61 => ("Dieses Rätsel: linken Stick nach oben halten, auf Touch Tilt ziehen und halten.", "This puzzle: hold the left stick up, or drag Tilt and hold."),
        81 => ("Dieses Rätsel: umdrehen mit LT und linkem Stick (Touch: Tilt), dann die Zettel herausziehen.", "This puzzle: turn it over with LT and the left stick (touch: Tilt), then pull the papers out."),
        RAS => ("Dieses Schloss: Schräge und runde Zeichen: linken Stick (Touch: Tilt) zur Seite halten, bis das Zeichen gelb ist, dann den Knopf. Zwei übereinander: beide drücken, auch nacheinander.", "This lock: slanted and round signs: hold the left stick (touch: Tilt) sideways until the sign is yellow, then its button. Two on top of each other: press both, one after the other will do."),
        _ => return None,
    })
}
