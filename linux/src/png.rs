// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A picture as a PNG file, without making it smaller.
//!
//! The shell reads the file at once, makes the one that a person keeps and
//! deletes this one. So there is no compression here, which the format
//! allows (RFC 1950, RFC 1951 and the PNG specification, parts 5 and 11).

/// The most bytes in one block that is stored as it is.
const BLOCK: usize = 65_535;

/// The file for a picture `width` pixels wide, each red, green, blue and
/// how much covers what is behind.
pub fn file(width: u32, pixels: &[u8]) -> Vec<u8> {
    let row = width as usize * 4;
    let height = u32::try_from(pixels.len() / row.max(1)).unwrap_or(0);
    // Before each row, 0: the row is as it is.
    let rows: Vec<u8> = pixels.chunks(row.max(1)).flat_map(|r| [&[0], r].concat()).collect();
    let mut head = [width.to_be_bytes(), height.to_be_bytes()].concat();
    head.extend([8, 6, 0, 0, 0]); // eight bits, colour with cover
    let mut all = b"\x89PNG\r\n\x1a\n".to_vec();
    for (name, data) in [(b"IHDR", head), (b"IDAT", stored(&rows)), (b"IEND", vec![])] {
        let part = [name.as_slice(), &data].concat();
        all.extend(u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
        all.extend(&part);
        all.extend(crc(&part).to_be_bytes());
    }
    all
}

/// The bytes in blocks, and the sum that ends them.
fn stored(data: &[u8]) -> Vec<u8> {
    let mut all = vec![0x78, 0x01];
    let last = data.len().div_ceil(BLOCK).max(1) - 1;
    for at in 0..=last {
        let block = &data[at * BLOCK..data.len().min((at + 1) * BLOCK)];
        #[allow(clippy::cast_possible_truncation)] // a block has 65535 at most
        let long = block.len() as u16;
        all.push(u8::from(at == last));
        all.extend(long.to_le_bytes());
        all.extend((!long).to_le_bytes());
        all.extend(block);
    }
    all.extend(adler(data).to_be_bytes());
    all
}

/// The check of a zlib stream.
fn adler(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u32, 0_u32);
    // So many that no sum grows past 32 bits.
    for part in data.chunks(5552) {
        for byte in part {
            a += u32::from(*byte);
            b += a;
        }
        (a, b) = (a % 65_521, b % 65_521);
    }
    b << 16 | a
}

/// The check of a part of the file.
fn crc(data: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|n| {
        #[allow(clippy::cast_possible_truncation)] // below 256
        let start = n as u32;
        (0..8).fold(start, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })
    });
    let end = data.iter().fold(!0_u32, |c, byte| {
        table[usize::from(c.to_le_bytes()[0] ^ byte)] ^ (c >> 8)
    });
    !end
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values that the specifications give.
    #[test]
    fn checks_agree_with_those_published() {
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc(b"IEND"), 0xAE42_6082);
        assert_eq!(adler(b"Wikipedia"), 0x11E6_0398);
        assert_eq!(adler(b""), 1);
    }

    #[test]
    fn a_file_has_its_three_parts() {
        let red = [255, 0, 0, 255];
        let all = file(2, &red.repeat(6));
        assert_eq!(&all[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&all[16..26], [0, 0, 0, 2, 0, 0, 0, 3, 8, 6], "two across, three down");
        assert_eq!(&all[all.len() - 8..], b"IEND\xAE\x42\x60\x82");
        assert!(file(0, &[]).len() > 50, "and nothing is no reason to stop");
    }

    #[test]
    fn long_data_is_cut_in_blocks() {
        let data = vec![7; BLOCK + 1];
        let all = stored(&data);
        assert_eq!(all[2..7], [0, 0xFF, 0xFF, 0, 0], "more follows");
        assert_eq!(all[7 + BLOCK..][..6], [1, 1, 0, 0xFE, 0xFF, 7], "the last has one");
        assert_eq!(all.len(), 2 + 5 + BLOCK + 5 + 1 + 4);
    }
}
