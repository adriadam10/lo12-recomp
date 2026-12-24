//! RSO modules: the code a game built with the SDK's RSO library loads into its heap as it runs,
//! translated ahead of time together with the executable.
//!
//! Each module is linked here at an address of its own where the guest has no memory (from
//! [`VIRTUAL_BASE`], below the executable and within a `bl`'s reach of all its code), and its
//! sections are added to the executable's. Function discovery, switch tables and direct calls then
//! work as for the executable's own code. Where the game really loads the module is not known, and
//! the generated code does not depend on it:
//!
//! - an instruction whose 16-bit immediate is relocated reads it from the loaded module, which the
//!   SDK's own linker has patched ([`Linked::immediates`]);
//! - a `bl` is a direct call to where it is linked here;
//! - an address of module code that the game computes or reads (a virtual method, a switch's case)
//!   is one of the loaded module, which the runtime turns into the one here (`sb4_runtime::module`).
//!
//! The method and the file's layout are those of wiikit's `rso.py` (MIT, github.com/vs-sr-dev/wiikit,
//! commit a60fb59), ported to Rust.

use sb4_dol::{Dol, SectionKind};
use std::collections::{BTreeSet, HashMap};

/// Where the first module is linked. The executable's code ends at 0x8052c5c0 at the most, 32 MiB
/// (what a `bl` reaches) above 0x7e52c5c0.
const VIRTUAL_BASE: u32 = 0x7E60_0000;
const VIRTUAL_END: u32 = 0x8000_0000;

const ADDR32: u8 = 1;
const ADDR16_LO: u8 = 4;
const ADDR16_HI: u8 = 5;
const ADDR16_HA: u8 = 6;
const REL24: u8 = 10;
/// The section index of a symbol whose value is absolute.
const ABSOLUTE: u32 = 0xFFF1;

type Result<T> = std::result::Result<T, String>;

/// A module as linked for translation.
#[derive(Clone, Debug)]
pub struct Linked {
    /// The name in its header, which tells the runtime which module the game loaded.
    pub name: String,
    pub base: u32,
    /// The size of its file: all its code lies inside.
    pub size: u32,
    /// Functions reached by name or by the SDK, which nothing in the code may point at.
    pub entries: Vec<u32>,
    /// Instructions whose immediate is relocated.
    pub immediates: BTreeSet<u32>,
}

struct Symbol {
    name: String,
    value: u32,
    section: u32,
}

struct Rso<'a> {
    data: &'a [u8],
    /// Offset and size; offset 0 for a section with no contents.
    sections: Vec<(u32, u32)>,
}

