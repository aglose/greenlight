//! Jars and class files written by hand, for tests that need a library on a classpath.

#![allow(dead_code)]

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// A jar (stored, not deflated) of these entries.
pub fn jar(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let at = out.len() as u32;
        let crc = crc32(data);
        let head = |sig: u32, central: bool| {
            let mut h = Vec::new();
            h.extend(sig.to_le_bytes());
            if central {
                h.extend(20u16.to_le_bytes());
            }
            h.extend(20u16.to_le_bytes());
            h.extend([0u8; 6]); // flags, method (stored), time
            h.extend(0u16.to_le_bytes()); // date
            h.extend(crc.to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((name.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes());
            if central {
                h.extend([0u8; 6]); // comment length, disk, internal attributes
                h.extend(0u32.to_le_bytes()); // external attributes
                h.extend(at.to_le_bytes());
            }
            h.extend(name.as_bytes());
            h
        };
        out.extend(head(0x0403_4b50, false));
        out.extend(data);
        central.extend(head(0x0201_4b50, true));
    }
    let cd_at = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(cd_at.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

/// A public class file `name` (slashed) extending `sup` (none: `java/lang/Object` itself), with
/// these `InnerClasses` entries: (the nested class, its outer class, its simple name), public and
/// static.
pub fn class_file(name: &str, sup: Option<&str>, inner: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut pool: Vec<Vec<u8>> = Vec::new();
    let utf8 = |pool: &mut Vec<Vec<u8>>, s: &str| -> u16 {
        let mut v = vec![1u8];
        v.extend((s.len() as u16).to_be_bytes());
        v.extend(s.as_bytes());
        pool.push(v);
        pool.len() as u16
    };
    let class = |pool: &mut Vec<Vec<u8>>, at: u16| -> u16 {
        let mut v = vec![7u8];
        v.extend(at.to_be_bytes());
        pool.push(v);
        pool.len() as u16
    };
    let n = utf8(&mut pool, name);
    let this = class(&mut pool, n);
    let sup = sup.map(|s| {
        let n = utf8(&mut pool, s);
        class(&mut pool, n)
    });
    let attr = utf8(&mut pool, "InnerClasses");
    let mut entries = Vec::new();
    for (nested, outer, simple) in inner {
        let a = utf8(&mut pool, nested);
        let a = class(&mut pool, a);
        let b = utf8(&mut pool, outer);
        let b = class(&mut pool, b);
        let c = utf8(&mut pool, simple);
        entries.push((a, b, c));
    }
    let mut c = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 52];
    c.extend((pool.len() as u16 + 1).to_be_bytes());
    for e in &pool {
        c.extend(e);
    }
    c.extend([0x00, 0x21]);
    c.extend(this.to_be_bytes());
    c.extend(sup.unwrap_or(0).to_be_bytes());
    c.extend([0, 0, 0, 0, 0, 0]); // interfaces, fields, methods
    if entries.is_empty() {
        c.extend([0, 0]);
    } else {
        c.extend(1u16.to_be_bytes());
        c.extend(attr.to_be_bytes());
        c.extend((2 + 8 * entries.len() as u32).to_be_bytes());
        c.extend((entries.len() as u16).to_be_bytes());
        for (a, b, n) in entries {
            for x in [a, b, n, 0x0009] {
                c.extend(x.to_be_bytes());
            }
        }
    }
    c
}

