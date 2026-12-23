use std::{fs::File, io};

use crate::util::rd;

pub(crate) struct Part {
    pub(crate) num: u32,
    pub(crate) off: u64,
    pub(crate) len: u64,
    pub(crate) kind: String,
    pub(crate) letter: Option<char>,
}

pub(crate) struct Drive {
    pub(crate) n: u32,
    pub(crate) len: u64,
    pub(crate) al: u64, // bytes/sector của thiết bị: đọc thô phải căn theo giá trị này
    pub(crate) style: &'static str,
    pub(crate) parts: Vec<Part>,
}

// đoán sector size của file image: tiêu đề GPT nằm ở LBA 1
pub(crate) fn guess_ss(f: &File) -> u64 {
    let mut b = [0u8; 4104];
    let n = rd(f, &mut b, 0).unwrap_or(0);
    let at = |o: usize, s: &[u8]| n >= o + s.len() && &b[o..o + s.len()] == s;
    if at(4096, b"EFI PART") { 4096 } else { 512 }
}

#[cfg(windows)]
fn mbr_name(t: u8) -> String {
    match t {
        0x01 => "FAT12",
        0x04 | 0x06 | 0x0E => "FAT16",
        0x05 | 0x0F => "Extended",
        0x07 => "NTFS / exFAT",
        0x0B | 0x0C => "FAT32",
        0x27 => "Recovery",
        0x82 => "Linux swap",
        0x83 => "Linux",
        0xEE => "GPT protective",
        0xEF => "EFI System",
        _ => return format!("Type 0x{t:02X}"),
    }
    .into()
}

// GUID ở dạng byte trên đĩa (Data1-3 little-endian)
#[cfg(windows)]
fn gpt_name(g: &[u8]) -> &'static str {
    const T: [([u8; 16], &str); 5] = [
        ([0x28, 0x73, 0x2A, 0xC1, 0x1F, 0xF8, 0xD2, 0x11, 0xBA, 0x4B, 0x00, 0xA0, 0xC9, 0x3E, 0xC9, 0x3B], "EFI System"),
        ([0x16, 0xE3, 0xC9, 0xE3, 0x5C, 0x0B, 0xB8, 0x4D, 0x81, 0x7D, 0xF9, 0x2D, 0xF0, 0x02, 0x15, 0xAE], "Microsoft Reserved"),
        ([0xA2, 0xA0, 0xD0, 0xEB, 0xE5, 0xB9, 0x33, 0x44, 0x87, 0xC0, 0x68, 0xB6, 0xB7, 0x26, 0x99, 0xC7], "Basic data"),
        ([0xA4, 0xBB, 0x94, 0xDE, 0xD1, 0x06, 0x40, 0x4D, 0xA1, 0x6A, 0xBF, 0xD5, 0x01, 0x79, 0xD6, 0xAC], "Recovery"),
        ([0xAF, 0x3D, 0xC6, 0x0F, 0x83, 0x84, 0x72, 0x47, 0x8E, 0x79, 0x3D, 0x69, 0xD8, 0x47, 0x7D, 0xE4], "Linux"),
    ];
    T.iter().find(|t| t.0 == g).map_or("GPT partition", |t| t.1)
}

#[cfg(windows)]
mod sys {
    use super::*;
    use std::{ffi::c_void, fs::OpenOptions, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, ptr};

    #[link(name = "kernel32")]
    extern "system" {
        fn DeviceIoControl(h: *mut c_void, code: u32, i: *const c_void, il: u32, o: *mut c_void, ol: u32, ret: *mut u32, ov: *mut c_void) -> i32;
        fn GetLogicalDrives() -> u32;
    }

    fn ioctl(f: &File, code: u32, out: &mut [u8]) -> bool {
        let mut r = 0u32;
        unsafe { DeviceIoControl(f.as_raw_handle(), code, ptr::null(), 0, out.as_mut_ptr().cast(), out.len() as u32, &mut r, ptr::null_mut()) != 0 }
    }

