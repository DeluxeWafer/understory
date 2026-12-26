//! Writes pictures as PNG files, for tools. It doesn't make them smaller: that would need a
//! crate or much more code, and these are few and small.

/// The most bytes that fit into one block without compression.
const BLOCK: usize = 65_535;

/// The bytes of a PNG file with these pixels, row by row from the top.
pub fn encode([width, height]: [usize; 2], pixels: &[[u8; 3]]) -> Vec<u8> {
    assert_eq!(pixels.len(), width * height);
    // Every row starts with a 0: "as it is".
    let mut rows = Vec::with_capacity(height * (1 + width * 3));
    for row in pixels.chunks(width.max(1)) {
        rows.push(0);
        rows.extend_from_slice(row.as_flattened());
    }
    // What a decompressor expects, with blocks that say "not compressed".
    let mut data = vec![0x78, 0x01];
    let mut blocks = rows.chunks(BLOCK).peekable();
    while let Some(block) = blocks.next() {
        data.push(u8::from(blocks.peek().is_none()));
        let length = block.len() as u16;
        data.extend(length.to_le_bytes());
        data.extend((!length).to_le_bytes());
        data.extend_from_slice(block);
    }
    data.extend(adler(&rows).to_be_bytes());

    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend((width as u32).to_be_bytes());
    header.extend((height as u32).to_be_bytes());
    // 8 bits each for red, green and blue.
    header.extend([8, 2, 0, 0, 0]);
    for (name, content) in [(b"IHDR", &header), (b"IDAT", &data), (b"IEND", &Vec::new())] {
        file.extend((content.len() as u32).to_be_bytes());
        let start = file.len();
        file.extend(name);
        file.extend(content);
        file.extend(crc(&file[start..]).to_be_bytes());
    }
    file
}

/// Two sums that tell whether bytes got lost ("Adler-32").
fn adler(bytes: &[u8]) -> u32 {
    let (a, b) = bytes.iter().fold((1, 0), |(a, b), byte| {
        let a = (a + u32::from(*byte)) % 65_521;
        (a, (b + a) % 65_521)
    });
    b << 16 | a
}

/// The same for every part of the file ("CRC-32").
fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            sum >> 1 ^ if sum & 1 == 1 { 0xEDB8_8320 } else { 0 }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_are_those_of_the_standards() {
        // The usual examples for both.
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
        assert_eq!(adler(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn a_large_picture_needs_several_blocks() {
        let size = [200, 150];
        let file = encode(size, &[[1, 2, 3]; 200 * 150]);
        let rows = 150 * (1 + 200 * 3);
        let blocks = usize::div_ceil(rows, BLOCK);
        assert_eq!(blocks, 2);
        // The start, three parts with 12 bytes around each, and 5 for every block.
        assert_eq!(file.len(), 8 + 3 * 12 + 13 + 2 + blocks * 5 + rows + 4);
        assert!(file.ends_with(b"IEND\xAE\x42\x60\x82"));
    }
}
