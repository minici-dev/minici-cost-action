//! Std-only Ed25519 verification (RFC 8032, verify path only) for signed pricing catalogs.
//!
//! Zero external crates, matching the rest of the CLI. SHA-512 round constants are derived
//! from the first primes (FIPS 180-4); the derivation is pinned by `sha512_matches_known_digests`.
//! Only verification is implemented: the signing key never leaves the worker.

const SHA512_K: [u64; 80] = [
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc, 0x3956c25bf348b538,
    0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118, 0xd807aa98a3030242, 0x12835b0145706fbe,
    0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2, 0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235,
    0xc19bf174cf692694, 0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5, 0x983e5152ee66dfab,
    0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4, 0xc6e00bf33da88fc2, 0xd5a79147930aa725,
    0x06ca6351e003826f, 0x142929670a0e6e70, 0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed,
    0x53380d139d95b3df, 0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30, 0xd192e819d6ef5218,
    0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8, 0x19a4c116b8d2d0c8, 0x1e376c085141ab53,
    0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8, 0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373,
    0x682e6ff3d6b2b8a3, 0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b, 0xca273eceea26619c,
    0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178, 0x06f067aa72176fba, 0x0a637dc5a2c898a6,
    0x113f9804bef90dae, 0x1b710b35131c471b, 0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc,
    0x431d67c49c100d4c, 0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
];
const SHA512_H0: [u64; 8] = [
    0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
    0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
];

/// SHA-512 digest (FIPS 180-4).
pub fn sha512(data: &[u8]) -> [u8; 64] {
    let mut h = SHA512_H0;
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u128) * 8;
    msg.push(0x80);
    while msg.len() % 128 != 112 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for block in msg.chunks(128) {
        let mut w = [0u64; 80];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            *word = u64::from_be_bytes(block[i * 8..i * 8 + 8].try_into().unwrap());
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(SHA512_K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 64];
    for (i, word) in h.iter().enumerate() {
        out[i * 8..i * 8 + 8].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Lowercase hex encoding.
pub fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Hex decoding; `None` on odd length or non-hex characters.
pub fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

// ---- Field arithmetic mod p = 2^255 - 19 on little-endian [u64; 4] limbs ----

type Fe = [u64; 4];
const P: Fe = [0xffff_ffff_ffff_ffed, u64::MAX, u64::MAX, 0x7fff_ffff_ffff_ffff];
/// Group order L = 2^252 + 27742317777372353535851937790883648493.
const L: Fe = [0x5812_631a_5cf5_d3ed, 0x14de_f9de_a2f7_9cd6, 0, 0x1000_0000_0000_0000];
const EXP_INV: Fe = [0xffff_ffff_ffff_ffeb, u64::MAX, u64::MAX, 0x7fff_ffff_ffff_ffff]; // p - 2
const EXP_SQRT: Fe = [0xffff_ffff_ffff_fffd, u64::MAX, u64::MAX, 0x0fff_ffff_ffff_ffff]; // (p - 5) / 8
const EXP_SQRT_M1: Fe = [0xffff_ffff_ffff_fffb, u64::MAX, u64::MAX, 0x1fff_ffff_ffff_ffff]; // (p - 1) / 4

fn ge(a: &Fe, b: &Fe) -> bool {
    for i in (0..4).rev() {
        if a[i] != b[i] {
            return a[i] > b[i];
        }
    }
    true
}

fn raw_add(a: &Fe, b: &Fe) -> (Fe, bool) {
    let mut out = [0u64; 4];
    let mut carry = 0u128;
    for i in 0..4 {
        let cur = a[i] as u128 + b[i] as u128 + carry;
        out[i] = cur as u64;
        carry = cur >> 64;
    }
    (out, carry != 0)
}

fn raw_sub(a: &Fe, b: &Fe) -> (Fe, bool) {
    let mut out = [0u64; 4];
    let mut borrow = 0u64;
    for i in 0..4 {
        let (d1, b1) = a[i].overflowing_sub(b[i]);
        let (d2, b2) = d1.overflowing_sub(borrow);
        out[i] = d2;
        borrow = (b1 | b2) as u64;
    }
    (out, borrow != 0)
}

fn fe_reduce(mut a: Fe) -> Fe {
    while ge(&a, &P) {
        a = raw_sub(&a, &P).0;
    }
    a
}

fn fe_add(a: &Fe, b: &Fe) -> Fe {
    let (mut s, mut carry) = raw_add(a, b);
    // 2^256 == 38 (mod p); fold any overflow back in.
    while carry {
        let (t, c) = raw_add(&s, &[38, 0, 0, 0]);
        s = t;
        carry = c;
    }
    fe_reduce(s)
}

fn fe_sub(a: &Fe, b: &Fe) -> Fe {
    let (d, borrow) = raw_sub(a, b);
    if borrow {
        fe_reduce(raw_add(&d, &P).0)
    } else {
        fe_reduce(d)
    }
}

fn fe_neg(a: &Fe) -> Fe {
    fe_sub(&[0; 4], a)
}

fn fe_mul(a: &Fe, b: &Fe) -> Fe {
    let mut t = [0u64; 8];
    for i in 0..4 {
        let mut carry = 0u128;
        for j in 0..4 {
            let cur = t[i + j] as u128 + (a[i] as u128) * (b[j] as u128) + carry;
            t[i + j] = cur as u64;
            carry = cur >> 64;
        }
        t[i + 4] = carry as u64;
    }
    // value = lo + hi * 2^256 == lo + 38 * hi (mod p)
    let mut r = [0u64; 4];
    let mut carry = 0u128;
    for i in 0..4 {
        let cur = t[i] as u128 + 38 * (t[i + 4] as u128) + carry;
        r[i] = cur as u64;
        carry = cur >> 64;
    }
    let mut extra = carry * 38;
    for limb in r.iter_mut() {
        if extra == 0 {
            break;
        }
        let cur = *limb as u128 + extra;
        *limb = cur as u64;
        extra = cur >> 64;
    }
    fe_reduce(r)
}

fn fe_pow(base: &Fe, exp: &Fe) -> Fe {
    let mut acc: Fe = [1, 0, 0, 0];
    for i in (0..256).rev() {
        acc = fe_mul(&acc, &acc);
        if (exp[i / 64] >> (i % 64)) & 1 == 1 {
            acc = fe_mul(&acc, base);
        }
    }
    acc
}

fn fe_inv(a: &Fe) -> Fe {
    fe_pow(a, &EXP_INV)
}

fn fe_from_u64(v: u64) -> Fe {
    [v, 0, 0, 0]
}

fn fe_from_bytes(b: &[u8; 32]) -> Fe {
    let mut out = [0u64; 4];
    for (i, limb) in out.iter_mut().enumerate() {
        *limb = u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap());
    }
    out
}

fn fe_to_bytes(a: &Fe) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (i, limb) in a.iter().enumerate() {
        out[i * 8..i * 8 + 8].copy_from_slice(&limb.to_le_bytes());
    }
    out
}

