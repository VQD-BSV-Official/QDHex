use std::{fs::File, io, sync::OnceLock};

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

// (tên trong menu, tên ngắn trên tiêu đề cột); chỉ số: 0 ANSI (Windows-1252), 1 UTF-8, 2 OEM (CP437), 3 Mac Roman, 4 EBCDIC (CP037)
pub(crate) const ENC: [(&str, &str); 5] = [
    ("Windows (ANSI)", "ANSI"),
    ("UTF-8", "UTF-8"),
    ("DOS/IBM-ASCII (OEM)", "OEM"),
    ("Macintosh", "Mac"),
    ("EBCDIC", "EBCDIC"),
];
pub(crate) const EBCDIC: usize = 4;

// bảng ký tự; '\0' = byte không hiển thị được
// CP437, byte 0x80..=0xFF
const OEM: &str = "\
    ÇüéâäàåçêëèïîìÄÅ\
    ÉæÆôöòûùÿÖÜ¢£¥₧ƒ\
    áíóúñÑªº¿⌐¬½¼¡«»\
    ░▒▓│┤╡╢╖╕╣║╗╝╜╛┐\
    └┴┬├─┼╞╟╚╔╩╦╠═╬╧\
    ╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀\
    αßΓπΣσµτΦΘΩδ∞φε∩\
    ≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";
// Mac OS Roman, byte 0x80..=0xFF
const MAC: &str = "\
    ÄÅÇÉÑÖÜáàâäãåçéè\
    êëíìîïñóòôöõúùûü\
    †°¢£§•¶ß®©™´¨≠ÆØ\
    ∞±≤≥¥µ∂∑∏π∫ªºΩæø\
    ¿¡¬√ƒ≈∆«»…\u{a0}ÀÃÕŒœ\
    –—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ\
    ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔ\
    \0ÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ";
// EBCDIC CP037, byte 0x00..=0xFF
const EBC: &str = "\
    \0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\
    \0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\
    \0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\
    \0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\
    \u{20}\u{a0}âäàáãåçñ¢.<(+|\
    &éêëèíîïìß!$*);¬\
    -/ÂÄÀÁÃÅÇÑ¦,%_>?\
    øÉÊËÈÍÎÏÌ`:#@'=\"\
    Øabcdefghi«»ðýþ±\
    °jklmnopqrªºæ¸Æ¤\
    µ~stuvwxyz¡¿ÐÝÞ®\
    ^£¥·©§¶¼½¾[]¯¨´×\
    {ABCDEFGHI\u{ad}ôöòóõ\
    }JKLMNOPQR¹ûüùúÿ\
    \\÷STUVWXYZ²ÔÖÒÓÕ\
    0123456789³ÛÜÙÚ\0";

// bảng của encoding 2..=4 dưới dạng mảng char
fn tbl(e: usize) -> &'static [char] {
    static T: [OnceLock<Vec<char>>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    T[e - 2].get_or_init(|| [OEM, MAC, EBC][e - 2].chars().collect())
}
// Windows-1252 0x80..=0x9F ('.' = không định nghĩa)
pub(crate) const W1252: [char; 32] = [
    '€', '.', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '.', 'Ž', '.', '.', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›',
    'œ', '.', 'ž', 'Ÿ',
];

// ô hiển thị của một byte ở encoding 1 byte
pub(crate) fn sbyte(b: u8, e: usize) -> char {
    let c = match (e, b) {
        (2 | 3, 0x80..) => tbl(e)[b as usize - 0x80],
        (EBCDIC, _) => tbl(e)[b as usize],
        (0, 0x80..=0x9F) => W1252[b as usize - 0x80],
        (_, 0x20..=0x7E) | (0 | 1, 0xA0..=0xFF) => b as char,
        _ => '\0',
    };
    if c == '\0' { '.' } else { c }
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
        _ => v.extend(w.iter().map(|&b| sbyte(b, e))),
    }
    v
}

// giải mã để copy: giữ nguyên nội dung (kể cả ký tự điều khiển) để dán ra file mới còn đúng; bỏ \0 vì clipboard cắt tại đó,
// bỏ byte không có ký tự tương ứng thay vì chèn '.' giả
pub(crate) fn dec_text(w: &[u8], e: usize) -> String {
    if e == 1 {
        return String::from_utf8_lossy(w).replace('\0', "");
    }
    let mut o = Vec::with_capacity(1);
    w.iter()
        .filter_map(|&b| {
            if b == 0 || (e != EBCDIC && (b < 0x20 || b == 0x7F)) {
                return (b != 0).then_some(b as char);
            }
            let c = sbyte(b, e);
            o.clear();
            (enc_char(c, e, &mut o) && o[0] == b).then_some(c) // '.' của sbyte chỉ hợp lệ nếu thật sự là 0x2E
        })
        .collect()
}

// ký tự -> byte theo encoding; false nếu encoding không biểu diễn được
pub(crate) fn enc_char(c: char, e: usize, out: &mut Vec<u8>) -> bool {
    let x = c as u32;
    let b = match e {
        1 => {
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            return true;
        }
        0 if x < 0x80 || (0xA0..=0xFF).contains(&x) => Some(x as u8),
        0 => W1252.iter().position(|&k| k == c).map(|i| 0x80 + i as u8),
        2 | 3 if x < 0x80 => Some(x as u8),
        _ => tbl(e).iter().position(|&k| k == c && c != '\0').map(|i| if e == EBCDIC { i as u8 } else { 0x80 + i as u8 }),
    };
    b.map(|b| out.push(b)).is_some()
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

// số thực quá dài -> dạng khoa học gọn để vừa khung Data inspector (chỉ để hiển thị; sao chép vẫn lấy giá trị đầy đủ)
pub(crate) fn compact_float(v: &str, prec: usize) -> String {
    if v.chars().count() <= 17 {
        return v.into();
    }
    let Ok(x) = v.parse::<f64>() else { return v.into() };
    let s = format!("{x:.prec$e}");
    let Some((m, e)) = s.split_once('e') else { return s };
    let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
    format!("{m}e{e}")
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
