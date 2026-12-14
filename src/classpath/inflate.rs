//! Inflate (RFC 1951): what a zip entry stored with method 8 holds.
//!
//! The size of the result is known beforehand (the zip directory states it), so the output is a
//! slice of that size and a stream that would write past it is an error. Codes are read through a
//! two-level table: the first `bits` bits of a code index the table; a code longer than that leads
//! to a second table for the rest. Tables are rebuilt for every dynamic block, so they are small.

/// Bits that index the first level of the literal/length table, the distance table and the table
/// of the code-length code. Class files in JARs are typically 0.5–3 KB (and `inflate_until` stops
/// right after the constant pool), so compact first-level tables (256 / 64 / 128 entries) cut
/// dynamic Huffman table construction writes by 4x while keeping L1-resident lookups.
const LIT_BITS: u32 = 8;
const DIST_BITS: u32 = 6;
const CLEN_BITS: u32 = 7;

/// A table entry that points at a second-level table: `LINK | offset << 8 | its bits`. Any other
/// entry is `symbol << 8 | code length`. A code the block does not define has `UNDEFINED`: a
/// symbol no alphabet has, so that it fails where symbols are told apart and costs no test of
/// its own.
const LINK: u32 = 0x8000_0000;
const UNDEFINED: u32 = 0x7fff << 8;
/// Entries below this are literals.
const FIRST_NON_LITERAL: u32 = 256 << 8;

const LEN_BASE: [u16; 29] =
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193,
    12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] =
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
/// The order in which a dynamic block lists the lengths of the code-length code.
const CLEN_ORDER: [u8; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// The input as a stream of bits, least significant first. Past the end it yields zeros and
/// counts them (`over`), so the decoder need not test for the end at every read: `sound` says
/// afterwards whether any of them was used.
struct Bits<'a> {
    src: &'a [u8],
    pos: usize,
    buf: u64,
    n: u32,
    over: u32,
}

impl Bits<'_> {
    /// Fills the buffer to at least 56 bits.
    #[inline(always)]
    fn refill(&mut self) {
        if let Some(chunk) = self.src.get(self.pos..self.pos + 8) {
            let v = u64::from_le_bytes(chunk.try_into().unwrap());
            self.buf |= v << self.n;
            self.pos += ((63 - self.n) >> 3) as usize;
            self.n |= 56;
        } else {
            while self.n <= 56 {
                match self.src.get(self.pos) {
                    Some(&b) => {
                        self.buf |= (b as u64) << self.n;
                        self.pos += 1;
                    }
                    None => self.over += 1,
                }
                self.n += 8;
            }
        }
    }

    #[inline(always)]
    fn take(&mut self, count: u32) -> u32 {
        let v = (self.buf & ((1u64 << count) - 1)) as u32;
        self.buf >>= count;
        self.n -= count;
        v
    }

    /// Whether every bit taken so far was a bit of the input.
    fn sound(&self) -> bool {
        self.over * 8 <= self.n
    }
}

