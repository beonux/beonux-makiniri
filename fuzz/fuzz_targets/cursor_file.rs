// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Any bytes, as a file of a cursor theme: read without a panic, and each
//! picture has as many pixels as it says. The first byte is the size asked.

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((size, file)) = data.split_first() else { return };
    for picture in makiniri_desk::cursor::pictures(file, u32::from(*size)) {
        let (wide, high) = picture.size;
        assert_eq!(picture.pixels.len(), (wide * high * 4) as usize);
        assert!((..wide).contains(&picture.spot.0) && (..high).contains(&picture.spot.1));
    }
});