impl<'a> Rso<'a> {
    fn new(data: &'a [u8]) -> Result<Rso<'a>> {
        let mut rso = Rso { data, sections: Vec::new() };
        let table = rso.u32(0x0C)?;
        for i in 0..rso.u32(0x08)? {
            rso.sections.push((rso.u32(table + 8 * i)? & !1, rso.u32(table + 8 * i + 4)?));
        }
        Ok(rso)
    }

    fn u32(&self, offset: u32) -> Result<u32> {
        let at = offset as usize;
        let bytes = self.data.get(at..at + 4).ok_or_else(|| format!("cut off at {offset:#x}"))?;
        Ok(u32::from_be_bytes(bytes.try_into().unwrap()))
    }

    fn text(&self, offset: u32) -> Result<String> {
        let rest = self.data.get(offset as usize..).ok_or("a name past the end")?;
        let end = rest.iter().position(|&b| b == 0).ok_or("a name with no end")?;
        Ok(String::from_utf8_lossy(&rest[..end]).into_owned())
    }

    fn name(&self) -> Result<String> {
        let (at, len) = (self.u32(0x10)? as usize, self.u32(0x14)? as usize);
        let bytes = self.data.get(at..at + len).ok_or("its name is past the end")?;
        Ok(String::from_utf8_lossy(bytes).trim_end_matches('\0').to_string())
    }

    fn exports(&self) -> Result<Vec<Symbol>> {
        let (table, len, names) = (self.u32(0x40)?, self.u32(0x44)?, self.u32(0x48)?);
        (0..len / 16)
            .map(|i| {
                let at = table + 16 * i;
                Ok(Symbol { name: self.text(names + self.u32(at)?)?, value: self.u32(at + 4)?, section: self.u32(at + 8)? })
            })
            .collect()
    }

    fn imports(&self) -> Result<Vec<String>> {
        let (table, len, names) = (self.u32(0x4C)?, self.u32(0x50)?, self.u32(0x54)?);
        (0..len / 12).map(|i| self.text(names + self.u32(table + 12 * i)?)).collect()
    }

    /// `(offset in the file, symbol, type, addend)` of the relocations the header at `header` lists.
    fn relocations(&self, header: u32) -> Result<Vec<(u32, u32, u8, u32)>> {
        let (table, len) = (self.u32(header)?, self.u32(header + 4)?);
        (0..len / 12)
            .map(|i| {
                let at = table + 12 * i;
                let info = self.u32(at + 4)?;
                Ok((self.u32(at)?, info >> 8, info as u8, self.u32(at + 8)?))
            })
            .collect()
    }
}

/// The executable's exported functions, from its export list (`.sel`), whose sections 1 and 2 are
/// the executable's two text sections. Data is not placed there: only the SDK's linker knows it.
fn executable_exports(dol: &Dol, sel: &[u8]) -> Result<HashMap<String, u32>> {
    let bases: Vec<u32> = dol.text_sections().map(|s| s.address).collect();
    let mut placed = HashMap::new();
    for symbol in Rso::new(sel)?.exports()? {
        let base = match symbol.section {
            ABSOLUTE => 0,
            section => match bases.get((section as usize).wrapping_sub(1)) {
                Some(&base) => base,
                None => continue,
            },
        };
        placed.insert(symbol.name, base + symbol.value);
    }
    Ok(placed)
}

/// Links `modules` (the files' contents) and adds their sections to `dol`. `sel` is the
/// executable's export list.
pub fn link(dol: &mut Dol, sel: &[u8], modules: &[Vec<u8>]) -> Result<Vec<Linked>> {
    let exports = executable_exports(dol, sel)?;
    let mut base = VIRTUAL_BASE;
    let mut linked = Vec::new();
    for (i, module) in modules.iter().enumerate() {
        let (one, end) = link_one(dol, &exports, module, base).map_err(|e| format!("module {i}: {e}"))?;
        base = (end + 0xFFF) & !0xFFF;
        if base > VIRTUAL_END {
            return Err(format!("the modules do not fit below {VIRTUAL_END:#x}"));
        }
        linked.push(one);
    }
    Ok(linked)
}

fn link_one(dol: &mut Dol, executable: &HashMap<String, u32>, file: &[u8], base: u32) -> Result<(Linked, u32)> {
    let rso = Rso::new(file)?;
    let size = file.len() as u32;
    let bss = base + ((size + 31) & !31);
    let bss_size = rso.sections.iter().filter(|s| s.0 == 0).map(|s| s.1).max().unwrap_or(0);
    let address = |section: u32| match rso.sections.get(section as usize) {
        Some(&(0, 0)) | None => Err(format!("a symbol in section {section}, which is not there")),
        Some(&(0, _)) => Ok(bss),
        Some(&(offset, _)) => Ok(base + offset),
    };
    // Prolog, epilog and unresolved: the sections of code, and where each function is in its own.
    let sdk: Vec<(u32, u32)> = (0..3).map(|i| Ok((file[0x20 + i as usize] as u32, rso.u32(0x24 + 4 * i)?))).collect::<Result<_>>()?;
    let text: BTreeSet<u32> = sdk.iter().map(|s| s.0).filter(|&s| s != 0).collect();
    let in_text = |offset: u32| text.iter().any(|&s| rso.sections.get(s as usize).is_some_and(|&(at, len)| offset >= at && offset < at + len));

    let mut data = file.to_vec();
    let mut immediates = BTreeSet::new();
    let imports = rso.imports()?;
    for (header, external) in [(0x30, false), (0x38, true)] {
        for (offset, symbol, kind, addend) in rso.relocations(header)? {
            let value = if external {
                let name = imports.get(symbol as usize).ok_or("a relocation of an import that is not there")?;
                match executable.get(name) {
                    Some(&at) => Some(at),
                    None if kind == REL24 => return Err(format!("a call to {name}, which the executable does not export")),
                    // Data of the executable: the SDK's linker places it, and the code reads that.
                    None => None,
                }
            } else {
                Some(address(symbol)?)
            };
            if matches!(kind, ADDR16_LO | ADDR16_HI | ADDR16_HA) && in_text(offset) {
                immediates.insert(base + offset - 2);
            }
            let Some(value) = value.map(|v| v.wrapping_add(addend)) else { continue };
            let at = offset as usize;
            let mut half = |v: u32| data[at..at + 2].copy_from_slice(&(v as u16).to_be_bytes());
            match kind {
                ADDR32 => data[at..at + 4].copy_from_slice(&value.to_be_bytes()),
                ADDR16_LO => half(value),
                ADDR16_HI => half(value >> 16),
                ADDR16_HA => half(value.wrapping_add(0x8000) >> 16),
                REL24 => {
                    let distance = value.wrapping_sub(base + offset) as i32;
                    if !(-0x200_0000..0x200_0000).contains(&distance) {
                        return Err(format!("a call at {:#x} does not reach {value:#x}", base + offset));
                    }
                    let word = rso.u32(offset)? & 0xFC00_0003 | distance as u32 & 0x03FF_FFFC;
                    data[at..at + 4].copy_from_slice(&word.to_be_bytes());
                }
                _ => return Err(format!("relocation type {kind} is not known")),
            }
        }
    }

    let mut entries = Vec::new();
    for (section, offset) in sdk.into_iter().filter(|s| s.0 != 0) {
        entries.push(address(section)? + offset);
    }
    for symbol in rso.exports()?.iter().filter(|s| text.contains(&s.section)) {
        entries.push(address(symbol.section)? + symbol.value);
    }
    for (i, &(offset, len)) in rso.sections.iter().enumerate().filter(|(_, s)| s.0 != 0 && s.1 != 0) {
        let kind = if text.contains(&(i as u32)) { SectionKind::Text } else { SectionKind::Data };
        dol.add_section(kind, base + offset, &data[offset as usize..(offset + len) as usize]);
    }
    Ok((Linked { name: rso.name()?, base, size, entries, immediates }, bss + bss_size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(file: &mut [u8], at: usize, words: &[u32]) {
        for (i, word) in words.iter().enumerate() {
            file[at + 4 * i..at + 4 * i + 4].copy_from_slice(&word.to_be_bytes());
        }
    }

    /// An executable of one function at 0x80004000, and its export list with that function, `callee`.
    fn executable() -> (Dol, Vec<u8>) {
        let mut dol = vec![0u8; 0x104];
        put(&mut dol, 0x00, &[0x100]);
        put(&mut dol, 0x48, &[0x8000_4000]);
        put(&mut dol, 0x90, &[4]);
        put(&mut dol, 0xE0, &[0x8000_4000]);
        put(&mut dol, 0x100, &[0x4E80_0020]);
        let mut sel = vec![0u8; 0x100];
        put(&mut sel, 0x08, &[2, 0x58]);
        put(&mut sel, 0x40, &[0x80, 16, 0x90]);
        put(&mut sel, 0x80, &[0, 0, 1, 0]);
        sel[0x90..0x96].copy_from_slice(b"callee");
        (Dol::parse(dol).unwrap(), sel)
    }

    #[test]
    fn a_module_is_linked_with_its_calls_and_its_immediates() {
        let (mut dol, sel) = executable();
        let mut rso = vec![0u8; 0x180];
        // Section 1 is code at 0x70, section 2 data at 0x90.
        put(&mut rso, 0x08, &[3, 0x58, 0x170, 4]);
        put(&mut rso, 0x58, &[0, 0, 0x70 | 1, 0x10, 0x90, 8]);
        rso[0x20] = 1;
        put(&mut rso, 0x30, &[0xA0, 36, 0xD0, 12]);
        put(&mut rso, 0x4C, &[0xE0, 12, 0xF0]);
        rso[0xF0..0xF6].copy_from_slice(b"callee");
        rso[0x170..0x174].copy_from_slice(b"TEST");
        // lis r3, data@ha; addi r3, r3, data@l; bl callee; blr
        put(&mut rso, 0x70, &[0x3C60_0000, 0x3863_0000, 0x4800_0001, 0x4E80_0020]);
        put(&mut rso, 0xA0, &[0x72, 2 << 8 | 6, 4, 0x76, 2 << 8 | 4, 4, 0x90, 1 << 8 | 1, 0]);
        put(&mut rso, 0xD0, &[0x78, 10, 0]);
        let linked = link(&mut dol, &sel, &[rso]).unwrap();

        let base = linked[0].base;
        assert_eq!((linked[0].name.as_str(), linked[0].entries.as_slice()), ("TEST", &[base + 0x70][..]));
        assert_eq!(linked[0].immediates, BTreeSet::from([base + 0x70, base + 0x74]));
        assert!(dol.is_code(base + 0x70) && !dol.is_code(base + 0x90));
        assert_eq!(dol.read_u32(base + 0x90), Some(base + 0x70));
        assert_eq!(dol.read_u32(base + 0x74).unwrap() & 0xFFFF, (base + 0x94) & 0xFFFF);
        let call = sb4_ppc::Ins::new(dol.read_u32(base + 0x78).unwrap(), base + 0x78);
        assert_eq!(call.branch_target(), Some(0x8000_4000));
    }
}