/// Builds the table of a canonical Huffman code from the code length of each symbol.
fn build(lengths: &[u8], bits: u32, table: &mut Vec<u32>, long_syms: &mut Vec<(u16, u16, u8)>) -> Result<(), &'static str> {
    let mut count = [0u32; 16];
    for &l in lengths {
        count[l as usize] += 1;
    }
    count[0] = 0;
    // More codes of some length than the code space has: not a prefix code.
    let mut left = 1i32;
    for &c in &count[1..] {
        left = (left << 1) - c as i32;
        if left < 0 {
            return Err("inflate: over-subscribed code");
        }
    }
    let mut next = [0u32; 16];
    let mut code = 0u32;
    for len in 1..16 {
        code = (code + count[len - 1]) << 1;
        next[len] = code;
    }
    let n_primary = 1usize << bits;
    table.clear();
    table.resize(n_primary, UNDEFINED);
    let mask = (1u32 << bits) - 1;
    long_syms.clear();
    {
        let primary = &mut table[..n_primary];
        for (sym, &l) in lengths.iter().enumerate() {
            if l == 0 {
                continue;
            }
            let l = l as u32;
            let rev = (next[l as usize].reverse_bits() >> (32 - l)) & 0x7fff;
            next[l as usize] += 1;
            if l <= bits {
                let entry = (sym as u32) << 8 | l;
                let step = 1usize << l;
                let mut i = rev as usize;
                while i < n_primary {
                    primary[i] = entry;
                    i += step;
                }
            } else {
                // Note how many bits the second table for this prefix needs.
                long_syms.push((sym as u16, rev as u16, l as u8));
                let p = (rev & mask) as usize;
                let need = l - bits;
                if primary[p] & LINK == 0 || primary[p] & 0xff < need {
                    primary[p] = LINK | need;
                }
            }
        }
    }
    if long_syms.is_empty() {
        return Ok(());
    }
    for p in 0..n_primary {
        if table[p] & LINK != 0 {
            let sub_bits = table[p] & 0xff;
            let off = table.len();
            table.resize(off + (1 << sub_bits), UNDEFINED);
            table[p] = LINK | (off as u32) << 8 | sub_bits;
        }
    }
    for &(sym, rev, l_u8) in long_syms.iter() {
        let l = l_u8 as u32;
        let rev = rev as u32;
        let link = table[(rev & mask) as usize];
        let off = ((link & !LINK) >> 8) as usize;
        let size = 1usize << (link & 0xff);
        let entry = (sym as u32) << 8 | l;
        let step = 1usize << (l - bits);
        let mut i = (rev >> bits) as usize;
        let sub = &mut table[off..off + size];
        while i < size {
            sub[i] = entry;
            i += step;
        }
    }
    Ok(())
}

/// Static Huffman tables for fixed deflate blocks (RFC 1951 §3.2.6), built once per process.
fn fixed_tables() -> &'static (Vec<u32>, Vec<u32>) {
    static FIXED: std::sync::OnceLock<(Vec<u32>, Vec<u32>)> = std::sync::OnceLock::new();
    FIXED.get_or_init(|| {
        let mut lengths = [8u8; 288];
        lengths[144..256].fill(9);
        lengths[256..280].fill(7);
        let (mut lit, mut dist, mut long_syms) = (Vec::new(), Vec::new(), Vec::new());
        build(&lengths, LIT_BITS, &mut lit, &mut long_syms).expect("valid fixed lit table");
        build(&[5u8; 30], DIST_BITS, &mut dist, &mut long_syms).expect("valid fixed dist table");
        (lit, dist)
    })
}

/// The entry of the code at the front of the buffer.
#[inline(always)]
fn lookup(table: &[u32], bits: u32, buf: u64) -> u32 {
    let e = table[(buf & ((1u64 << bits) - 1)) as usize];
    if e & LINK == 0 {
        return e;
    }
    let sub = (buf >> bits) & ((1u64 << (e & 0xff)) - 1);
    table.get(((e & !LINK) >> 8) as usize + sub as usize).copied().unwrap_or(UNDEFINED)
}

/// Reusable Huffman tables across multiple [`inflate_with`] / [`inflate_until`] calls.
#[derive(Default)]
pub(crate) struct InflateScratch {
    lit: Vec<u32>,
    dist: Vec<u32>,
    clen: Vec<u32>,
    long_syms: Vec<(u16, u16, u8)>,
}

/// Inflates `src` into `out`, which must be exactly as long as the data; returns how much was
/// written (less than `out.len()` when the stream ends early: the caller decides what that means).
pub(crate) fn inflate(src: &[u8], out: &mut [u8]) -> Result<usize, &'static str> {
    let mut scratch = InflateScratch::default();
    inflate_end_with(src, out, &mut scratch).map(|(written, _)| written)
}

/// [`inflate`], reusing `scratch` Huffman table allocations.
pub(crate) fn inflate_with(src: &[u8], out: &mut [u8], scratch: &mut InflateScratch) -> Result<usize, &'static str> {
    inflate_end_with(src, out, scratch).map(|(written, _)| written)
}

