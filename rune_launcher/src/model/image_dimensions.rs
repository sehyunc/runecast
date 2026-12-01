pub const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
pub const JPEG_SEGMENT_COUNT_MAX: usize = 4096;

fn big_endian_u16(bytes: &[u8], offset: usize) -> Option<u32> {
    assert!(offset < usize::MAX - 2, "the offset leaves room");
    let pair = bytes.get(offset..offset + 2)?;
    let value = u32::from(u16::from_be_bytes([pair[0], pair[1]]));
    assert!(
        u16::try_from(value).is_ok(),
        "two bytes hold a sixteen bit value"
    );
    Some(value)
}

fn big_endian_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    assert!(offset < usize::MAX - 4, "the offset leaves room");
    let quad = bytes.get(offset..offset + 4)?;
    let value = u32::from_be_bytes([quad[0], quad[1], quad[2], quad[3]]);
    assert_eq!(
        value.to_be_bytes(),
        [quad[0], quad[1], quad[2], quad[3]],
        "the value round trips"
    );
    Some(value)
}

#[must_use]
pub fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if !bytes.starts_with(&PNG_SIGNATURE) || bytes.get(12..16) != Some(b"IHDR".as_slice()) {
        return None;
    }
    let dimensions = (big_endian_u32(bytes, 16)?, big_endian_u32(bytes, 20)?);
    assert!(bytes.len() >= 24, "the header holds both dimensions");
    assert!(
        bytes.starts_with(&PNG_SIGNATURE),
        "only PNG data has PNG dimensions"
    );
    Some(dimensions)
}

fn is_frame_marker(marker: u8) -> bool {
    let frame = (0xC0..=0xCF).contains(&marker) && ![0xC4, 0xC8, 0xCC].contains(&marker);
    assert!(
        !frame || marker >= 0xC0,
        "a frame marker is in the C0 range"
    );
    assert!(!frame || marker != 0xC4, "a Huffman table is not a frame");
    frame
}

#[must_use]
pub fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut offset = 2;
    let mut segment = 0;
    while segment < JPEG_SEGMENT_COUNT_MAX && offset + 4 <= bytes.len() {
        segment += 1;
        if bytes[offset] != 0xFF {
            return None;
        }
        let marker = bytes[offset + 1];
        let length = usize::try_from(big_endian_u16(bytes, offset + 2)?).ok()?;
        if is_frame_marker(marker) {
            let height = big_endian_u16(bytes, offset + 5)?;
            let width = big_endian_u16(bytes, offset + 7)?;
            assert!(
                offset + 9 <= bytes.len(),
                "the frame header holds both dimensions"
            );
            return Some((width, height));
        }
        offset += 2 + length;
    }
    assert!(
        segment <= JPEG_SEGMENT_COUNT_MAX,
        "the segment walk is bounded"
    );
    assert!(offset >= 2, "the walk starts after the start marker");
    None
}
