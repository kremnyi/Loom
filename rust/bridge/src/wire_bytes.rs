#![forbid(unsafe_code)]

use loom_wire_bytes::{
    adler32, crc32, decode_zstandard_into, inflate_raw_into, inflate_zlib_into, xxhash64,
};

pub(crate) fn unpack(kind: u32, input: &[u8], output: &mut [u8]) -> bool {
    let unpacked = match kind {
        0 => inflate_raw_into(input, output),
        1 => inflate_zlib_into(input, output),
        2 => decode_zstandard_into(input, output),
        _ => None,
    };
    unpacked.is_some()
}

pub(crate) fn checksum(kind: u32, bytes: &[u8], sum: &mut [u64]) -> bool {
    sum[0] = match kind {
        0 => crc32(bytes).into(),
        1 => adler32(bytes).into(),
        2 => xxhash64(bytes),
        _ => return false,
    };
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use loom_wire_bytes::ROOM;

    #[test]
    fn a_buffer_has_the_room_that_the_header_names() {
        let header = include_str!("../include/loom_wire_bytes.h");
        assert!(header.contains(&format!("LOOM_WIRE_BYTES_ROOM {ROOM}\n")));
        let stored = [1, 3, 0, 0xFC, 0xFF, b'a', b'b', b'c'];
        let mut buffer = [7; ROOM + 4];
        for length in 0..=buffer.len() {
            let is_whole = unpack(0, &stored, &mut buffer[..length]);
            assert_eq!(is_whole, length == ROOM + 3, "{length}");
            for kind in 1..5 {
                assert!(!unpack(kind, &stored, &mut buffer[..length]));
            }
        }
        assert_eq!(buffer[..3], *b"abc");
    }

    #[test]
    fn each_kind_of_checksum_has_its_own_number() {
        let sum = |kind| {
            let mut sum = [7];
            checksum(kind, b"123456789", &mut sum).then_some(sum[0])
        };
        let sums = [0, 1, 2, 3].map(sum);
        assert_eq!(sums[..2], [Some(0xCBF4_3926), Some(0x091E_01DE)]);
        assert_eq!(sums[2..], [Some(xxhash64(b"123456789")), None]);
    }
}