/// Inflates `src` into `out`, calling `on_progress(&out[..written])` whenever `written >= check_at`.
/// `on_progress` returns the next `check_at` offset, `0` to stop inflating early, or `usize::MAX`
/// to inflate to completion without further callbacks. Returns `(written, stopped_early)`.
pub(crate) fn inflate_until<F: FnMut(&[u8]) -> usize>(
    src: &[u8],
    out: &mut [u8],
    scratch: &mut InflateScratch,
    first_check: usize,
    mut on_progress: F,
) -> Result<(usize, bool), &'static str> {
    let (op, _, stopped) = inflate_core::<true, _>(src, out, scratch, first_check, &mut on_progress)?;
    Ok((op, stopped))
}

/// `inflate`, and also how many bytes of `src` the stream took (to the byte boundary after its
/// last block: where a zlib stream's checksum starts).
pub(crate) fn inflate_end(src: &[u8], out: &mut [u8]) -> Result<(usize, usize), &'static str> {
    let mut scratch = InflateScratch::default();
    inflate_end_with(src, out, &mut scratch)
}

fn inflate_end_with(src: &[u8], out: &mut [u8], scratch: &mut InflateScratch) -> Result<(usize, usize), &'static str> {
    let mut noop = |_: &[u8]| usize::MAX;
    let (op, end, _) = inflate_core::<false, _>(src, out, scratch, usize::MAX, &mut noop)?;
    Ok((op, end))
}

fn inflate_core<const EARLY: bool, F: FnMut(&[u8]) -> usize>(
    src: &[u8],
    out: &mut [u8],
    scratch: &mut InflateScratch,
    mut check_at: usize,
    on_progress: &mut F,
) -> Result<(usize, usize, bool), &'static str> {
    let mut b = Bits { src, pos: 0, buf: 0, n: 0, over: 0 };
    let mut op = 0usize;
    let lit = &mut scratch.lit;
    let dist = &mut scratch.dist;
    let clen = &mut scratch.clen;
    let long_syms = &mut scratch.long_syms;
    loop {
        b.refill();
        let last = b.take(1) == 1;
        match b.take(2) {
            0 => {
                // Stored: skip to the byte boundary, then LEN, ~LEN and the bytes themselves.
                b.take(b.n & 7);
                if b.n < 32 {
                    b.refill();
                }
                let len = b.take(16) as usize;
                let nlen = b.take(16) as usize;
                if len != !nlen & 0xffff || !b.sound() {
                    return Err("inflate: bad stored block");
                }
                // Give the whole bytes still in the buffer back to the input.
                b.pos -= (b.n / 8 - b.over) as usize;
                b.buf = 0;
                b.n = 0;
                b.over = 0;
                let from = b.src.get(b.pos..b.pos + len).ok_or("inflate: stored block past the end")?;
                out.get_mut(op..op + len).ok_or("inflate: more data than stated")?.copy_from_slice(from);
                b.pos += len;
                op += len;
                if EARLY && op >= check_at {
                    check_at = on_progress(&out[..op]);
                    if check_at == 0 {
                        return Ok((op, 0, true));
                    }
                }
            }
            1 => {
                let (flit, fdist) = fixed_tables();
                let (next_op, stopped) = block::<EARLY, _>(&mut b, flit, fdist, out, op, &mut check_at, on_progress)?;
                op = next_op;
                if EARLY && stopped {
                    return Ok((op, 0, true));
                }
            }
            2 => {
                let hlit = b.take(5) as usize + 257;
                let hdist = b.take(5) as usize + 1;
                let hclen = b.take(4) as usize + 4;
                if hlit > 286 || hdist > 30 {
                    return Err("inflate: too many codes");
                }
                let mut cl = [0u8; 19];
                for &i in &CLEN_ORDER[..hclen] {
                    if b.n < 3 {
                        b.refill();
                    }
                    cl[i as usize] = b.take(3) as u8;
                }
                build(&cl, CLEN_BITS, clen, long_syms)?;
                // The lengths of both codes, as one run-length coded list.
                let mut lengths = [0u8; 286 + 30];
                let mut i = 0;
                while i < hlit + hdist {
                    b.refill();
                    let e = lookup(clen, CLEN_BITS, b.buf);
                    b.take(e & 0xff);
                    let (value, repeat) = match e >> 8 {
                        s @ 0..=15 => (s as u8, 1),
                        16 if i > 0 => (lengths[i - 1], 3 + b.take(2) as usize),
                        17 => (0, 3 + b.take(3) as usize),
                        18 => (0, 11 + b.take(7) as usize),
                        // An undefined code, or a repeat with nothing before it.
                        _ => return Err("inflate: bad code length"),
                    };
                    if i + repeat > hlit + hdist {
                        return Err("inflate: code lengths overrun");
                    }
                    lengths[i..i + repeat].fill(value);
                    i += repeat;
                }
                if lengths[256] == 0 {
                    return Err("inflate: no end-of-block code");
                }
                build(&lengths[..hlit], LIT_BITS, lit, long_syms)?;
                build(&lengths[hlit..hlit + hdist], DIST_BITS, dist, long_syms)?;
                let (next_op, stopped) = block::<EARLY, _>(&mut b, lit, dist, out, op, &mut check_at, on_progress)?;
                op = next_op;
                if EARLY && stopped {
                    return Ok((op, 0, true));
                }
            }
            _ => return Err("inflate: bad block type"),
        }
        if !b.sound() {
            return Err("inflate: truncated");
        }
        if last {
            return Ok((op, b.pos - (b.n / 8 - b.over) as usize, false));
        }
    }
}

