// =====================================================================================================================
// Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-only
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.
// =====================================================================================================================

//! Small assembly-backed checksum used for stable public identifiers.
//!
//! The implementation follows the System V AMD64 ABI described in the
//! course: the first two integer arguments arrive in `rdi`/`rsi`, the result
//! is returned in `rax`, and callee-saved registers are left untouched.

pub const IMPLEMENTATION: &str = if cfg!(all(target_arch = "x86_64", target_os = "linux")) {
    "x86_64-asm"
} else {
    "rust-fallback"
};

/// FNV-1a 64-bit digest over `data`.
pub fn digest64(data: &[u8]) -> u64 {
    #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
    {
        unsafe extern "C" {
            fn fnv1a64(data: *const u8, len: usize) -> u64;
        }

        // SAFETY: `data` is a valid slice pointer for `data.len()` bytes and
        // the assembly routine only reads those bytes; it never writes or
        // keeps the pointer after returning.
        unsafe { fnv1a64(data.as_ptr(), data.len()) }
    }

    #[cfg(not(all(target_arch = "x86_64", target_os = "linux")))]
    {
        fnv1a64_reference(data)
    }
}

/// Pure-Rust reference used by the fallback and by the tests.
pub fn fnv1a64_reference(data: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vectors() {
        assert_eq!(digest64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(digest64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(digest64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn matches_reference_on_many_lengths() {
        for len in 0..=257 {
            let input: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(digest64(&input), fnv1a64_reference(&input), "len={len}");
        }
    }

    #[test]
    fn assembly_is_linked_on_supported_targets() {
        #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
        assert_eq!(IMPLEMENTATION, "x86_64-asm");
    }
}
