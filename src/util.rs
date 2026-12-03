use std::{fs::File, io};

#[cfg(unix)]
use std::os::unix::fs::FileExt;
#[cfg(windows)]
use std::os::windows::fs::FileExt;

#[cfg(unix)]
pub(crate) fn rd(f: &File, b: &mut [u8], o: u64) -> io::Result<usize> { f.read_at(b, o) }
#[cfg(windows)]
pub(crate) fn rd(f: &File, b: &mut [u8], o: u64) -> io::Result<usize> { f.seek_read(b, o) }
#[cfg(unix)]
pub(crate) fn wr(f: &File, b: &[u8], o: u64) -> io::Result<()> { f.write_all_at(b, o) }
#[cfg(windows)]
pub(crate) fn wr(f: &File, mut b: &[u8], mut o: u64) -> io::Result<()> {
    while !b.is_empty() {
        let n = f.seek_write(b, o)?;
        b = &b[n..];
        o += n as u64;
    }
    Ok(())
}

pub(crate) const FMT: [(&str, u32, &str); 3] = [("Hex", 16, "0x"), ("Decimal", 10, ""), ("Octal", 8, "0o")];
pub(crate) const RH: f32 = 20.0;

pub(crate) fn off(o: u64, f: usize, w: usize) -> String {
    match f {
        0 => format!("{o:0w$X}"),
        1 => format!("{o:0w$}"),
        _ => format!("{o:0w$o}"),
    }
}

pub(crate) const CH: u64 = 1 << 20; // kích thước một khối khi quét tìm kiếm
pub(crate) const CAP: usize = 200_000; // số kết quả tối đa cho Find All

// "DE AD BE EF", "deadbeef", "0xDE,0xAD", "DE ?? BE"... -> byte (None = ??)
pub(crate) fn parse_hex_w(s: &str) -> Option<Vec<Option<u8>>> {
    let t: Vec<u8> = s
        .to_lowercase()
        .replace("0x", "")
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && !matches!(c, b',' | b'_' | b';'))
        .collect();
    if t.is_empty() || t.len() % 2 != 0 {
        return None;
    }
    t.chunks(2)
        .map(|p| match p {
            b"??" => Some(None),
            _ if p.iter().all(u8::is_ascii_hexdigit) => Some(Some(u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()?)),
            _ => None,
        })
        .collect()
}

pub(crate) fn parse_hex(s: &str) -> Option<Vec<u8>> {
    parse_hex_w(s)?.into_iter().collect()
}

// 0x1F / 0o17 / thập phân
pub(crate) fn pnum(s: &str) -> Option<u64> {
    let s = s.trim().replace('_', "").to_lowercase();
    let (d, r) = match s.get(..2) {
        Some("0x") => (&s[2..], 16),
        Some("0o") => (&s[2..], 8),
        _ => (&s[..], 10),
    };
    u64::from_str_radix(d, r).ok()
}

// (tên đầy đủ trong menu, tên ngắn trên tiêu đề cột); chỉ số: 0 ANSI, 1 UTF-8, 2 UTF-16 LE, 3 UTF-16 BE, 4 Latin-1
pub(crate) const ENC: [(&str, &str); 5] = [
    ("Windows ANSI (1252)", "Windows ANSI"),
    ("UTF-8", "UTF-8"),
    ("UTF-16 LE", "UTF-16 LE"),
    ("UTF-16 BE", "UTF-16 BE"),
    ("Latin-1 (ISO-8859-1)", "Latin-1"),
];
// Windows-1252 0x80..=0x9F ('.' = không định nghĩa)
pub(crate) const W1252: [char; 32] = [
    '€', '.', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '.', 'Ž', '.', '.', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›',
    'œ', '.', 'ž', 'Ÿ',
];

// ô hiển thị của một byte ở encoding 1 byte (ANSI / Latin-1)
pub(crate) fn sbyte(b: u8, e: usize) -> char {
    match b {
        0x20..=0x7E | 0xA0..=0xFF => b as char,
        0x80..=0x9F if e == 0 => W1252[(b - 0x80) as usize],
        _ => '.',
    }
}

pub(crate) fn vis(c: char) -> char {
    if c.is_control() { '.' } else { c }
}

