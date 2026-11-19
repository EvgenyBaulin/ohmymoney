//! Raw DEFLATE (RFC 1951) decompression, for the parts of an `.xlsx` file: the core stands on its
//! own, and a spreadsheet is small, so a straightforward decoder is fast enough.

use std::fmt;

/// Why a compressed stream could not be read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InflateError {
    /// The stream ended in the middle of a block.
    Truncated,
    /// A block type, a code length or a distance that no valid stream has.
    Corrupt,
    /// The output would grow past the caller's limit: a zip bomb is refused, not expanded.
    TooLarge,
}

impl fmt::Display for InflateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            InflateError::Truncated => "truncated",
            InflateError::Corrupt => "corrupt",
            InflateError::TooLarge => "tooLarge",
        })
    }
}

impl std::error::Error for InflateError {}

/// The default cap of the output: 256 MiB.
pub const DEFAULT_LIMIT: usize = 256 << 20;

/// Decompresses `data`; `limit` caps the size of the output.
pub fn decompress(data: &[u8], limit: usize) -> Result<Vec<u8>, InflateError> {
    let mut reader = BitReader::new(data);
    let mut output: Vec<u8> = Vec::with_capacity(limit.min(data.len().saturating_mul(4)));
    let fixed_literals = fixed_literals();
    let fixed_distances = fixed_distances();
    let mut is_final = false;
    while !is_final {
        is_final = reader.bits(1)? == 1;
        match reader.bits(2)? {
            0 => {
                reader.align_to_byte();
                let length = reader.bits(16)?;
                let complement = reader.bits(16)?;
                if length != !complement & 0xFFFF {
                    return Err(InflateError::Corrupt);
                }
                if output.len() + length > limit {
                    return Err(InflateError::TooLarge);
                }
                output.extend_from_slice(reader.take(length)?);
            }
            1 => inflate_block(&mut reader, &mut output, &fixed_literals, &fixed_distances, limit)?,
            2 => {
                let (literals, distances) = dynamic_tables(&mut reader)?;
                inflate_block(&mut reader, &mut output, &literals, &distances, limit)?;
            }
            _ => return Err(InflateError::Corrupt),
        }
    }
    Ok(output)
}

/// A canonical Huffman code: how many codes there are of each length, and the symbols in the
/// order of their codes.
struct Huffman {
    counts: [usize; 16],
    symbols: Vec<usize>,
}

impl Huffman {
    fn new(lengths: &[usize]) -> Result<Self, InflateError> {
        let mut counts = [0usize; 16];
        for &length in lengths {
            *counts.get_mut(length).ok_or(InflateError::Corrupt)? += 1;
        }
        counts[0] = 0;
        let mut left: i64 = 1;
        for &count in &counts[1..16] {
            left <<= 1;
            left -= count as i64;
            if left < 0 {
                return Err(InflateError::Corrupt);
            }
        }
        let mut offsets = [0usize; 16];
        for length in 1..15 {
            offsets[length + 1] = offsets[length] + counts[length];
        }
        let mut symbols = vec![0usize; lengths.len()];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length != 0 {
                symbols[offsets[length]] = symbol;
                offsets[length] += 1;
            }
        }
        Ok(Huffman { counts, symbols })
    }

    fn empty() -> Self {
        Huffman { counts: [0; 16], symbols: Vec::new() }
    }
}

