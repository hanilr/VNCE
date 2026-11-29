//! Standard base64 encoding (RFC 4648, with padding).

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Appends the base64 encoding of `data` to `out`.
pub fn encode_into(data: &[u8], out: &mut Vec<u8>) {
    let symbol = |index: u32| ALPHABET[(index & 0x3f) as usize];
    // Whole groups of three bytes are written into room made up front (no growing or
    // length checks per byte, which made this several times slower); the last one or two
    // bytes get padding.
    let whole = data.chunks_exact(3);
    let rest = whole.remainder();
    let start = out.len();
    out.resize(start + data.len() / 3 * 4, 0);
    for (chunk, symbols) in whole.zip(out[start..].chunks_exact_mut(4)) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2]);
        symbols.copy_from_slice(&[symbol(n >> 18), symbol(n >> 12), symbol(n >> 6), symbol(n)]);
    }
    if !rest.is_empty() {
        let b = [rest[0], rest.get(1).copied().unwrap_or(0), 0];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8);
        out.extend_from_slice(&[
            symbol(n >> 18),
            symbol(n >> 12),
            if rest.len() > 1 { symbol(n >> 6) } else { b'=' },
            b'=',
        ]);
    }
}

/// The base64 encoding of `data`.
#[must_use]
#[cfg(test)]
pub fn encode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_into(data, &mut out);
    out
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    reason = "test-only decoder; values fit by construction"
)]
pub(crate) fn decode(text: &[u8]) -> Vec<u8> {
    let value = |c: u8| ALPHABET.iter().position(|&a| a == c).map(|p| p as u32);
    let mut out = Vec::new();
    for chunk in text.chunks(4) {
        let mut n = 0u32;
        let mut count: usize = 0;
        for &c in chunk {
            if let Some(v) = value(c) {
                n = (n << 6) | v;
                count += 1;
            }
        }
        n <<= 6 * (4 - count);
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..count.saturating_sub(1)]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc_4648_vectors() {
        for (input, output) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(encode(input.as_bytes()), output.as_bytes());
            assert_eq!(decode(output.as_bytes()), input.as_bytes());
        }
        let all: Vec<u8> = (0..=255).collect();
        assert_eq!(decode(&encode(&all)), all);
    }

    #[test]
    fn base64_round_trips() {
        // Pseudo-random lengths and bytes from a small linear congruential generator.
        let mut state = 5_u32;
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state >> 8
        };
        for _ in 0..500 {
            let len = next() % 100;
            let data: Vec<u8> = (0..len).map(|_| next().to_le_bytes()[0]).collect();
            let encoded = encode(&data);
            assert_eq!(encoded.len(), data.len().div_ceil(3) * 4);
            assert_eq!(decode(&encoded), data);
        }
    }

    #[test]
    fn appends_after_existing_bytes() {
        for len in 0..10 {
            let data: Vec<u8> = (0..len).map(|i: u8| i.wrapping_mul(37)).collect();
            let mut out = b"head:".to_vec();
            encode_into(&data, &mut out);
            assert_eq!(&out[..5], b"head:");
            assert_eq!(out.len(), 5 + data.len().div_ceil(3) * 4);
            assert_eq!(decode(&out[5..]), data);
        }
    }
}