// giải mã w thành đúng một ô cho mỗi byte: ký tự nằm ở byte đầu, byte nối tiếp là '·', byte sai là '.'
pub(crate) fn decode(w: &[u8], e: usize) -> Vec<char> {
    let mut v = Vec::with_capacity(w.len());
    let mut i = 0;
    match e {
        1 => {
            while i < w.len() {
                let n = match w[i] {
                    0..=0x7F => 1,
                    0xC2..=0xDF => 2,
                    0xE0..=0xEF => 3,
                    0xF0..=0xF4 => 4,
                    _ => 0,
                };
                match w.get(i..i + n).and_then(|s| std::str::from_utf8(s).ok()).and_then(|s| s.chars().next()) {
                    Some(c) => {
                        v.push(vis(c));
                        v.extend(std::iter::repeat('·').take(n - 1));
                        i += n;
                    }
                    None => {
                        v.push('.');
                        i += 1;
                    }
                }
            }
        }
        2 | 3 => {
            let u = |i: usize| if e == 3 { u16::from_be_bytes([w[i], w[i + 1]]) } else { u16::from_le_bytes([w[i], w[i + 1]]) } as u32;
            while i < w.len() {
                if i + 1 >= w.len() {
                    v.push('.');
                    break;
                }
                let x = u(i);
                let (c, n) = if (0xD800..0xDC00).contains(&x) && i + 3 < w.len() && (0xDC00..0xE000).contains(&u(i + 2)) {
                    (char::from_u32(0x10000 + ((x - 0xD800) << 10) + (u(i + 2) - 0xDC00)), 4)
                } else {
                    (char::from_u32(x), 2)
                };
                match c {
                    Some(c) => {
                        // ký tự nằm ở byte thấp của đơn vị đầu: byte 0 với LE, byte 1 với BE
                        let k = (e == 3) as usize;
                        v.extend(std::iter::repeat('·').take(k));
                        v.push(vis(c));
                        v.extend(std::iter::repeat('·').take(n - 1 - k));
                    }
                    None => v.extend(['.', '.']),
                }
                i += n;
            }
        }
        _ => v.extend(w.iter().map(|&b| sbyte(b, e))),
    }
    v
}

// ký tự -> byte theo encoding; false nếu encoding không biểu diễn được
pub(crate) fn enc_char(c: char, e: usize, out: &mut Vec<u8>) -> bool {
    match e {
        1 => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        2 | 3 => {
            for u in c.encode_utf16(&mut [0; 2]) {
                out.extend_from_slice(&if e == 2 { u.to_le_bytes() } else { u.to_be_bytes() });
            }
        }
        _ => {
            let x = c as u32;
            if x < 0x80 || (0xA0..=0xFF).contains(&x) || (e == 4 && x <= 0xFF) {
                out.push(x as u8);
            } else if let (0, Some(i)) = (e, W1252.iter().position(|&k| k == c)) {
                out.push(0x80 + i as u8);
            } else {
                return false;
            }
        }
    }
    true
}

// (byte, ký tự đầu tiên không biểu diễn được)
pub(crate) fn enc_str(s: &str, e: usize) -> (Vec<u8>, Option<char>) {
    let (mut v, mut bad) = (vec![], None);
    for c in s.chars() {
        if !enc_char(c, e, &mut v) {
            bad.get_or_insert(c);
        }
    }
    (v, bad)
}

// Data inspector: giải mã tối đa 8 byte tại con trỏ thành các kiểu số; thiếu byte -> "—"
pub(crate) fn inspect(d: &[u8], be: bool) -> Vec<(&'static str, String)> {
    macro_rules! n {
        ($t:ty) => {
            d.get(..std::mem::size_of::<$t>()).map(|b| {
                if be { <$t>::from_be_bytes(b.try_into().unwrap()) } else { <$t>::from_le_bytes(b.try_into().unwrap()) }
            })
        };
    }
    fn s<T: ToString>(v: Option<T>) -> String {
        v.map_or("—".into(), |v| v.to_string())
    }
    vec![
        ("Int8", s(n!(i8))),
        ("UInt8", s(n!(u8))),
        ("Int16", s(n!(i16))),
        ("UInt16", s(n!(u16))),
        ("Int32", s(n!(i32))),
        ("UInt32", s(n!(u32))),
        ("Int64", s(n!(i64))),
        ("UInt64", s(n!(u64))),
        ("Float32", s(n!(f32))),
        ("Float64", s(n!(f64))),
        ("Binary", s(d.first().map(|b| format!("{b:08b}")))),
        ("Char", s(d.first().filter(|&&b| (32..127).contains(&b)).map(|&b| format!("'{}'", b as char)))),
    ]
}
