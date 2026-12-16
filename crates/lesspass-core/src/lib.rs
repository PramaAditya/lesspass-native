//! LessPass v2 deterministic password generation in pure Rust.
//!
//! The derivation matches the reference LessPass v2 implementation byte for byte:
//!
//! 1. Derive a 32-byte key with PBKDF2-HMAC-SHA256 (`100_000` iterations, `site + login + hex(counter)`
//!    as the salt) and hex-encode it into the starting entropy.
//! 2. Treat the entropy as an arbitrary-precision integer and repeatedly divide it by the size of the
//!    active character set to pick password characters.
//! 3. Place one character from each enabled character class pseudo-randomly inside the result.
//!
//! Nothing here performs I/O or stores state.

use std::fmt;

use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// Smallest password length accepted by LessPass (`6`).
pub const MIN_LENGTH: u8 = 6;
/// Largest password length accepted by LessPass (`35`).
pub const MAX_LENGTH: u8 = 35;
/// Default password length (`16`).
pub const DEFAULT_LENGTH: u8 = 16;
/// Default password counter (`1`).
pub const DEFAULT_COUNTER: u32 = 1;
/// PBKDF2 iteration count required by LessPass v2.
pub const ITERATIONS: u32 = 100_000;
/// Derived key length in bytes.
pub const KEY_LEN: usize = 32;

/// Lowercase character subset (`a-z`).
pub const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";
/// Uppercase character subset (`A-Z`).
pub const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// Digit character subset (`0-9`).
pub const DIGITS: &str = "0123456789";
/// Symbol character subset used by LessPass.
pub const SYMBOLS: &str = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";

/// Inputs that determine a LessPass v2 password.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub site: String,
    pub login: String,
    pub length: u8,
    pub counter: u32,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            site: String::new(),
            login: String::new(),
            length: DEFAULT_LENGTH,
            counter: DEFAULT_COUNTER,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
        }
    }
}

/// Reasons a profile cannot be generated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Password length is outside [`MIN_LENGTH`]..=[`MAX_LENGTH`].
    InvalidLength(u8),
    /// Counter must be at least `1`.
    InvalidCounter,
    /// At least one of the four character classes must be enabled.
    NoCharacterClass,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidLength(length) => {
                write!(f, "length must be between {MIN_LENGTH} and {MAX_LENGTH} (got {length})")
            }
            Error::InvalidCounter => write!(f, "counter must be at least 1"),
            Error::NoCharacterClass => write!(f, "at least one character class must be enabled"),
        }
    }
}

impl std::error::Error for Error {}

/// Validate a profile before generation.
pub fn validate(profile: &Profile) -> Result<(), Error> {
    if !(MIN_LENGTH..=MAX_LENGTH).contains(&profile.length) {
        return Err(Error::InvalidLength(profile.length));
    }
    if profile.counter == 0 {
        return Err(Error::InvalidCounter);
    }
    if active_sets(profile).is_empty() {
        return Err(Error::NoCharacterClass);
    }
    Ok(())
}

/// Build the LessPass salt: `site + login + lowercase hexadecimal counter` (no leading zeros).
pub fn salt(site: &str, login: &str, counter: u32) -> String {
    let mut out = String::with_capacity(site.len() + login.len() + 8);
    out.push_str(site);
    out.push_str(login);
    out.push_str(&format!("{counter:x}"));
    out
}

/// Generate the deterministic password for `profile` and `master_password`.
pub fn generate(profile: &Profile, master_password: &str) -> Result<String, Error> {
    validate(profile)?;

    let rules = active_sets(profile);
    let mut set_of_characters = String::new();
    for set in &rules {
        set_of_characters.push_str(set);
    }

    let salt = salt(&profile.site, &profile.login, profile.counter);
    let key = pbkdf2_hmac_sha256(master_password.as_bytes(), salt.as_bytes(), ITERATIONS);
    let mut entropy = BigUint::from_hex(&to_hex(&key));

    let generated = consume_entropy(
        String::new(),
        &mut entropy,
        &set_of_characters,
        profile.length as usize - rules.len(),
    );
    let one_char_per_rule = one_char_per_rule(&mut entropy, &rules);
    Ok(insert_pseudo_randomly(generated, &mut entropy, &one_char_per_rule))
}

fn active_sets(profile: &Profile) -> Vec<&'static str> {
    let mut sets = Vec::with_capacity(4);
    if profile.lowercase {
        sets.push(LOWERCASE);
    }
    if profile.uppercase {
        sets.push(UPPERCASE);
    }
    if profile.digits {
        sets.push(DIGITS);
    }
    if profile.symbols {
        sets.push(SYMBOLS);
    }
    sets
}

fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; KEY_LEN] {
    debug_assert!(iterations >= 1);

    let prf = |data: &[u8]| -> [u8; KEY_LEN] {
        let mut mac = HmacSha256::new_from_slice(password).expect("HMAC accepts any key length");
        mac.update(data);
        let mut out = [0u8; KEY_LEN];
        out.copy_from_slice(&mac.finalize().into_bytes());
        out
    };

    // dkLen == hLen (32 bytes), so PBKDF2 produces exactly one block: T_1.
    let mut salt_block = Vec::with_capacity(salt.len() + 4);
    salt_block.extend_from_slice(salt);
    salt_block.extend_from_slice(&1u32.to_be_bytes());

    let mut u = prf(&salt_block);
    let mut out = u;
    for _ in 1..iterations {
        u = prf(&u);
        for (acc, byte) in out.iter_mut().zip(u.iter()) {
            *acc ^= *byte;
        }
    }
    out
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Minimal arbitrary-precision non-negative integer stored big-endian with no leading zeros.
/// The only arithmetic needed by LessPass is division by small character-set sizes (<= 94).
struct BigUint {
    /// Big-endian bytes; empty means zero.
    bytes: Vec<u8>,
}

impl BigUint {
    fn from_hex(hex: &str) -> Self {
        debug_assert_eq!(hex.len() % 2, 0);
        let raw = hex.as_bytes();
        let mut bytes = Vec::with_capacity(raw.len() / 2);
        let mut i = 0;
        while i + 1 < raw.len() {
            let hi = hex_digit(raw[i]);
            let lo = hex_digit(raw[i + 1]);
            bytes.push((hi << 4) | lo);
            i += 2;
        }
        Self::from_bytes(bytes)
    }

    fn from_bytes(mut bytes: Vec<u8>) -> Self {
        let first = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len());
        bytes.drain(..first);
        Self { bytes }
    }

    /// Divide in place by `divisor` and return the remainder.
    fn div_rem(&mut self, divisor: u32) -> u32 {
        assert!(divisor > 0, "division by zero");
        let d = u64::from(divisor);
        let mut rem = 0u64;
        for byte in &mut self.bytes {
            let cur = rem * 256 + u64::from(*byte);
            *byte = (cur / d) as u8;
            rem = cur % d;
        }
        let first = self.bytes.iter().position(|&b| b != 0).unwrap_or(self.bytes.len());
        self.bytes.drain(..first);
        rem as u32
    }
}

fn hex_digit(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'f' => byte - b'a' + 10,
        b'A'..=b'F' => byte - b'A' + 10,
        _ => panic!("invalid hexadecimal digit"),
    }
}

fn consume_entropy(mut password: String, entropy: &mut BigUint, set: &str, max_len: usize) -> String {
    let set_bytes = set.as_bytes();
    let set_len = set_bytes.len() as u32;
    while password.len() < max_len {
        let remainder = entropy.div_rem(set_len) as usize;
        password.push(set_bytes[remainder] as char);
    }
    password
}

fn one_char_per_rule(entropy: &mut BigUint, rules: &[&str]) -> String {
    let mut out = String::with_capacity(rules.len());
    for set in rules {
        let ch = consume_entropy(String::new(), entropy, set, 1);
        out.push_str(&ch);
    }
    out
}

