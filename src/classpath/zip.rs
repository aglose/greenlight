//! Zip archives (jar, aar, jmod), read without unpacking.
//!
//! Opening one reads its central directory: the list of entries at the end of the file, each with
//! its name, sizes and where its data starts. The directory is kept as the bytes it is; an entry is
//! known by the offset of its record in it. Nothing else is read until an entry is asked for, and
//! then it is one read of the entry's bytes and, if it is deflated, one inflate.

use super::inflate::{inflate, inflate_until, inflate_with, InflateScratch};
use std::fs::File;

/// Reusable buffers for [`Zip::read_into`] and [`Zip::read_until`] across bulk archive scans.
#[derive(Default)]
pub(crate) struct ZipScratch {
    raw: Vec<u8>,
    out: Vec<u8>,
    inflate: InflateScratch,
}

/// Where an archive's bytes are: a file, or memory (a jar that was an entry of another archive).
pub(crate) enum Store {
    File(File, u64),
    Mem(Vec<u8>),
}

impl Store {
    fn len(&self) -> u64 {
        match self {
            Store::File(_, len) => *len,
            Store::Mem(v) => v.len() as u64,
        }
    }

    /// Fills `buf` from `off`; false when that is past the end or the read fails.
    fn read_at(&self, off: u64, buf: &mut [u8]) -> bool {
        match self {
            Store::File(f, _) => read_exact_at(f, buf, off),
            Store::Mem(v) => match v.get(off as usize..off as usize + buf.len()) {
                Some(s) => {
                    buf.copy_from_slice(s);
                    true
                }
                None => false,
            },
        }
    }
}

#[cfg(unix)]
fn read_exact_at(f: &File, buf: &mut [u8], off: u64) -> bool {
    std::os::unix::fs::FileExt::read_exact_at(f, buf, off).is_ok()
}

#[cfg(windows)]
fn read_exact_at(f: &File, mut buf: &mut [u8], mut off: u64) -> bool {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        match f.seek_read(buf, off) {
            Ok(0) | Err(_) => return false,
            Ok(n) => {
                buf = &mut buf[n..];
                off += n as u64;
            }
        }
    }
    true
}

fn u16_at(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes([b[at], b[at + 1]]) as usize
}

fn u32_at(b: &[u8], at: usize) -> u64 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as u64
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

const EOCD: [u8; 4] = [b'P', b'K', 5, 6];
const EOCD64: [u8; 4] = [b'P', b'K', 6, 6];
const EOCD64_LOCATOR: [u8; 4] = [b'P', b'K', 6, 7];
const CD_HEADER: [u8; 4] = [b'P', b'K', 1, 2];
const LOCAL_HEADER: [u8; 4] = [b'P', b'K', 3, 4];
/// The fixed part of a central directory record and of a local header.
const CD_FIXED: usize = 46;
const LOCAL_FIXED: usize = 30;

pub(crate) struct Zip {
    store: Store,
    /// What to add to the offsets the directory states: not 0 when something precedes the zip in
    /// the file (the four bytes of a jmod's header).
    base: u64,
    /// The central directory, as stored.
    cd: Vec<u8>,
}

/// One record of the central directory.
pub(crate) struct Entry<'a> {
    pub name: &'a [u8],
    pub method: usize,
    pub crc: u32,
    pub compressed: u64,
    pub size: u64,
    local: u64,
}

