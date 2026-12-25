// SPDX-License-Identifier: GPL-2.0-only
//
// Copyright (C) 2026 Moh. Ananda Firmansyah Putra
//
// This program is free software; you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation; version 2 of the License.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.

//! Unit tests for user space pointer validation, copying and errno conversions.

#[cfg(test)]
pub mod test {
    use crate::user_copy::*;

    #[test]
    fn test_errno_conversions() {
        assert_eq!(errno_to_ret(EPERM), (-1i64) as u64);
        assert_eq!(errno_to_ret(EINVAL), (-22i64) as u64);
        assert_eq!(errno_to_ret(ENOSYS), (-38i64) as u64);

        assert_eq!(ret_to_errno((-1i64) as u64), Some(1));
        assert_eq!(ret_to_errno((-22i64) as u64), Some(22));
        assert_eq!(ret_to_errno(0), None);
        assert_eq!(ret_to_errno(1234), None);
    }

    #[test]
    fn test_validate_user_ptr_ranges() {
        // Zero length is always allowed
        // SAFETY: Zero-length `validate_user_ptr` returns immediately without reading page tables.
        assert!(unsafe { validate_user_ptr(0, 0, false) }.is_ok());
        // SAFETY: Zero-length `validate_user_ptr` returns immediately without reading page tables.
        assert!(unsafe { validate_user_ptr(0x5000, 0, true) }.is_ok());

        // Below minimum user address
        // SAFETY: Null address fails `check_user_bounds` before any page table lookup.
        assert_eq!(unsafe { validate_user_ptr(0, 64, false) }, Err(EFAULT));
        // SAFETY: `0x8000` is below `USER_MIN_ADDR` and fails `check_user_bounds` before page table lookup.
        assert_eq!(unsafe { validate_user_ptr(0x8000, 64, true) }, Err(EFAULT));

        // Within user address bounds
        // SAFETY: In `#[cfg(test)]` builds `validate_user_ptr` skips VMM page walks after checking user bounds.
        assert!(unsafe { validate_user_ptr(USER_MIN_ADDR, 0x1000, false) }.is_ok());
        // SAFETY: In `#[cfg(test)]` builds `validate_user_ptr` skips VMM page walks after checking user bounds.
        assert!(unsafe { validate_user_ptr(0x20000, 64, true) }.is_ok());

        // Above maximum user address
        // SAFETY: `USER_MAX_ADDR` exceeds user bounds and returns `Err(EFAULT)` without accessing page tables.
        assert_eq!(
            unsafe { validate_user_ptr(USER_MAX_ADDR, 0x1000, false) },
            Err(EFAULT)
        );

        // Arithmetic overflow
        // SAFETY: Overflowing `ptr + len` fails `check_user_bounds` without accessing page tables.
        assert_eq!(
            unsafe { validate_user_ptr(u64::MAX - 10, 100, false) },
            Err(EFAULT)
        );

        // Exact exclusive upper boundary
        // SAFETY: In `#[cfg(test)]` builds `validate_user_ptr` skips VMM page walks after checking bounds.
        assert!(unsafe { validate_user_ptr(USER_MAX_ADDR - 0x1000, 0x1000, false) }.is_ok());
        // SAFETY: One byte past the upper user boundary fails bounds validation.
        assert_eq!(
            unsafe { validate_user_ptr(USER_MAX_ADDR, 1, false) },
            Err(EFAULT)
        );
    }

    #[test]
    fn test_read_user_string_validation() {
        let mut buf = [0u8; 32];

        // Null pointer check
        // SAFETY: `read_user_string` rejects null pointers immediately without dereferencing.
        assert_eq!(
            unsafe { read_user_string(core::ptr::null(), &mut buf) },
            Err(EFAULT)
        );

        // Pointer below USER_MIN_ADDR
        let invalid_ptr = 0x100 as *const u8;
        // SAFETY: `0x100` is below `USER_MIN_ADDR` and `read_user_string` rejects it before dereferencing.
        assert_eq!(
            unsafe { read_user_string(invalid_ptr, &mut buf) },
            Err(EFAULT)
        );

        // Invalid pointers must be rejected even for one-slot or empty destinations
        let mut one = [0u8; 1];
        // SAFETY: `0x100` is below `USER_MIN_ADDR` and rejected before any dereference.
        assert_eq!(
            unsafe { read_user_string(invalid_ptr, &mut one) },
            Err(EFAULT)
        );
        // SAFETY: `0x100` is below `USER_MIN_ADDR` and rejected before the zero-capacity check.
        assert_eq!(
            unsafe { read_user_string(invalid_ptr, &mut []) },
            Err(EFAULT)
        );
        // SAFETY: Null pointers are rejected before the zero-capacity check.
        assert_eq!(
            unsafe { read_user_string(core::ptr::null(), &mut []) },
            Err(EFAULT)
        );
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn test_read_user_string_bounded_semantics() {
        let src = b"hello\0";
        let mut out = [0xAAu8; 8];

        // Exact-fit destination includes the terminating NUL byte.
        // SAFETY: `out` has room for all 6 bytes copied from the valid host test buffer.
        let len = unsafe { read_user_string_bounded(src.as_ptr(), &mut out[..6], 6) };
        assert_eq!(len, Ok(5));
        assert_eq!(&out[..6], b"hello\0");

        // A larger destination with an exact `max_bytes` limit also succeeds.
        out = [0xAAu8; 8];
        // SAFETY: `out` has room for all 6 bytes copied from the valid host test buffer.
        let len = unsafe { read_user_string_bounded(src.as_ptr(), &mut out, 6) };
        assert_eq!(len, Ok(5));
        assert_eq!(&out[..6], b"hello\0");

        // Destination too small to hold the NUL terminator must fail instead of truncating.
        out = [0xAAu8; 8];
        // SAFETY: `out[..5]` can hold fewer bytes than the source string.
        let err = unsafe { read_user_string_bounded(src.as_ptr(), &mut out[..5], 5) };
        assert_eq!(err, Err(ENAMETOOLONG));

        // `max_bytes` smaller than the source string including its terminator must fail.
        out = [0xAAu8; 8];
        // SAFETY: `max_bytes` limits reads to the first 5 bytes of the valid host buffer.
        let err = unsafe { read_user_string_bounded(src.as_ptr(), &mut out, 5) };
        assert_eq!(err, Err(ENAMETOOLONG));

        // A one-byte destination accepts an empty string and rejects a non-empty string.
        let empty = b"\0";
        let mut one = [0xAAu8; 1];
        // SAFETY: `empty` points to a NUL byte and `one` can store it.
        assert_eq!(
            unsafe { read_user_string_bounded(empty.as_ptr(), &mut one, 1) },
            Ok(0)
        );
        // SAFETY: `max_bytes` limits the read to the 'h' byte in the valid host buffer.
        assert_eq!(
            unsafe { read_user_string_bounded(src.as_ptr(), &mut one, 1) },
            Err(ENAMETOOLONG)
        );

        // A zero-capacity destination is valid only when the source pointer is valid.
        // SAFETY: `src.as_ptr()` is a valid user-range host pointer; no writes occur.
        assert_eq!(
            unsafe { read_user_string_bounded(src.as_ptr(), &mut [], 8) },
            Ok(0)
        );
        // SAFETY: `0x100` is below `USER_MIN_ADDR` and rejected before capacity checks.
        assert_eq!(
            unsafe { read_user_string_bounded(0x100 as *const u8, &mut out, 0) },
            Err(EFAULT)
        );
    }
}