fn insert_pseudo_randomly(mut password: String, entropy: &mut BigUint, chars: &str) -> String {
    for ch in chars.chars() {
        let len = password.len();
        assert!(len > 0, "password length must leave room for one character per rule");
        let index = entropy.div_rem(len as u32) as usize;
        password.insert(index, ch);
    }
    password
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(
        site: &str,
        login: &str,
        length: u8,
        counter: u32,
        lowercase: bool,
        uppercase: bool,
        digits: bool,
        symbols: bool,
    ) -> Profile {
        Profile {
            site: site.to_string(),
            login: login.to_string(),
            length,
            counter,
            lowercase,
            uppercase,
            digits,
            symbols,
        }
    }

    // Reference vectors from lesspass/lesspass `cli/tests/test_password_generation.py`.
    #[test]
    fn reference_vector_all_classes() {
        let p = profile("example.org", "contact@example.org", 16, 1, true, true, true, true);
        assert_eq!(generate(&p, "password").unwrap(), "WHLpUL)e00[iHR+w");
    }

    #[test]
    fn reference_vector_without_symbols() {
        let p = profile("example.org", "contact@example.org", 14, 2, true, true, true, false);
        assert_eq!(generate(&p, "password").unwrap(), "MBAsB7b1Prt8Sl");
    }

    #[test]
    fn reference_vector_digits_only() {
        let p = profile("example.org", "contact@example.org", 16, 1, false, false, true, false);
        assert_eq!(generate(&p, "password").unwrap(), "8742368585200667");
    }

    #[test]
    fn reference_vector_without_digits() {
        let p = profile("example.org", "contact@example.org", 16, 1, true, true, false, true);
        assert_eq!(generate(&p, "password").unwrap(), "s>{F}RwkN/-fmM.X");
    }

    #[test]
    fn reference_vector_counter_ten() {
        let p = profile("site", "login", 16, 10, true, true, true, true);
        assert_eq!(generate(&p, "test").unwrap(), "XFt0F*,r619:+}[.");
    }

    #[test]
    fn reference_vector_unicode_site() {
        let p = profile("♥ LessPass ♥", "test@example.org", 16, 1, true, true, true, true);
        assert_eq!(generate(&p, "password").unwrap(), "BH$>U5Lj7v9A1wB/");
    }

    #[test]
    fn salt_uses_lowercase_hex_counter() {
        assert_eq!(salt("example.org", "contact@example.org", 1), "example.orgcontact@example.org1");
        assert_eq!(salt("site", "login", 255), "siteloginff");
    }

    #[test]
    fn rejects_invalid_profiles() {
        let mut p = Profile::default();
        p.length = 5;
        assert_eq!(validate(&p), Err(Error::InvalidLength(5)));
        p.length = 36;
        assert_eq!(validate(&p), Err(Error::InvalidLength(36)));
        p.length = 16;
        p.counter = 0;
        assert_eq!(validate(&p), Err(Error::InvalidCounter));
        p.counter = 1;
        p.lowercase = false;
        p.uppercase = false;
        p.digits = false;
        p.symbols = false;
        assert_eq!(validate(&p), Err(Error::NoCharacterClass));
    }

    #[test]
    fn every_character_class_subset_produces_requested_length_and_classes() {
        for mask in 1u8..16 {
            let lowercase = mask & 1 != 0;
            let uppercase = mask & 2 != 0;
            let digits = mask & 4 != 0;
            let symbols = mask & 8 != 0;

            for length in [MIN_LENGTH, 12, MAX_LENGTH] {
                let p = profile("example.org", "user@example.org", length, 1, lowercase, uppercase, digits, symbols);
                let password = generate(&p, "correct horse battery staple").unwrap();
                assert_eq!(password.len(), length as usize);
                assert_eq!(password.chars().count(), length as usize);
                if lowercase {
                    assert!(password.chars().any(|c| LOWERCASE.contains(c)));
                }
                if uppercase {
                    assert!(password.chars().any(|c| UPPERCASE.contains(c)));
                }
                if digits {
                    assert!(password.chars().any(|c| DIGITS.contains(c)));
                }
                if symbols {
                    assert!(password.chars().any(|c| SYMBOLS.contains(c)));
                }
            }
        }
    }

    #[test]
    fn deterministic_and_sensitive_to_every_input() {
        let base = profile("example.org", "user@example.org", 16, 1, true, true, true, true);
        let a = generate(&base, "master").unwrap();
        let b = generate(&base, "master").unwrap();
        assert_eq!(a, b);

        let mut other = base.clone();
        other.site = "example.com".into();
        assert_ne!(a, generate(&other, "master").unwrap());

        other = base.clone();
        other.login = "other@example.org".into();
        assert_ne!(a, generate(&other, "master").unwrap());

        other = base.clone();
        other.counter = 2;
        assert_ne!(a, generate(&other, "master").unwrap());

        assert_ne!(a, generate(&base, "Master").unwrap());
    }

    #[test]
    fn biguint_division_extracts_limbs_and_remainders() {
        // 0x01020304 = 16909060
        let mut n = BigUint::from_hex("01020304");
        assert_eq!(n.div_rem(100), 60); // 16909060 / 100 = 169090 r 60
        assert_eq!(n.div_rem(100), 90); // 169090 / 100 = 1690 r 90
        assert_eq!(n.div_rem(100), 90); // 1690 / 100 = 16 r 90
        assert_eq!(n.div_rem(100), 16); // 16 / 100 = 0 r 16
        assert_eq!(n.div_rem(100), 0);
        assert!(n.bytes.is_empty());

        let zero = BigUint::from_hex("0000");
        assert!(zero.bytes.is_empty());
    }
}
