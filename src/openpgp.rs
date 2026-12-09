//! Checks a detached OpenPGP signature (RFC 4880, version 4) made with a pinned
//! RSA key: just what yt-dlp's signed list of checksums needs. Anything else is refused.
use ring::{digest, signature};

/// The keys trusted, by fingerprint, each as its makers publish it (binary, as
/// `gpg --dearmor` gives it). A new key is one more line.
const KEYS: &[(&str, &[u8])] = &[
    // yt-dlp's signing key (Simon Sawicki): public.key in github.com/yt-dlp/yt-dlp
    ("AC0CBBE6848D6A873464AF4E57CF65933B5A7581", include_bytes!("../assets/keys/yt-dlp.gpg")),
];

/// Ok when `sig` is one good signature over `data` by a trusted key.
pub fn verify(data: &[u8], sig: &[u8]) -> Result<(), &'static str> {
    check(KEYS, data, sig)
}

fn check(keys: &[(&str, &[u8])], data: &[u8], sig: &[u8]) -> Result<(), &'static str> {
    let mut rest = sig;
    let (tag, body) = packet(&mut rest)?;
    if tag != 2 || !rest.is_empty() {
        return Err("not one signature");
    }
    let mut b = body;
    let head = take(&mut b, 4)?;
    if head[0] != 4 {
        return Err("not version 4");
    }
    if head[1] != 0 {
        return Err("not a signature of a file");
    }
    if head[2] != 1 {
        return Err("not RSA");
    }
    let (alg, hash) = match head[3] {
        8 => (&signature::RSA_PKCS1_2048_8192_SHA256, &digest::SHA256),
        10 => (&signature::RSA_PKCS1_2048_8192_SHA512, &digest::SHA512),
        _ => return Err("not SHA-256 or SHA-512"),
    };
    let n = num(&mut b, 2)?;
    let mut subs = take(&mut b, n)?;
    // what is signed besides the data: the fields so far and the signed subpackets
    let signed = &body[..6 + n];
    let n = num(&mut b, 2)?;
    // not signed, so not read
    take(&mut b, n)?;
    let left = take(&mut b, 2)?;
    let value = mpi(&mut b)?;
    if !b.is_empty() {
        return Err("extra bytes in the signature");
    }
    let mut issuer = None;
    while !subs.is_empty() {
        let n = match num(&mut subs, 1)? {
            n @ 0..=191 => n,
            n @ 192..=254 => ((n - 192) << 8) + num(&mut subs, 1)? + 192,
            _ => num(&mut subs, 4)?,
        };
        let (&t, v) = take(&mut subs, n)?.split_first().ok_or("empty subpacket")?;
        match t & 0x7f {
            33 if issuer.is_none() => issuer = Some(v),
            33 => return Err("two issuers"),
            // the time it was made
            2 => {}
            _ if t & 0x80 != 0 => return Err("unknown critical subpacket"),
            _ => {}
        }
    }
    let fpr = issuer.and_then(|v| v.strip_prefix(&[4])).ok_or("no issuer fingerprint")?;
    let (_, key) = keys.iter().find(|(f, _)| hex(fpr) == *f).ok_or("not a trusted key")?;
    let (n, e) = rsa(key)?;
    // RFC 4880 5.2.4: the data, the signed part, then 4, 0xff and that part's length
    let mut msg = [data, signed, &[4, 0xff]].concat();
    msg.extend((signed.len() as u32).to_be_bytes());
    if digest::digest(hash, &msg).as_ref()[..2] != *left {
        return Err("the hash does not match");
    }
    // as long as the key
    let pad = n.len().checked_sub(value.len()).ok_or("signature too long")?;
    let mut s = vec![0; pad];
    s.extend(value);
    signature::RsaPublicKeyComponents { n, e }.verify(alg, &msg, &s).map_err(|_| "the signature does not match")
}

