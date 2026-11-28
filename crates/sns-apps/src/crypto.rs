//! Deterministic classroom transformations on bytes from the virtual filesystem.
use super::*;

const MAX_INPUT: usize = 65_536;

fn invalid_key() -> Diagnostic {
    diag("crypto.invalid_key", "crypto")
}

pub(super) fn power(base: u16, mut exponent: u16, modulus: u16) -> u16 {
    let modulus = u32::from(modulus);
    let mut accumulator = 1u32;
    let mut multiplier = u32::from(base) % modulus;
    while exponent > 0 {
        if exponent & 1 == 1 {
            accumulator = (accumulator * multiplier) % modulus;
        }
        multiplier = (multiplier * multiplier) % modulus;
        exponent >>= 1;
    }
    accumulator as u16
}

fn alphabet(input: &[u8], shifts: &[u8], decrypt: bool) -> Vec<u8> {
    let mut key = shifts.iter().copied().cycle();
    input
        .iter()
        .map(|byte| {
            let first = match byte {
                b'A'..=b'Z' => b'A',
                b'a'..=b'z' => b'a',
                _ => return *byte,
            };
            let shift = key.next().unwrap();
            let offset = if decrypt { 26 - shift } else { shift };
            first + (byte - first + offset) % 26
        })
        .collect()
}

pub(super) fn signature_digest(input: &[u8], modulus: u16) -> u16 {
    let modulus = u32::from(modulus);
    input
        .iter()
        .fold(0, |sum, byte| (sum + u32::from(*byte)) % modulus) as u16
}

fn rsa_key(modulus: u16, exponent: u16) -> Result<(), Diagnostic> {
    if modulus <= 255 || exponent == 0 || exponent >= modulus {
        Err(invalid_key())
    } else {
        Ok(())
    }
}

pub(super) fn dh(prime: u16, base: u16, secret: u16) -> Result<u16, Diagnostic> {
    if prime < 5 || !(2..prime).contains(&base) || !(1..prime - 1).contains(&secret) {
        return Err(invalid_key());
    }
    if (2..=prime.isqrt()).any(|factor| prime.is_multiple_of(factor)) {
        return Err(invalid_key());
    }
    Ok(power(base, secret, prime))
}

pub(super) fn apply(operation: &CryptoOperation, input: &[u8]) -> Result<Vec<u8>, Diagnostic> {
    let max_input = if matches!(operation, CryptoOperation::Rsa { decrypt: true, .. }) {
        MAX_INPUT * 2
    } else {
        MAX_INPUT
    };
    if input.len() > max_input {
        return Err(diag("resource.limit_exceeded", "crypto_input"));
    }
    Ok(match operation {
        CryptoOperation::Caesar { shift, decrypt } => {
            if *shift > 25 {
                return Err(invalid_key());
            }
            alphabet(input, &[*shift], *decrypt)
        }
        CryptoOperation::Vigenere { key, decrypt } => {
            if key.is_empty() || key.len() > 64 || !key.bytes().all(|c| c.is_ascii_alphabetic()) {
                return Err(invalid_key());
            }
            let shifts: Vec<_> = key.bytes().map(|c| c.to_ascii_uppercase() - b'A').collect();
            alphabet(input, &shifts, *decrypt)
        }
        CryptoOperation::Xor { key_base64 } => {
            if key_base64.len() > 88 {
                return Err(invalid_key());
            }
            let key = STANDARD.decode(key_base64).map_err(|_| invalid_key())?;
            if key.is_empty() || key.len() > 64 {
                return Err(invalid_key());
            }
            input
                .iter()
                .zip(key.into_iter().cycle())
                .map(|(a, b)| a ^ b)
                .collect()
        }
        CryptoOperation::Rsa {
            modulus,
            exponent,
            decrypt,
        } => {
            rsa_key(*modulus, *exponent)?;
            if *decrypt {
                if !input.len().is_multiple_of(2) {
                    return Err(diag("crypto.invalid_input", "rsa"));
                }
                return input
                    .chunks_exact(2)
                    .map(|bytes| {
                        let value = u16::from_be_bytes([bytes[0], bytes[1]]);
                        if value >= *modulus {
                            return Err(diag("crypto.invalid_input", "rsa"));
                        }
                        u8::try_from(power(value, *exponent, *modulus))
                            .map_err(|_| diag("crypto.invalid_input", "rsa"))
                    })
                    .collect();
            }
            input
                .iter()
                .flat_map(|value| power(u16::from(*value), *exponent, *modulus).to_be_bytes())
                .collect()
        }
        CryptoOperation::DhPublic {
            prime,
            base,
            secret,
        } => dh(*prime, *base, *secret)?.to_string().into_bytes(),
        CryptoOperation::DhShared {
            prime,
            peer_public,
            secret,
        } => dh(*prime, *peer_public, *secret)?.to_string().into_bytes(),
        CryptoOperation::Sign { modulus, exponent } => {
            rsa_key(*modulus, *exponent)?;
            power(signature_digest(input, *modulus), *exponent, *modulus)
                .to_string()
                .into_bytes()
        }
        CryptoOperation::Verify {
            modulus,
            exponent,
            signature,
        } => {
            rsa_key(*modulus, *exponent)?;
            let valid = *signature < *modulus
                && signature_digest(input, *modulus) == power(*signature, *exponent, *modulus);
            valid.to_string().into_bytes()
        }
    })
}
