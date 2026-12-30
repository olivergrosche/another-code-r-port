//! Die Belegung der Knöpfe für Another Code: R. Was davon abhängt, was das Spiel gerade tut (Laufen, Kippen, der linke Stick als
//! zweiter Zeiger), steht in `controls.rs`, ebenso weitere Tasten für A und B.

use wii_settings::{Action as Act, Bindings, Bound, GamepadBind, InputBind, InputSettings, Key, MouseButton, PadButton, PointerSource, Slot};

pub fn settings() -> InputSettings {
    use InputBind::{Key as K, Mouse as M};
    // Zeiger: Maus, rechter Stick oder Pfeiltasten, je nachdem, was sich zuletzt bewegt hat.
    let mut input = InputSettings {
        pointer_source: PointerSource::Auto,
        motion_pointer: false,
        motion_tilt: false,
        motion_shake: false,
        keyboard: Bindings::unbound(),
        gamepad: Bindings::unbound(),
        ..InputSettings::as_in_the_readme()
    };
    for (action, main, other) in [
        (Act::A, M(MouseButton::Left), Some(K(Key::Space))),
        (Act::B, M(MouseButton::Right), Some(K(Key::Backspace))),
        (Act::Plus, K(Key::Tab), Some(K(Key::NumpadAdd))),
        (Act::Minus, K(Key::KeyQ), Some(K(Key::NumpadSubtract))),
        (Act::One, K(Key::Digit1), Some(M(MouseButton::Extra1))),
        (Act::Two, K(Key::Digit2), Some(M(MouseButton::Extra2))),
        (Act::DpadUp, K(Key::KeyW), None),
        (Act::DpadDown, K(Key::KeyS), None),
        (Act::DpadLeft, K(Key::KeyA), None),
        (Act::DpadRight, K(Key::KeyD), None),
        (Act::Shake, K(Key::KeyF), None),
    ] {
        input.keyboard.set_slot(action, Slot::Main, Some(main));
        input.keyboard.set_slot(action, Slot::Alt, other);
    }
    for (action, main, other) in [
        (Act::A, PadButton::South, Some(PadButton::RightTrigger)),
        (Act::B, PadButton::East, None),
        (Act::Plus, PadButton::Start, None),
        (Act::Minus, PadButton::Select, None),
        (Act::One, PadButton::West, None),
        (Act::Two, PadButton::North, None),
        (Act::DpadUp, PadButton::DPadUp, None),
        (Act::DpadDown, PadButton::DPadDown, None),
        (Act::DpadLeft, PadButton::DPadLeft, None),
        (Act::DpadRight, PadButton::DPadRight, None),
        (Act::Shake, PadButton::LeftTrigger, None),
    ] {
        input.gamepad.set_slot(action, Slot::Main, Some(GamepadBind::Button(main)));
        input.gamepad.set_slot(action, Slot::Alt, other.map(GamepadBind::Button));
    }
    input.fast_forward_key = Bound(None);
    input.fast_forward_button = Bound(None);
    input
}
