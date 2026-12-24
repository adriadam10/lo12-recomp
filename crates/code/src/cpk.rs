//! CRI's CPK packages, as far as the game's modules need: the list of files, and CRILAYLA compression.

use crate::Result;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// A file taken out of a package.
pub struct Packed {
    pub name: String,
    pub data: Vec<u8>,
}

/// The files of one of the package's folders.
pub fn folder(package: &Path, folder: &str) -> Result<Vec<Packed>> {
    let mut file = File::open(package).map_err(|e| format!("{}: {e}", package.display()))?;
    let header = table(&chunk(&mut file, 0)?)?;
    let header = header.first().ok_or("the package's header is empty")?;
    let toc = header.number("TocOffset")?;
    let base = header.number("ContentOffset").ok().filter(|&at| at != 0).map_or(toc, |at| at.min(toc));
    let mut files = Vec::new();
    for row in table(&chunk(&mut file, toc)?)? {
        if row.text("DirName")? != folder {
            continue;
        }
        let data = read_at(&mut file, base + row.number("FileOffset")?, row.number("FileSize")?)?;
        let data = if data.starts_with(b"CRILAYLA") { unpack(&data)? } else { data };
        files.push(Packed { name: row.text("FileName")?.to_string(), data });
    }
    Ok(files)
}

fn read_at(file: &mut File, at: u64, len: u64) -> Result<Vec<u8>> {
    file.seek(SeekFrom::Start(at))?;
    let mut data = Vec::new();
    file.take(len).read_to_end(&mut data)?;
    if data.len() as u64 != len {
        return Err("the package is cut short".into());
    }
    Ok(data)
}

/// A table of the package: four letters, four bytes, its length and the table.
fn chunk(file: &mut File, at: u64) -> Result<Vec<u8>> {
    let head = read_at(file, at, 16)?;
    let len = u64::from_le_bytes(head[8..].try_into()?);
    if len > 64 << 20 {
        return Err("a table of the package is too long".into());
    }
    read_at(file, at + 16, len)
}

#[derive(Clone)]
enum Value {
    Number(u64),
    Text(String),
    Other,
}

struct Row(HashMap<String, Value>);

impl Row {
    fn number(&self, name: &str) -> Result<u64> {
        match self.0.get(name) {
            Some(&Value::Number(n)) => Ok(n),
            _ => Err(format!("the package has no {name}").into()),
        }
    }
    fn text(&self, name: &str) -> Result<&str> {
        match self.0.get(name) {
            Some(Value::Text(text)) => Ok(text),
            _ => Err(format!("the package has no {name}").into()),
        }
    }
}

/// A `@UTF` table, which may be scrambled. Big-endian; offsets count from after its first eight bytes.
fn table(data: &[u8]) -> Result<Vec<Row>> {
    let plain: Vec<u8> = if data.starts_with(b"@UTF") {
        data.to_vec()
    } else {
        let mut key = 0x655Fu32;
        let unscramble = |byte: &u8| {
            let plain = byte ^ key as u8;
            key = key.wrapping_mul(0x4115);
            plain
        };
        data.iter().map(unscramble).collect()
    };
    if !plain.starts_with(b"@UTF") {
        return Err("the package's table is not one".into());
    }
    let t = Bytes(&plain[8..]);
    let (rows, texts) = (t.number(2, 2)? as usize, t.number(4, 4)? as usize);
    let (columns, row_len, row_count) = (t.number(16, 2)?, t.number(18, 2)? as usize, t.number(20, 4)? as usize);
    let mut at = 24;
    let mut schema = Vec::new();
    for _ in 0..columns {
        let flags = t.number(at, 1)? as u8;
        let name = t.text(texts + t.number(at + 1, 4)? as usize)?;
        at += 5;
        let fixed = if flags >> 4 == 3 { t.value(flags & 15, &mut at, texts)? } else { Value::Other };
        schema.push((name, flags, fixed));
    }
    (0..row_count)
        .map(|row| {
            let mut at = rows + row * row_len;
            let mut values = HashMap::new();
            for (name, flags, fixed) in &schema {
                let value = if flags >> 4 == 5 { t.value(flags & 15, &mut at, texts)? } else { fixed.clone() };
                values.insert(name.clone(), value);
            }
            Ok(Row(values))
        })
        .collect()
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn number(&self, at: usize, len: usize) -> Result<u64> {
        let bytes = self.0.get(at..at + len).ok_or("the package's table is cut short")?;
        Ok(bytes.iter().fold(0, |n, &b| n << 8 | u64::from(b)))
    }
    fn text(&self, at: usize) -> Result<String> {
        let rest = self.0.get(at..).ok_or("the package's table is cut short")?;
        Ok(String::from_utf8_lossy(rest.split(|&b| b == 0).next().unwrap_or_default()).into_owned())
    }
    fn value(&self, kind: u8, at: &mut usize, texts: usize) -> Result<Value> {
        let len = match kind {
            0 | 1 => 1,
            2 | 3 => 2,
            4 | 5 | 8 | 0xA => 4,
            6 | 7 | 0xB => 8,
            _ => return Err("the package's table has a column of an unknown kind".into()),
        };
        let number = self.number(*at, len)?;
        *at += len;
        Ok(match kind {
            0xA => Value::Text(self.text(texts + number as usize)?),
            8 | 0xB => Value::Other,
            _ => Value::Number(number),
        })
    }
}