/// The symbols of one compressed block, up to its end-of-block code.
fn block<const EARLY: bool, F: FnMut(&[u8]) -> usize>(
    b: &mut Bits,
    lit: &[u32],
    dist: &[u32],
    out: &mut [u8],
    mut op: usize,
    check_at: &mut usize,
    on_progress: &mut F,
) -> Result<(usize, bool), &'static str> {
    loop {
        // 56 bits are enough for a whole length/distance pair: 15 + 5 + 15 + 13.
        b.refill();
        let mut e = lookup(lit, LIT_BITS, b.buf);
        // Literals come in runs: take up to three per refill (3 x 15 bits, and 11 left for none).
        let mut run = 0;
        while e < FIRST_NON_LITERAL {
            *out.get_mut(op).ok_or("inflate: more data than stated")? = (e >> 8) as u8;
            op += 1;
            b.take(e & 0xff);
            run += 1;
            if run == 3 {
                b.refill();
                run = 0;
            }
            e = lookup(lit, LIT_BITS, b.buf);
        }
        if EARLY && op >= *check_at {
            *check_at = on_progress(&out[..op]);
            if *check_at == 0 {
                return Ok((op, true));
            }
        }
        if run > 0 {
            b.refill();
        }
        b.take(e & 0xff);
        let sym = (e >> 8) as usize;
        if sym == 256 {
            return Ok((op, false));
        }
        let li = sym - 257;
        if li >= 29 {
            return Err("inflate: bad length code");
        }
        let len = LEN_BASE[li] as usize + b.take(LEN_EXTRA[li] as u32) as usize;
        let e = lookup(dist, DIST_BITS, b.buf);
        b.take(e & 0xff);
        let di = (e >> 8) as usize;
        if di >= 30 {
            return Err("inflate: bad distance code");
        }
        let d = DIST_BASE[di] as usize + b.take(DIST_EXTRA[di] as u32) as usize;
        if d > op {
            return Err("inflate: distance before the start");
        }
        if op + len > out.len() {
            return Err("inflate: more data than stated");
        }
        if d >= 8 && op + len + 8 <= out.len() {
            // Eight bytes at a time. The last step may write past the match, into room that what
            // follows will fill (there is at least that much left to come).
            let (mut from, mut to) = (op - d, op);
            while to < op + len {
                let chunk: [u8; 8] = out[from..from + 8].try_into().unwrap();
                out[to..to + 8].copy_from_slice(&chunk);
                from += 8;
                to += 8;
            }
        } else if d >= len {
            out.copy_within(op - d..op - d + len, op);
        } else {
            // The copy overlaps what it writes (a repeated pattern): byte by byte.
            for i in op..op + len {
                out[i] = out[i - d];
            }
        }
        op += len;
        if EARLY && op >= *check_at {
            *check_at = on_progress(&out[..op]);
            if *check_at == 0 {
                return Ok((op, true));
            }
        }
    }
}
