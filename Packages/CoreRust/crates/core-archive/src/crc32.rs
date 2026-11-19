//! CRC-32 (IEEE 802.3, reflected polynomial `0xEDB88320`) — the checksum zip stores for every
//! entry, in both the local header and the central directory.

const fn make_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut index = 0;
    while index < 256 {
        let mut value = index as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 { (value >> 1) ^ 0xEDB8_8320 } else { value >> 1 };
            bit += 1;
        }
        table[index] = value;
        index += 1;
    }
    table
}

/// Built at compile time and never changed afterwards.
static TABLE: [u32; 256] = make_table();

/// The checksum of `bytes`.
pub fn checksum(bytes: &[u8]) -> u32 {
    let mut register: u32 = 0xFFFF_FFFF;
    for byte in bytes {
        register = (register >> 8) ^ TABLE[((register ^ u32::from(*byte)) & 0xFF) as usize];
    }
    register ^ 0xFFFF_FFFF
}

/// The checksum of the UTF-8 of `text`.
pub fn checksum_text(text: &str) -> u32 {
    checksum(text.as_bytes())
}