// ---- Edwards curve -2x^2 + y^2 = 1 + d x^2 y^2 (extended coordinates X, Y, Z, T) ----

type Point = [Fe; 4];

fn curve_d() -> Fe {
    fe_mul(&fe_neg(&fe_from_u64(121665)), &fe_inv(&fe_from_u64(121666)))
}

fn sqrt_m1() -> Fe {
    fe_pow(&fe_from_u64(2), &EXP_SQRT_M1)
}

fn identity() -> Point {
    [[0; 4], [1, 0, 0, 0], [1, 0, 0, 0], [0; 4]]
}

fn point_add(p: &Point, q: &Point) -> Point {
    let d2 = fe_add(&curve_d(), &curve_d());
    let a = fe_mul(&fe_sub(&p[1], &p[0]), &fe_sub(&q[1], &q[0]));
    let b = fe_mul(&fe_add(&p[1], &p[0]), &fe_add(&q[1], &q[0]));
    let c = fe_mul(&fe_mul(&p[3], &d2), &q[3]);
    let d = fe_mul(&fe_add(&p[2], &p[2]), &q[2]);
    let (e, f) = (fe_sub(&b, &a), fe_sub(&d, &c));
    let (g, h) = (fe_add(&d, &c), fe_add(&b, &a));
    [fe_mul(&e, &f), fe_mul(&g, &h), fe_mul(&f, &g), fe_mul(&e, &h)]
}

fn scalar_mul(scalar: &[u8; 32], p: &Point) -> Point {
    let mut acc = identity();
    for i in (0..256).rev() {
        acc = point_add(&acc, &acc);
        if (scalar[i / 8] >> (i % 8)) & 1 == 1 {
            acc = point_add(&acc, p);
        }
    }
    acc
}

fn compress(p: &Point) -> [u8; 32] {
    let zi = fe_inv(&p[2]);
    let x = fe_mul(&p[0], &zi);
    let y = fe_mul(&p[1], &zi);
    let mut out = fe_to_bytes(&y);
    out[31] |= ((x[0] & 1) as u8) << 7;
    out
}

fn decompress(bytes: &[u8; 32]) -> Option<Point> {
    let sign = bytes[31] >> 7;
    let mut y_bytes = *bytes;
    y_bytes[31] &= 0x7f;
    let y = fe_from_bytes(&y_bytes);
    if ge(&y, &P) {
        return None;
    }
    let one = fe_from_u64(1);
    let yy = fe_mul(&y, &y);
    let u = fe_sub(&yy, &one);
    let v = fe_add(&fe_mul(&curve_d(), &yy), &one);
    let v3 = fe_mul(&fe_mul(&v, &v), &v);
    let v7 = fe_mul(&fe_mul(&v3, &v3), &v);
    let mut x = fe_mul(&fe_mul(&u, &v3), &fe_pow(&fe_mul(&u, &v7), &EXP_SQRT));
    let vxx = fe_mul(&v, &fe_mul(&x, &x));
    if vxx != fe_reduce(u) {
        if vxx != fe_neg(&u) {
            return None;
        }
        x = fe_mul(&x, &sqrt_m1());
    }
    if x == [0; 4] && sign == 1 {
        return None;
    }
    if (x[0] & 1) as u8 != sign {
        x = fe_neg(&x);
    }
    Some([x, y, one, fe_mul(&x, &y)])
}

