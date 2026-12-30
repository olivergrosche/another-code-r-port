//! Eingriffe ins Spiel. Noch keine: Hier kommen Kamera und 60 Bilder/s hin.

use wii_runtime::{Cpu, GuestFn};

pub const HOOKS: [(&str, GuestFn); 0] = [];

/// Ruft eine Funktion des Spiels auf, gibt ihr Ergebnis zurück und lässt die Register, wie sie waren.
pub fn call(c: &mut Cpu, address: u32, arguments: &[u32]) -> u32 {
    let saved = c.save_registers();
    c.r[3..3 + arguments.len()].copy_from_slice(arguments);
    c.lr = 0;
    c.call_indirect(address);
    let result = c.r[3];
    c.restore_registers(&saved);
    result
}

/// Einmal je Lesen der Fernbedienung, vom Faden des Spiels.
pub fn every_picture(_: &mut Cpu) {}