/// CRILAYLA: read from its end backwards, bit by bit, and written backwards too; the first 256 bytes go apart, as they
/// are.
fn unpack(data: &[u8]) -> Result<Vec<u8>> {
    const HEAD: usize = 256;
    const SHORT: &str = "a compressed file of the package is cut short";
    let field = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
    let (len, packed) = (field(8).ok_or(SHORT)?, field(12).ok_or(SHORT)?);
    let source = data.get(16..16 + packed).ok_or(SHORT)?;
    let head = data.get(16 + packed..16 + packed + HEAD).ok_or(SHORT)?;
    if len > 256 << 20 {
        return Err("a compressed file of the package is too long".into());
    }
    let mut out = vec![0; HEAD + len];
    out[..HEAD].copy_from_slice(head);

    let (mut bits, mut have, mut left) = (0u32, 0, source.iter().rev());
    let mut get = |count: u32| -> Result<usize> {
        while have < count {
            bits = bits << 8 | u32::from(*left.next().ok_or(SHORT)?);
            have += 8;
        }
        have -= count;
        let value = bits >> have;
        bits &= (1 << have) - 1;
        Ok(value as usize)
    };
    // `end` is just past the next byte to write.
    let mut end = out.len();
    while end > HEAD {
        if get(1)? == 0 {
            end -= 1;
            out[end] = get(8)? as u8;
            continue;
        }
        let distance = get(13)? + 3;
        let mut count = 3;
        let mut widths = [2, 3, 5, 8].into_iter();
        let mut width = 2;
        loop {
            width = widths.next().unwrap_or(width);
            let more = get(width)?;
            count += more;
            if more != (1 << width) - 1 {
                break;
            }
        }
        for _ in 0..count.min(end - HEAD) {
            end -= 1;
            out[end] = *out.get(end + distance).ok_or("a compressed file of the package is damaged")?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes bits as CRILAYLA reads them.
    fn packed(bits: &str, len: u32) -> Vec<u8> {
        let mut bytes: Vec<u8> =
            bits.as_bytes().chunks(8).map(|c| c.iter().fold(0, |n, &b| n << 1 | (b - b'0')) << (8 - c.len())).collect();
        bytes.reverse();
        let mut data = b"CRILAYLA".to_vec();
        data.extend(len.to_le_bytes());
        data.extend((bytes.len() as u32).to_le_bytes());
        data.extend(bytes);
        data.extend([7; 256]);
        data
    }

    #[test]
    fn unpacks_bytes_and_repeats_from_the_end() {
        // "c", "b", "a" from the end, then a repeat of 3 at the least distance, and one of 3 + 3 + 1.
        let byte = |b: u8| format!("0{b:08b}");
        let bits = format!("{}{}{}1{:013b}001{:013b}11001", byte(b'c'), byte(b'b'), byte(b'a'), 0, 0);
        let out = unpack(&packed(&bits, 13)).unwrap();
        assert_eq!(&out[..256], [7; 256]);
        assert_eq!(&out[256..], b"cabcabcabcabc");
        assert!(unpack(&packed(&bits, 14)).is_err(), "there is no more to read");
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        assert!(unpack(b"CRILAYLA").is_err());
        assert!(table(b"not a table of this kind").is_err());
        assert!(table(b"@UTF\0\0\0\0\0\0").is_err());
    }
}