/// A version 4 RSA key's modulus and exponent, from its first packet.
fn rsa(key: &[u8]) -> Result<(&[u8], &[u8]), &'static str> {
    let mut rest = key;
    let (tag, mut b) = packet(&mut rest)?;
    let head = take(&mut b, 6)?;
    if tag != 6 || head[0] != 4 || head[5] != 1 {
        return Err("not a version 4 RSA key");
    }
    Ok((mpi(&mut b)?, mpi(&mut b)?))
}
/// The next packet's tag and body; its length in the old or the new form, but not in parts.
fn packet<'a>(b: &mut &'a [u8]) -> Result<(u8, &'a [u8]), &'static str> {
    let h = num(b, 1)? as u8;
    let (tag, n) = match h {
        0..=0x7f => return Err("not OpenPGP"),
        0x80..=0xbf => {
            let n = match h & 3 {
                0 => num(b, 1)?,
                1 => num(b, 2)?,
                2 => num(b, 4)?,
                _ => return Err("no length"),
            };
            ((h >> 2) & 0xf, n)
        }
        _ => {
            let n = match num(b, 1)? {
                n @ 0..=191 => n,
                n @ 192..=223 => ((n - 192) << 8) + num(b, 1)? + 192,
                255 => num(b, 4)?,
                _ => return Err("length in parts"),
            };
            (h & 0x3f, n)
        }
    };
    Ok((tag, take(b, n)?))
}
fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8], &'static str> {
    if b.len() < n {
        return Err("cut short");
    }
    let (h, t) = b.split_at(n);
    *b = t;
    Ok(h)
}
/// A big-endian number of `n` bytes.
fn num(b: &mut &[u8], n: usize) -> Result<usize, &'static str> {
    Ok(take(b, n)?.iter().fold(0, |a, &x| (a << 8) | x as usize))
}
/// A number: its length in bits, counted from the first bit set, then its bytes.
fn mpi<'a>(b: &mut &'a [u8]) -> Result<&'a [u8], &'static str> {
    let bits = num(b, 2)?;
    let v = take(b, bits.div_ceil(8))?;
    match v.first() {
        Some(&x) if x != 0 && bits % 8 == (8 - x.leading_zeros() as usize) % 8 => Ok(v),
        _ => Err("bad number"),
    }
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    // yt-dlp 2026.12.06's list and its signature, as published; a throwaway key
    // ("Pelican Down test key (not trusted)", made with gpg) and its signatures
    // over the same list, with SHA-512 and SHA-256
    const SUMS: &[u8] = include_bytes!("testdata/SHA2-256SUMS");
    const SIG: &[u8] = include_bytes!("testdata/SHA2-256SUMS.sig");
    const OTHER: &[u8] = include_bytes!("testdata/other-key.gpg");
    const OTHER_FPR: &str = "4AE48F682AA5FDC13E55FB9CCE43EF704047FBAD";
    const OTHER_SIG: &[u8] = include_bytes!("testdata/SHA2-256SUMS.other.sig");
    const OTHER_SIG256: &[u8] = include_bytes!("testdata/SHA2-256SUMS.other-sha256.sig");
    const YT: &str = "AC0CBBE6848D6A873464AF4E57CF65933B5A7581";

    /// A version 4 key's fingerprint: SHA-1 over 0x99, the length and the key packet.
    fn fingerprint(key: &[u8]) -> String {
        let mut b = key;
        let (tag, body) = packet(&mut b).unwrap();
        assert_eq!(tag, 6);
        let v = [&[0x99][..], &(body.len() as u16).to_be_bytes(), body].concat();
        hex(digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, &v).as_ref())
    }
    /// The signature with one byte changed.
    fn with(i: usize, x: u8) -> Vec<u8> {
        let mut v = SIG.to_vec();
        v[i] = x;
        v
    }
    #[test]
    fn keys() {
        assert_eq!(KEYS[0].0, YT);
        for (f, k) in KEYS {
            assert_eq!(fingerprint(k), *f);
            assert!(rsa(k).is_ok());
        }
        assert_eq!(fingerprint(OTHER), OTHER_FPR);
    }
    #[test]
    fn good() {
        assert_eq!(verify(SUMS, SIG), Ok(()));
        // the same packet with new-format lengths of 5 and 2 bytes
        let mut b = SIG;
        let (_, body) = packet(&mut b).unwrap();
        let five = [&[0xc2, 0xff][..], &(body.len() as u32).to_be_bytes(), body].concat();
        assert_eq!(verify(SUMS, &five), Ok(()));
        let l = body.len() - 192;
        let two = [&[0xc2, (l >> 8) as u8 + 192, l as u8][..], body].concat();
        assert_eq!(verify(SUMS, &two), Ok(()));
        // another key's, SHA-512 and SHA-256
        assert_eq!(check(&[(OTHER_FPR, OTHER)], SUMS, OTHER_SIG), Ok(()));
        assert_eq!(check(&[(OTHER_FPR, OTHER)], SUMS, OTHER_SIG256), Ok(()));
    }
    #[test]
    fn changed_list() {
        for i in [0, SUMS.len() / 2, SUMS.len() - 1] {
            let mut d = SUMS.to_vec();
            d[i] ^= 1;
            assert!(verify(&d, SIG).is_err());
            assert!(check(&[(OTHER_FPR, OTHER)], &d, OTHER_SIG256).is_err());
        }
        assert!(verify(&SUMS[..SUMS.len() - 1], SIG).is_err());
        assert!(verify(&[SUMS, b"\n"].concat(), SIG).is_err());
        assert!(verify(b"", SIG).is_err());
    }
    #[test]
    fn changed_signature() {
        // every bit counts, but for the subpackets outside the signed part
        let hashed = 3 + 6 + u16::from_be_bytes([SIG[7], SIG[8]]) as usize;
        let free = hashed + 2..hashed + 2 + u16::from_be_bytes([SIG[hashed], SIG[hashed + 1]]) as usize;
        assert_eq!(free, 40..50);
        for i in (0..SIG.len()).filter(|i| !free.contains(i)) {
            for bit in 0..8 {
                assert!(verify(SUMS, &with(i, SIG[i] ^ (1 << bit))).is_err(), "byte {i} bit {bit}");
            }
        }
    }
    #[test]
    fn other_key() {
        // signed by a key not on the list
        assert_eq!(verify(SUMS, OTHER_SIG), Err("not a trusted key"));
        assert_eq!(verify(SUMS, OTHER_SIG256), Err("not a trusted key"));
        // a fingerprint on the list, but another key's numbers
        assert!(check(&[(YT, OTHER)], SUMS, SIG).is_err());
        assert_eq!(check(&[(OTHER_FPR, KEYS[0].1)], SUMS, OTHER_SIG), Err("the signature does not match"));
    }
    #[test]
    fn strict() {
        // body starts at 3: version, type, key and hash
        assert_eq!(verify(SUMS, &with(3, 3)), Err("not version 4"));
        assert_eq!(verify(SUMS, &with(4, 1)), Err("not a signature of a file"));
        assert_eq!(verify(SUMS, &with(5, 17)), Err("not RSA"));
        assert_eq!(verify(SUMS, &with(6, 2)), Err("not SHA-256 or SHA-512"));
        // the issuer subpacket (type 33 at 10) turned into another kind
        assert_eq!(verify(SUMS, &with(10, 100)), Err("no issuer fingerprint"));
        // the time (type 2 at 33) turned into a critical one not known
        assert_eq!(verify(SUMS, &with(33, 0x80 | 3)), Err("unknown critical subpacket"));
        assert_eq!(verify(SUMS, &SIG[..SIG.len() - 1]), Err("cut short"));
        assert_eq!(verify(SUMS, &[SIG, &[0]].concat()), Err("not one signature"));
        assert_eq!(verify(SUMS, &[SIG, SIG].concat()), Err("not one signature"));
        assert_eq!(verify(SUMS, b""), Err("cut short"));
        assert_eq!(verify(SUMS, &SIG[3..]), Err("not OpenPGP"));
        // a key packet where the signature should be
        assert_eq!(verify(SUMS, KEYS[0].1), Err("not one signature"));
        // a length in parts
        assert_eq!(verify(SUMS, &[&[0xc2, 0xe0][..], &SIG[3..]].concat()), Err("length in parts"));
    }
}