fn base_point() -> Point {
    // B has y = 4/5 and the even (positive) x.
    let y = fe_mul(&fe_from_u64(4), &fe_inv(&fe_from_u64(5)));
    decompress(&fe_to_bytes(&y)).expect("RFC 8032 base point decodes")
}

// ---- Scalars mod L ----

fn scalar_is_canonical(s: &[u8; 32]) -> bool {
    !ge(&fe_from_bytes(s), &L)
}

/// Reduce a little-endian integer of any width modulo L; returns 32 LE bytes.
fn scalar_reduce(bytes: &[u8]) -> [u8; 32] {
    let mut r: Fe = [0; 4];
    for i in (0..bytes.len() * 8).rev() {
        let bit = ((bytes[i / 8] >> (i % 8)) & 1) as u64;
        // r = 2r + bit. Since r < L < 2^253, 2r + 1 < 2^254 never overflows 256 bits.
        for k in (1..4).rev() {
            r[k] = (r[k] << 1) | (r[k - 1] >> 63);
        }
        r[0] = (r[0] << 1) | bit;
        if ge(&r, &L) {
            r = raw_sub(&r, &L).0;
        }
    }
    fe_to_bytes(&r)
}

/// Verify an Ed25519 signature over `msg` with the 32-byte public key.
pub fn verify(public_key: &[u8; 32], msg: &[u8], signature: &[u8; 64]) -> bool {
    let r_bytes: [u8; 32] = signature[..32].try_into().unwrap();
    let s_bytes: [u8; 32] = signature[32..].try_into().unwrap();
    if !scalar_is_canonical(&s_bytes) {
        return false;
    }
    let a = match decompress(public_key) {
        Some(p) => p,
        None => return false,
    };
    let mut hash_input = Vec::with_capacity(64 + msg.len());
    hash_input.extend_from_slice(&r_bytes);
    hash_input.extend_from_slice(public_key);
    hash_input.extend_from_slice(msg);
    let k = scalar_reduce(&sha512(&hash_input));
    // Check [S]B - [k]A == R by comparing encodings of [S]B + [k](-A) and R.
    let neg_a: Point = [fe_neg(&a[0]), a[1], a[2], fe_neg(&a[3])];
    let lhs = point_add(&scalar_mul(&s_bytes, &base_point()), &scalar_mul(&k, &neg_a));
    compress(&lhs) == r_bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhex<const N: usize>(s: &str) -> [u8; N] {
        hex_decode(s).unwrap().try_into().unwrap()
    }

    #[test]
    fn sha512_matches_known_digests() {
        assert_eq!(
            hex_encode(&sha512(b"")),
            "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
        );
        assert_eq!(
            hex_encode(&sha512(b"abc")),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
        // 112 bytes forces a second padding block.
        assert_eq!(
            hex_encode(&sha512(&[b'a'; 112])),
            "c01d080efd492776a1c43bd23dd99d0a2e626d481e16782e75d54c2503b5dc32bd05f0f1ba33e568b88fd2d970929b719ecbb152f58f130a407c8830604b70ca"
        );
    }

    #[test]
    fn rfc8032_test1_empty_message_verifies() {
        let pk: [u8; 32] = unhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
        let sig: [u8; 64] = unhex(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        );
        assert!(verify(&pk, b"", &sig));
        assert!(!verify(&pk, b"x", &sig));
    }

    #[test]
    fn rfc8032_test2_one_byte_message_verifies() {
        let pk: [u8; 32] = unhex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c");
        let sig: [u8; 64] = unhex(
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        );
        assert!(verify(&pk, &[0x72], &sig));
    }

    #[test]
    fn rejects_tampered_and_noncanonical_signatures() {
        let pk: [u8; 32] = unhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
        let mut sig: [u8; 64] = unhex(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        );
        sig[40] ^= 0x01; // flip a bit inside S
        assert!(!verify(&pk, b"", &sig));
        let mut sig2: [u8; 64] = unhex(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        );
        sig2[0] ^= 0x01; // flip a bit inside R
        assert!(!verify(&pk, b"", &sig2));
    }

    #[test]
    fn base_point_is_on_curve_and_has_order_l() {
        let b = base_point();
        assert_eq!(compress(&b), unhex::<32>("5866666666666666666666666666666666666666666666666666666666666666"));
        let l_bytes = fe_to_bytes(&L);
        assert_eq!(compress(&scalar_mul(&l_bytes, &b)), compress(&identity()));
    }
}
