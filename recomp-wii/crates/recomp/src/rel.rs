//! REL modules: the code a game built with the SDK's `OSLink` loads into its heap as it runs, translated ahead of time
//! together with the executable. As for RSO modules ([`crate::module`]), each is linked here at an address of its own
//! where the guest has no memory, and an instruction whose 16-bit immediate depends on where a module really lies reads
//! it from the loaded module. An address in the executable is known, and is put in place here.
//!
//! A module is known by the number in its header, not by a name: [`Linked::name`] is that number in decimal.

use crate::module::{Linked, VIRTUAL_BASE, VIRTUAL_END};
use std::collections::{BTreeSet, HashMap};
use wii_dol::{Dol, SectionKind};

const ADDR32: u8 = 1;
const ADDR16_LO: u8 = 4;
const ADDR16_HI: u8 = 5;
const ADDR16_HA: u8 = 6;
const REL24: u8 = 10;
/// Only moves on; starts on another section; ends the list.
const NOP: u8 = 201;
const SECTION: u8 = 202;
const END: u8 = 203;

type Result<T> = std::result::Result<T, String>;

struct Rel<'a> {
    data: &'a [u8],
    id: u32,
    base: u32,
    bss: u32,
    /// Offset, size and whether it is code; offset 0 for the one with no contents.
    sections: Vec<(u32, u32, bool)>,
}

fn u32_at(data: &[u8], offset: u32) -> Result<u32> {
    let bytes = data.get(offset as usize..offset as usize + 4).ok_or_else(|| format!("cut off at {offset:#x}"))?;
    Ok(u32::from_be_bytes(bytes.try_into().unwrap()))
}

