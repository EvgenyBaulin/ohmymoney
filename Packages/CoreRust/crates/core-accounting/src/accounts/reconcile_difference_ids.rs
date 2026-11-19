//! Port of CoreAccounting/Accounts/ReconcileDifferenceIds.swift.

use core_kit::Uuid;

/// The ids of the operation that records a count's difference and of its one part, derived from
/// the count: the count's 16 bytes XOR a mask of its own — the same on every create, never the
/// count's own id.
pub struct ReconcileDifferenceIds;

impl ReconcileDifferenceIds {
    pub const OPERATION_MASK: &'static [u8; 16] = b"reconcilediffop!";
    pub const PART_MASK: &'static [u8; 16] = b"reconcilediffprt";

    pub fn operation(count: Uuid) -> Uuid {
        MaskedId::xor(count, Self::OPERATION_MASK)
    }

    pub fn part(count: Uuid) -> Uuid {
        MaskedId::xor(count, Self::PART_MASK)
    }
}

/// An id derived from another by XOR with a 16-byte mask.
pub struct MaskedId;

impl MaskedId {
    pub fn xor(id: Uuid, mask: &[u8; 16]) -> Uuid {
        let mut bytes = *id.as_bytes();
        for (byte, m) in bytes.iter_mut().zip(mask) {
            *byte ^= m;
        }
        Uuid::from_bytes(bytes)
    }
}