fn fixed_literals() -> Huffman {
    let mut lengths = vec![8usize; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Huffman::new(&lengths).unwrap_or_else(|_| Huffman::empty())
}

fn fixed_distances() -> Huffman {
    Huffman::new(&[5usize; 30]).unwrap_or_else(|_| Huffman::empty())
}

const LENGTH_BASE: [usize; 29] =
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LENGTH_EXTRA: [usize; 29] =
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DISTANCE_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [usize; 30] =
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const CODE_LENGTH_ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

fn dynamic_tables(reader: &mut BitReader<'_>) -> Result<(Huffman, Huffman), InflateError> {
    let literal_count = reader.bits(5)? + 257;
    let distance_count = reader.bits(5)? + 1;
    let code_count = reader.bits(4)? + 4;
    if literal_count > 286 || distance_count > 30 {
        return Err(InflateError::Corrupt);
    }
    let mut code_lengths = [0usize; 19];
    for &position in &CODE_LENGTH_ORDER[..code_count] {
        code_lengths[position] = reader.bits(3)?;
    }
    let code_table = Huffman::new(&code_lengths)?;
    let total = literal_count + distance_count;
    let mut lengths: Vec<usize> = Vec::with_capacity(total);
    while lengths.len() < total {
        let symbol = decode(reader, &code_table)?;
        match symbol {
            0..=15 => lengths.push(symbol),
            16 => {
                let previous = *lengths.last().ok_or(InflateError::Corrupt)?;
                let count = 3 + reader.bits(2)?;
                lengths.extend(std::iter::repeat_n(previous, count));
            }
            17 => {
                let count = 3 + reader.bits(3)?;
                lengths.extend(std::iter::repeat_n(0, count));
            }
            18 => {
                let count = 11 + reader.bits(7)?;
                lengths.extend(std::iter::repeat_n(0, count));
            }
            _ => return Err(InflateError::Corrupt),
        }
    }
    if lengths.len() != total || lengths[256] == 0 {
        return Err(InflateError::Corrupt);
    }
    Ok((Huffman::new(&lengths[..literal_count])?, Huffman::new(&lengths[literal_count..])?))
}

fn decode(reader: &mut BitReader<'_>, table: &Huffman) -> Result<usize, InflateError> {
    let mut code: i64 = 0;
    let mut first: i64 = 0;
    let mut index: i64 = 0;
    for length in 1..16 {
        code |= reader.bits(1)? as i64;
        let count = table.counts[length] as i64;
        if code - count < first {
            // An incomplete code may point past its symbols: a corrupt stream, not a crash.
            return table.symbols.get((index + (code - first)) as usize).copied().ok_or(InflateError::Corrupt);
        }
        index += count;
        first += count;
        first <<= 1;
        code <<= 1;
    }
    Err(InflateError::Corrupt)
}

fn inflate_block(
    reader: &mut BitReader<'_>,
    output: &mut Vec<u8>,
    literals: &Huffman,
    distances: &Huffman,
    limit: usize,
) -> Result<(), InflateError> {
    loop {
        let symbol = decode(reader, literals)?;
        if symbol < 256 {
            if output.len() >= limit {
                return Err(InflateError::TooLarge);
            }
            output.push(symbol as u8);
            continue;
        }
        if symbol == 256 {
            return Ok(());
        }
        let length_index = symbol - 257;
        if length_index >= LENGTH_BASE.len() {
            return Err(InflateError::Corrupt);
        }
        let length = LENGTH_BASE[length_index] + reader.bits(LENGTH_EXTRA[length_index])?;
        let distance_symbol = decode(reader, distances)?;
        if distance_symbol >= DISTANCE_BASE.len() {
            return Err(InflateError::Corrupt);
        }
        let distance = DISTANCE_BASE[distance_symbol] + reader.bits(DISTANCE_EXTRA[distance_symbol])?;
        if distance > output.len() {
            return Err(InflateError::Corrupt);
        }
        if output.len() + length > limit {
            return Err(InflateError::TooLarge);
        }
        let start = output.len() - distance;
        // Byte by byte: a copy may overlap the bytes it is writing (a run).
        for offset in 0..length {
            let byte = output[start + offset];
            output.push(byte);
        }
    }
}

/// Reads a DEFLATE stream bit by bit, least significant bit first.
struct BitReader<'a> {
    bytes: &'a [u8],
    position: usize,
    buffer: u64,
    count: usize,
}

impl<'a> BitReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        BitReader { bytes, position: 0, buffer: 0, count: 0 }
    }

    fn bits(&mut self, needed: usize) -> Result<usize, InflateError> {
        while self.count < needed {
            let byte = *self.bytes.get(self.position).ok_or(InflateError::Truncated)?;
            self.buffer |= u64::from(byte) << self.count;
            self.position += 1;
            self.count += 8;
        }
        let value = self.buffer & ((1u64 << needed) - 1);
        self.buffer >>= needed;
        self.count -= needed;
        Ok(value as usize)
    }

    fn align_to_byte(&mut self) {
        self.buffer = 0;
        self.count = 0;
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], InflateError> {
        let end = self.position.checked_add(length).ok_or(InflateError::Truncated)?;
        let slice = self.bytes.get(self.position..end).ok_or(InflateError::Truncated)?;
        self.position = end;
        Ok(slice)
    }
}