impl<'a> Rel<'a> {
    fn new(data: &'a [u8], base: u32) -> Result<Rel<'a>> {
        let table = u32_at(data, 0x10)?;
        let mut sections = Vec::new();
        for i in 0..u32_at(data, 0x0C)? {
            let (offset, size) = (u32_at(data, table + 8 * i)?, u32_at(data, table + 8 * i + 4)?);
            if offset > 1 && (offset & !1) as usize + size as usize > data.len() {
                return Err(format!("section {i} is past the end"));
            }
            sections.push((offset & !1, size, offset & 1 != 0));
        }
        Ok(Rel { data, id: u32_at(data, 0)?, base, bss: (base + data.len() as u32 + 31) & !31, sections })
    }

    fn address(&self, section: u32) -> Result<u32> {
        match self.sections.get(section as usize) {
            Some(&(0, size, _)) if size != 0 => Ok(self.bss),
            Some(&(offset, _, _)) if offset != 0 => Ok(self.base + offset),
            _ => Err(format!("module {} has no section {section}", self.id)),
        }
    }

    /// Where its contents end: what lies behind (relocations) may be given back to the heap once it is linked.
    fn size(&self) -> u32 {
        self.sections.iter().map(|s| s.0 + if s.0 != 0 { s.1 } else { 0 }).max().unwrap_or(0)
    }
}

/// Links `modules` (the files' contents, no two of the same number) and adds their sections to `dol`. Also returns the
/// functions of the executable that only modules may know: the analysis is to be told of them.
pub fn link(dol: &mut Dol, modules: &[Vec<u8>]) -> Result<(Vec<Linked>, Vec<u32>)> {
    let mut rels = Vec::new();
    let mut by_id = HashMap::new();
    let mut base = VIRTUAL_BASE;
    for (i, data) in modules.iter().enumerate() {
        let rel = Rel::new(data, base).map_err(|e| format!("module file {i}: {e}"))?;
        if rel.id == 0 || by_id.insert(rel.id, i).is_some() {
            return Err(format!("module file {i}: its number, {}, is taken", rel.id));
        }
        base = (rel.bss + u32_at(data, 0x20)? + 0xFFF) & !0xFFF;
        if base > VIRTUAL_END {
            return Err(format!("the modules do not fit below {VIRTUAL_END:#x}"));
        }
        rels.push(rel);
    }
    let code: Vec<(u32, u32)> = dol.text_sections().map(|s| (s.address, s.address + s.size)).collect();
    let mut wanted = BTreeSet::new();
    let mut linked = Vec::new();
    for rel in &rels {
        linked.push(link_one(dol, &code, &rels, &by_id, rel, &mut wanted).map_err(|e| format!("module {}: {e}", rel.id))?);
    }
    Ok((linked, wanted.into_iter().collect()))
}

fn link_one(dol: &mut Dol, code: &[(u32, u32)], rels: &[Rel], by_id: &HashMap<u32, usize>, rel: &Rel, wanted: &mut BTreeSet<u32>) -> Result<Linked> {
    let mut data = rel.data.to_vec();
    let mut immediates = BTreeSet::new();
    let mut entries = BTreeSet::new();
    let in_code = |at: u32| at & 3 == 0 && code.iter().any(|&(start, end)| (start..end).contains(&at));
    let (imports, length) = (u32_at(rel.data, 0x28)?, u32_at(rel.data, 0x2C)?);
    for import in 0..length / 8 {
        let (id, mut list) = (u32_at(rel.data, imports + 8 * import)?, u32_at(rel.data, imports + 8 * import + 4)?);
        // Number 0 is the executable, whose addresses are given as they are.
        let from = match id {
            0 => None,
            _ => Some(&rels[*by_id.get(&id).ok_or_else(|| format!("needs module {id}, which is not there"))?]),
        };
        let (mut at, mut is_code) = (0u32, false);
        loop {
            let (word, addend) = (u32_at(rel.data, list)?, u32_at(rel.data, list + 4)?);
            list += 8;
            let (kind, section) = ((word >> 8) as u8, word & 0xFF);
            match kind {
                END => break,
                SECTION => {
                    let to = rel.sections.get(section as usize).ok_or("relocates a section that is not there")?;
                    (at, is_code) = (to.0, to.2);
                    continue;
                }
                _ => at += word >> 16,
            }
            if kind == NOP {
                continue;
            }
            let value = match from {
                None => addend,
                Some(module) => module.address(section)?.wrapping_add(addend),
            };
            let place = at as usize;
            if place + if matches!(kind, ADDR32 | REL24) { 4 } else { 2 } > data.len() {
                return Err(format!("relocates {at:#x}, past the end"));
            }
            let mut half = |v: u32| data[place..place + 2].copy_from_slice(&(v as u16).to_be_bytes());
            match kind {
                ADDR32 => data[place..place + 4].copy_from_slice(&value.to_be_bytes()),
                ADDR16_LO => half(value),
                ADDR16_HI => half(value >> 16),
                ADDR16_HA => half(value.wrapping_add(0x8000) >> 16),
                REL24 => {
                    let distance = value.wrapping_sub(rel.base + at) as i32;
                    if !(-0x200_0000..0x200_0000).contains(&distance) || distance & 3 != 0 {
                        return Err(format!("a call at {:#x} does not reach {value:#x}", rel.base + at));
                    }
                    let word = u32_at(rel.data, at)? & 0xFC00_0003 | distance as u32 & 0x03FF_FFFC;
                    data[place..place + 4].copy_from_slice(&word.to_be_bytes());
                }
                _ => return Err(format!("relocation type {kind} is not known")),
            }
            match (from, kind) {
                (None, REL24) if !in_code(value) => return Err(format!("calls {value:#x}, which is no code: it belongs to another executable")),
                (None, REL24 | ADDR32 | ADDR16_LO) if in_code(value) => {
                    wanted.insert(value);
                }
                (Some(module), REL24 | ADDR16_LO) if module.sections[section as usize].2 && value & 3 == 0 => {
                    entries.insert(value);
                }
                _ => {}
            }
            if is_code && from.is_some() && matches!(kind, ADDR16_LO | ADDR16_HI | ADDR16_HA) {
                immediates.insert(rel.base + at - 2);
            }
        }
    }
    // Prolog, epilog and unresolved.
    for i in 0..3 {
        let section = rel.data[0x30 + i as usize] as u32;
        if section != 0 {
            entries.insert(rel.address(section)? + u32_at(rel.data, 0x34 + 4 * i)?);
        }
    }
    for &(offset, size, is_code) in rel.sections.iter().filter(|s| s.0 != 0 && s.1 != 0) {
        let kind = if is_code { SectionKind::Text } else { SectionKind::Data };
        dol.add_section(kind, rel.base + offset, &data[offset as usize..(offset + size) as usize]);
    }
    Ok(Linked { name: rel.id.to_string(), base: rel.base, size: rel.size(), entries: entries.into_iter().collect(), immediates })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(file: &mut [u8], at: usize, words: &[u32]) {
        for (i, word) in words.iter().enumerate() {
            file[at + 4 * i..at + 4 * i + 4].copy_from_slice(&word.to_be_bytes());
        }
    }

    /// An executable of two functions at 0x80004000.
    fn executable() -> Dol {
        let mut dol = vec![0u8; 0x108];
        put(&mut dol, 0x00, &[0x100]);
        put(&mut dol, 0x48, &[0x8000_4000]);
        put(&mut dol, 0x90, &[8]);
        put(&mut dol, 0xE0, &[0x8000_4000]);
        put(&mut dol, 0x100, &[0x4E80_0020, 0x4E80_0020]);
        Dol::parse(dol).unwrap()
    }

    /// A module: section 1 is code at 0x70, section 2 data at 0x90. `calls` is where it calls in the executable.
    fn module(id: u32, calls: u32) -> Vec<u8> {
        let mut rel = vec![0u8; 0x140];
        put(&mut rel, 0x00, &[id, 0, 0, 3, 0x50, 0, 0, 3, 0, 0, 0xA0, 16]);
        rel[0x30] = 1;
        put(&mut rel, 0x50, &[0, 0, 0x70 | 1, 0x18, 0x90, 8]);
        // lis r3, data@ha; addi r3, r3, data@l; bl callee; lis r4, executable@ha; blr
        put(&mut rel, 0x70, &[0x3C60_0000, 0x3863_0000, 0x4800_0001, 0x3C80_0000, 0x4E80_0020]);
        put(&mut rel, 0xA0, &[id, 0xB0, 0, 0xE0]);
        put(&mut rel, 0xB0, &[0xCA01, 0, 0x0002_0602, 4, 0x0004_0402, 4, 0xCA02, 0, 0x0000_0101, 0, 0xCB00, 0]);
        put(&mut rel, 0xE0, &[0xCA01, 0, 0x0008_0A00, calls, 0x0006_0600, 0x8000_9000, 0xCB00, 0]);
        rel
    }

    #[test]
    fn a_module_is_linked_with_its_calls_and_its_immediates() {
        let mut dol = executable();
        let (linked, wanted) = link(&mut dol, &[module(7, 0x8000_4004)]).unwrap();
        let base = linked[0].base;
        assert_eq!((linked[0].name.as_str(), linked[0].size, linked[0].entries.as_slice()), ("7", 0x98, &[base + 0x70][..]));
        assert_eq!(linked[0].immediates, BTreeSet::from([base + 0x70, base + 0x74]), "not the one into the executable");
        assert_eq!(wanted, [0x8000_4004]);
        assert!(dol.is_code(base + 0x70) && !dol.is_code(base + 0x90));
        assert_eq!(dol.read_u32(base + 0x90), Some(base + 0x70));
        assert_eq!(dol.read_u32(base + 0x74).unwrap() & 0xFFFF, (base + 0x94) & 0xFFFF);
        assert_eq!(dol.read_u32(base + 0x7C), Some(0x3C80_8001));
        let call = wii_ppc::Ins::new(dol.read_u32(base + 0x78).unwrap(), base + 0x78);
        assert_eq!(call.branch_target(), Some(0x8000_4004));
    }

    #[test]
    fn a_module_of_another_executable_is_refused() {
        assert!(link(&mut executable(), &[module(7, 0x8000_5000)]).unwrap_err().contains("another executable"));
        assert!(link(&mut executable(), &[module(7, 0x8000_4004), module(7, 0x8000_4004)]).unwrap_err().contains("taken"));
    }
}