    pub(crate) fn open_dev(p: &str) -> io::Result<File> {
        OpenOptions::new().read(true).share_mode(3).open(p) // FILE_SHARE_READ | FILE_SHARE_WRITE
    }

    fn u32at(b: &[u8], o: usize) -> u32 { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
    fn u64at(b: &[u8], o: usize) -> u64 { u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) }

    // (số ổ, offset đầu) -> ký tự ổ đĩa
    fn letters() -> Vec<(u32, u64, char)> {
        let mask = unsafe { GetLogicalDrives() };
        let mut v = vec![];
        for i in (0..26).filter(|i| mask >> i & 1 == 1) {
            let c = (b'A' + i as u8) as char;
            let Ok(f) = OpenOptions::new().access_mode(0).share_mode(7).open(format!(r"\\.\{c}:")) else { continue };
            let mut b = [0u8; 512];
            if ioctl(&f, 0x0056_0000, &mut b) && u32at(&b, 0) >= 1 {
                v.push((u32at(&b, 8), u64at(&b, 16), c)); // extent đầu tiên: DiskNumber, StartingOffset
            }
        }
        v
    }

    // ổ đĩa c: có nằm trong [base, base + len) của PhysicalDrive n không
    pub(crate) fn letter_within(c: char, n: u32, base: u64, len: u64) -> bool {
        letters().iter().any(|l| l.0 == n && l.2 == c && l.1 >= base && l.1 - base < len)
    }

    pub(crate) fn drives() -> Vec<Drive> {
        let lt = letters();
        let mut out = vec![];
        for n in 0..32u32 {
            let Ok(f) = open_dev(&format!(r"\\.\PhysicalDrive{n}")) else { continue };
            let mut b = [0u8; 8];
            if !ioctl(&f, 0x0007_405C, &mut b) {
                continue; // IOCTL_DISK_GET_LENGTH_INFO
            }
            let len = u64::from_le_bytes(b);
            let mut g = [0u8; 32];
            let al = if ioctl(&f, 0x0007_0000, &mut g) { u32at(&g, 20) as u64 } else { 512 }; // DISK_GEOMETRY.BytesPerSector
            let (mut parts, mut style) = (vec![], "RAW");
            let mut buf = vec![0u8; 48 + 144 * 128];
            if ioctl(&f, 0x0007_0050, &mut buf) {
                // DRIVE_LAYOUT_INFORMATION_EX: 48 byte đầu, sau đó các PARTITION_INFORMATION_EX 144 byte
                style = match u32at(&buf, 0) { 0 => "MBR", 1 => "GPT", _ => "RAW" };
                for i in 0..(u32at(&buf, 4) as usize).min(128) {
                    let e = &buf[48 + i * 144..48 + (i + 1) * 144];
                    let (off, plen) = (u64at(e, 8), u64at(e, 16));
                    if plen == 0 {
                        continue;
                    }
                    let kind = if u32at(e, 0) == 1 { gpt_name(&e[32..48]).to_string() } else { mbr_name(e[32]) };
                    let letter = lt.iter().find(|l| l.0 == n && l.1 == off).map(|l| l.2);
                    parts.push(Part { num: u32at(e, 24), off, len: plen, kind, letter });
                }
            }
            out.push(Drive { n, len, al: al.max(512), style, parts });
        }
        out
    }
}

#[cfg(not(windows))]
mod sys {
    use super::*;
    pub(crate) fn open_dev(_: &str) -> io::Result<File> { Err(io::Error::new(io::ErrorKind::Unsupported, "Physical drives are only supported on Windows")) }
    pub(crate) fn drives() -> Vec<Drive> { vec![] }
    pub(crate) fn letter_within(_: char, _: u32, _: u64, _: u64) -> bool { false }
}

pub(crate) use sys::{drives, letter_within, open_dev};
