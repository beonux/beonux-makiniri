// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a screen says of itself: the first 128 bytes of its EDID.
//!
//! The bytes come from whatever is plugged in, so nothing in them is
//! believed before it is checked: a text keeps only plain characters, and
//! what cannot be read is left out.

/// Who made a screen, and which one it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    /// Three letters that stand for the maker, such as `DEL`.
    pub make: Option<String>,
    /// The name the maker gave it, or the part number of a built-in one.
    pub model: Option<String>,
    /// What tells it from another of the same kind.
    pub serial: Option<String>,
}

const START: [u8; 8] = [0, 255, 255, 255, 255, 255, 255, 0];
/// The kinds of text a screen can hold.
const NAME: u8 = 0xFC;
const TEXT: u8 = 0xFE;
const SERIAL: u8 = 0xFF;

/// Read it; nothing when the bytes are not an EDID, or were damaged.
#[must_use]
pub fn read(bytes: &[u8]) -> Option<About> {
    let block = bytes.get(..128)?;
    let sum = block.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b));
    if !block.starts_with(&START) || sum != 0 {
        return None;
    }
    let number = u32::from_le_bytes([block[12], block[13], block[14], block[15]]);
    let number = (number != 0).then(|| number.to_string());
    Some(About {
        make: make([block[8], block[9]]),
        model: text(block, NAME).or_else(|| text(block, TEXT)),
        serial: text(block, SERIAL).or(number),
    })
}

/// Three letters of five bits each, `A` being 1.
fn make(bytes: [u8; 2]) -> Option<String> {
    let bits = u16::from_be_bytes(bytes);
    let letter = |shift: u32| match (bits >> shift & 31) as u8 {
        at @ 1..=26 => Some(char::from(b'@' + at)),
        _ => None,
    };
    [10, 5, 0].map(letter).into_iter().collect()
}

/// The first text of a kind. It ends with a new line and is at most 13 long.
fn text(block: &[u8], kind: u8) -> Option<String> {
    let mut parts = block[54..126].chunks_exact(18);
    let part = parts.find(|p| p.starts_with(&[0, 0, 0, kind]))?;
    let line = part[5..].iter().take_while(|b| **b != b'\n');
    let plain = line.filter(|b| (b' '..=b'~').contains(*b));
    let text: String = plain.map(|b| char::from(*b)).collect();
    Some(text.trim().to_owned()).filter(|t| !t.is_empty())
}

/// What a fuzzer checks: whatever the bytes are, each text can be shown.
///
/// # Errors
/// The text that cannot.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    let about = read(bytes).unwrap_or_default();
    let texts = [about.make, about.model, about.serial];
    let bad = |t: &String| t.is_empty() || t.len() > 13 || t.contains(|c: char| c.is_control() || !c.is_ascii());
    texts.into_iter().flatten().find(bad).map_or(Ok(()), Err)
}

#[cfg(test)]
#[path = "edid_tests.rs"]
mod tests;