impl Zip {
    /// Reads the central directory of the archive in `store`.
    pub(crate) fn open(store: Store) -> Result<Zip, &'static str> {
        let len = store.len();
        // The end record is the last thing in the file, but for a comment of up to 64K after it.
        // Most have none, and a small archive's whole directory is in the same read.
        let mut tail_len = len.min(16 << 10) as usize;
        let mut tail = vec![0u8; tail_len];
        if !store.read_at(len - tail_len as u64, &mut tail) {
            return Err("zip: cannot read");
        }
        let mut found = find_end(&tail);
        if found.is_none() && len > tail_len as u64 {
            tail_len = len.min(22 + 65_535) as usize;
            tail = vec![0u8; tail_len];
            if !store.read_at(len - tail_len as u64, &mut tail) {
                return Err("zip: cannot read");
            }
            found = find_end(&tail);
        }
        let end = found.ok_or("zip: no end of central directory")?;
        let tail_start = len - tail_len as u64;
        let end_pos = tail_start + end as u64;
        let mut cd_size = u32_at(&tail, end + 12);
        let mut cd_offset = u32_at(&tail, end + 16);
        // What precedes the directory when the offsets are right; zip64 replaces it below.
        let mut cd_end = end_pos;
        if cd_offset == 0xffff_ffff || cd_size == 0xffff_ffff || u16_at(&tail, end + 10) == 0xffff {
            // Zip64: a locator just before the end record says where the real one is.
            let mut loc = [0u8; 20];
            if end_pos < 20 || !store.read_at(end_pos - 20, &mut loc) || loc[..4] != EOCD64_LOCATOR {
                return Err("zip: no zip64 locator");
            }
            let at = u64_at(&loc, 8);
            let mut rec = [0u8; 56];
            // `at` is relative to the start of the zip; a prefix shifts it, so look where it must
            // be relative to the locator too (the record is 56 bytes when it has no extension).
            let found = [at, end_pos.saturating_sub(20 + 56)]
                .into_iter()
                .find(|&p| store.read_at(p, &mut rec) && rec[..4] == EOCD64);
            let at = found.ok_or("zip: no zip64 end record")?;
            cd_size = u64_at(&rec, 40);
            cd_offset = u64_at(&rec, 48);
            cd_end = at;
        }
        if cd_size > cd_end || cd_offset > cd_end - cd_size {
            return Err("zip: central directory out of bounds");
        }
        let cd_start = cd_end - cd_size;
        let base = cd_start - cd_offset;
        let cd = if cd_start >= tail_start {
            let from = (cd_start - tail_start) as usize;
            tail[from..from + cd_size as usize].to_vec()
        } else {
            let mut cd = vec![0u8; cd_size as usize];
            if !store.read_at(cd_start, &mut cd) {
                return Err("zip: cannot read the central directory");
            }
            cd
        };
        Ok(Zip { store, base, cd })
    }

    /// Every entry, as the offset of its directory record and its name.
    pub(crate) fn entries(&self) -> impl Iterator<Item = (u32, &[u8])> {
        let cd = &self.cd[..];
        let mut at = 0usize;
        std::iter::from_fn(move || {
            if at + CD_FIXED > cd.len() || cd[at..at + 4] != CD_HEADER {
                return None;
            }
            let name_len = u16_at(cd, at + 28);
            let next = at + CD_FIXED + name_len + u16_at(cd, at + 30) + u16_at(cd, at + 32);
            let name = cd.get(at + CD_FIXED..at + CD_FIXED + name_len)?;
            let item = (at as u32, name);
            at = next;
            Some(item)
        })
    }

    /// The name of the entry whose record is at `at`.
    pub(crate) fn name(&self, at: u32) -> &[u8] {
        let at = at as usize;
        &self.cd[at + CD_FIXED..at + CD_FIXED + u16_at(&self.cd, at + 28)]
    }

    /// The record at `at` (an offset `entries` gave).
    pub(crate) fn entry(&self, at: u32) -> Entry<'_> {
        let at = at as usize;
        let cd = &self.cd[..];
        let name_len = u16_at(cd, at + 28);
        let extra_len = u16_at(cd, at + 30);
        let mut e = Entry {
            name: &cd[at + CD_FIXED..at + CD_FIXED + name_len],
            method: u16_at(cd, at + 10),
            crc: u32_at(cd, at + 16) as u32,
            compressed: u32_at(cd, at + 20),
            size: u32_at(cd, at + 24),
            local: u32_at(cd, at + 42),
        };
        if e.compressed == 0xffff_ffff || e.size == 0xffff_ffff || e.local == 0xffff_ffff {
            // Zip64: the extra field with id 1 holds, in this order, those that did not fit.
            let extra = cd.get(at + CD_FIXED + name_len..at + CD_FIXED + name_len + extra_len).unwrap_or(&[]);
            let mut i = 0;
            while i + 4 <= extra.len() {
                let (id, len) = (u16_at(extra, i), u16_at(extra, i + 2));
                if id == 1 {
                    let mut p = i + 4;
                    for field in [&mut e.size, &mut e.compressed, &mut e.local] {
                        if *field == 0xffff_ffff && p + 8 <= extra.len() {
                            *field = u64_at(extra, p);
                            p += 8;
                        }
                    }
                    break;
                }
                i += 4 + len;
            }
        }
        e
    }

    /// Reads the compressed bytes of the entry at `at` into `scratch.raw`, returning
    /// `(entry, start_offset, compressed_len)`.
    fn read_raw(&self, at: u32, scratch: &mut ZipScratch) -> Result<(Entry<'_>, usize, usize), &'static str> {
        let e = self.entry(at);
        let total = self.store.len();
        let local = self.base + e.local;
        let guess = (LOCAL_FIXED + e.name.len() + 64) as u64 + e.compressed;
        let read_len = guess.min(total.saturating_sub(local)) as usize;
        scratch.raw.resize(read_len, 0);
        if read_len < LOCAL_FIXED || !self.store.read_at(local, &mut scratch.raw) || scratch.raw[..4] != LOCAL_HEADER {
            return Err("zip: bad local header");
        }
        let data = LOCAL_FIXED + u16_at(&scratch.raw, 26) + u16_at(&scratch.raw, 28);
        let compressed = e.compressed as usize;
        if data + compressed > read_len {
            scratch.raw.resize(compressed, 0);
            if !self.store.read_at(local + data as u64, &mut scratch.raw) {
                return Err("zip: entry past the end of the file");
            }
            Ok((e, 0, compressed))
        } else {
            Ok((e, data, compressed))
        }
    }

    /// Reads the entry at `at` into `scratch`, reusing its buffers with no per-entry allocations.
    pub(crate) fn read_into<'a>(&self, at: u32, scratch: &'a mut ZipScratch, inflated: &mut u64) -> Result<&'a [u8], &'static str> {
        let (e, start, compressed) = self.read_raw(at, scratch)?;
        match e.method {
            0 => Ok(&scratch.raw[start..start + compressed]),
            8 => {
                let size = e.size as usize;
                if scratch.out.len() < size {
                    scratch.out.resize(size, 0);
                }
                let comp = &scratch.raw[start..start + compressed];
                if inflate_with(comp, &mut scratch.out[..size], &mut scratch.inflate)? != size {
                    return Err("zip: entry shorter than stated");
                }
                *inflated += size as u64;
                Ok(&scratch.out[..size])
            }
            _ => Err("zip: unsupported compression method"),
        }
    }

    /// Whether the archive is backed by an OS file (rather than already in memory).
    #[inline]
    pub(crate) fn is_file(&self) -> bool {
        matches!(self.store, Store::File(_, _))
    }

    /// Reads the entire backing file into `dst` in one read, avoiding per-entry `pread` syscalls
    /// during bulk scans. Returns `false` if this is not a file-backed archive or the read fails.
    pub(crate) fn read_all_file(&self, dst: &mut Vec<u8>) -> bool {
        let Store::File(f, len) = &self.store else { return false };
        let len = *len as usize;
        dst.clear();
        dst.resize(len, 0);
        read_exact_at(f, dst, 0)
    }

    /// Reads the entry at `at` directly from an in-memory copy of the archive (`whole`), avoiding
    /// both `pread` syscalls and copying the compressed payload into `scratch.raw`.
    pub(crate) fn read_until_from_slice<'a, F: FnMut(&[u8]) -> usize>(
        &self,
        at: u32,
        whole: &'a [u8],
        scratch: &'a mut ZipScratch,
        inflated: &mut u64,
        first_check: usize,
        mut on_progress: F,
    ) -> Result<(&'a [u8], bool), &'static str> {
        let e = self.entry(at);
        let local = (self.base + e.local) as usize;
        if local + LOCAL_FIXED > whole.len() || whole[local..local + 4] != LOCAL_HEADER {
            return Err("zip: bad local header");
        }
        let data = local + LOCAL_FIXED + u16_at(whole, local + 26) + u16_at(whole, local + 28);
        let compressed = e.compressed as usize;
        let Some(comp) = whole.get(data..data + compressed) else {
            return Err("zip: entry past the end of the file");
        };
        match e.method {
            0 => {
                let stopped = comp.len() >= first_check && on_progress(comp) == 0;
                Ok((comp, stopped))
            }
            8 => {
                let size = e.size as usize;
                if scratch.out.len() < size {
                    scratch.out.resize(size, 0);
                }
                let (written, stopped) = inflate_until(comp, &mut scratch.out[..size], &mut scratch.inflate, first_check, on_progress)?;
                *inflated += written as u64;
                if !stopped && written != size {
                    return Err("zip: entry shorter than stated");
                }
                Ok((&scratch.out[..written], stopped))
            }
            _ => Err("zip: unsupported compression method"),
        }
    }

    /// Reads the entry at `at` into `scratch`, allowing `on_progress` to stop inflation early
    /// (see [`inflate_until`]). Returns `(bytes_available, stopped_early)`. For stored (method 0)
    /// entries, `on_progress` is invoked once on the full entry slice.
    pub(crate) fn read_until<'a, F: FnMut(&[u8]) -> usize>(
        &self,
        at: u32,
        scratch: &'a mut ZipScratch,
        inflated: &mut u64,
        first_check: usize,
        mut on_progress: F,
    ) -> Result<(&'a [u8], bool), &'static str> {
        if let Store::Mem(whole) = &self.store {
            let e = self.entry(at);
            let local = (self.base + e.local) as usize;
            if local + LOCAL_FIXED > whole.len() || whole[local..local + 4] != LOCAL_HEADER {
                return Err("zip: bad local header");
            }
            let data = local + LOCAL_FIXED + u16_at(whole, local + 26) + u16_at(whole, local + 28);
            let compressed = e.compressed as usize;
            let Some(comp) = whole.get(data..data + compressed) else {
                return Err("zip: entry past the end of the file");
            };
            return match e.method {
                0 => {
                    scratch.raw.clear();
                    scratch.raw.extend_from_slice(comp);
                    let stopped = scratch.raw.len() >= first_check && on_progress(&scratch.raw) == 0;
                    Ok((&scratch.raw[..], stopped))
                }
                8 => {
                    let size = e.size as usize;
                    if scratch.out.len() < size {
                        scratch.out.resize(size, 0);
                    }
                    let (written, stopped) = inflate_until(comp, &mut scratch.out[..size], &mut scratch.inflate, first_check, on_progress)?;
                    *inflated += written as u64;
                    if !stopped && written != size {
                        return Err("zip: entry shorter than stated");
                    }
                    Ok((&scratch.out[..written], stopped))
                }
                _ => Err("zip: unsupported compression method"),
            };
        }
        let (e, start, compressed) = self.read_raw(at, scratch)?;
        match e.method {
            0 => {
                let slice = &scratch.raw[start..start + compressed];
                let stopped = slice.len() >= first_check && on_progress(slice) == 0;
                Ok((slice, stopped))
            }
            8 => {
                let size = e.size as usize;
                if scratch.out.len() < size {
                    scratch.out.resize(size, 0);
                }
                let comp = &scratch.raw[start..start + compressed];
                let (written, stopped) = inflate_until(comp, &mut scratch.out[..size], &mut scratch.inflate, first_check, on_progress)?;
                *inflated += written as u64;
                if !stopped && written != size {
                    return Err("zip: entry shorter than stated");
                }
                Ok((&scratch.out[..written], stopped))
            }
            _ => Err("zip: unsupported compression method"),
        }
    }

    /// The contents of the entry whose record is at `at`. `inflated` is given the number of bytes
    /// that had to be inflated.
    pub(crate) fn read(&self, at: u32, inflated: &mut u64) -> Result<Vec<u8>, &'static str> {
        let e = self.entry(at);
        let total = self.store.len();
        let local = self.base + e.local;
        // The local header repeats the name and has an extra field of its own, whose length only
        // it states: read a little more than the directory's lengths suggest, and again if short.
        let guess = (LOCAL_FIXED + e.name.len() + 64) as u64 + e.compressed;
        let mut buf = vec![0u8; guess.min(total.saturating_sub(local)) as usize];
        if buf.len() < LOCAL_FIXED || !self.store.read_at(local, &mut buf) || buf[..4] != LOCAL_HEADER {
            return Err("zip: bad local header");
        }
        let data = LOCAL_FIXED + u16_at(&buf, 26) + u16_at(&buf, 28);
        let compressed = e.compressed as usize;
        if data + compressed > buf.len() {
            buf = vec![0u8; compressed];
            if !self.store.read_at(local + data as u64, &mut buf) {
                return Err("zip: entry past the end of the file");
            }
        } else {
            buf.copy_within(data..data + compressed, 0);
            buf.truncate(compressed);
        }
        match e.method {
            0 => Ok(buf),
            8 => {
                let mut out = vec![0u8; e.size as usize];
                if inflate(&buf, &mut out)? != out.len() {
                    return Err("zip: entry shorter than stated");
                }
                *inflated += out.len() as u64;
                Ok(out)
            }
            _ => Err("zip: unsupported compression method"),
        }
    }
}

/// Where the end-of-central-directory record starts in the tail of a file.
fn find_end(tail: &[u8]) -> Option<usize> {
    let last = tail.len().checked_sub(22)?;
    // The right one is followed by exactly the comment it announces.
    (0..=last).rev().find(|&i| tail[i..i + 4] == EOCD && i + 22 + u16_at(tail, i + 20) == tail.len())
}

/// CRC-32 as zip uses it; only to check what was inflated (`Classpath::verify_archives`).
pub(crate) fn crc32(data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    });
    !data.iter().fold(!0u32, |c, &b| table[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8))
}
