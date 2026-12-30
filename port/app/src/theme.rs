//! Was das Startfenster dieses Ports ausmacht. Bild und Schriften liegen in `app/start`.

pub const NAME: &str = "Another Code: R";
pub const TITLE: &[&str] = &["Another", "Code: R"];
pub const TITLE_TOP: f32 = 44.0;
pub const TITLE_STEP: f32 = 82.0;
pub const TITLE_SIZE: f32 = 82.0;
/// Die Überschrift der Einstellungen und der Steuerung.
pub const HEAD_SIZE: f32 = 50.0;
pub const TITLE_FACE: &str = "Start Titel";
pub const TITLE_FONT: &[u8] = include_bytes!("../start/titel.ttf");
pub const PICTURE: &[u8] = include_bytes!("../start/hintergrund.jpg");
pub const ACCENT: u32 = 0xff5f_7d12;
/// Liegt unter den Einstellungen und der Steuerung über dem Bild.
pub const DARK: u32 = 0xd816_3440;
/// So viel Platz braucht die Einrichtung.
pub const GIGABYTES: u32 = 7;

/// Wozu, Tastatur und Maus, Gamepad: je deutsch und englisch.
pub const CONTROLS: &[[&str; 6]] = &[
    ["Zeiger", "Pointer", "Maus, Pfeiltasten", "mouse, arrow keys", "rechter Stick", "right stick"],
    ["Wählen (A)", "Choose (A)", "linke Maustaste, Enter, E", "left button, Enter, E", "A, RB, RT", "A, RB, RT"],
    ["Zurück (B)", "Back (B)", "rechte Maustaste, Escape", "right button, Escape", "B", "B"],
    ["Gehen", "Walk", "W, A, S, D, Pfeile am Bildrand", "W, A, S, D, arrows at the edge", "linker Stick, Steuerkreuz", "left stick, D-pad"],
    ["Neigen", "Tilt", "Strg + W, A, S, D", "Ctrl + W, A, S, D", "LT + linker Stick", "LT + left stick"],
    ["Schütteln", "Shake", "F", "F", "LB", "LB"],
    ["DAS (+)", "DAS (+)", "Tab", "Tab", "Menü", "Menu"],
    ["Minus (−)", "Minus (−)", "Q", "Q", "Ansicht", "View"],
    ["1 und 2", "1 and 2", "1, 2", "1, 2", "X, Y", "X, Y"],
    ["Menü des Ports", "The port's menu", "F2", "F2", "beide Sticks 1 s drücken", "both sticks held for 1 s"],
];
