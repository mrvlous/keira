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

//! Unit tests for Task State Segment (TSS) initialization and stack manipulation.

#[cfg(test)]
pub mod test {
    use crate::tss::*;

    #[test]
    fn test_tss_size_and_fields() {
        let size = core::mem::size_of::<TaskStateSegment>();
        #[cfg(target_arch = "x86_64")]
        assert_eq!(size, 104);
        #[cfg(target_arch = "x86")]
        assert_eq!(size, 104);
    }

    #[test]
    fn test_set_kernel_stack() {
        let test_stack = 0xFFFF_8000_1234_5000usize;
        // SAFETY: Updates and inspects `TSS_ARRAY[0]` exclusively in this test without dereferencing `test_stack`.
        unsafe {
            set_kernel_stack(test_stack);
            #[cfg(target_arch = "x86_64")]
            {
                let rsp0 = TSS_ARRAY[0].rsp0;
                assert_eq!(rsp0, test_stack as u64);
            }
            #[cfg(target_arch = "x86")]
            {
                let esp0 = TSS_ARRAY[0].esp0;
                assert_eq!(esp0, test_stack as u32);
            }
        }
    }

    #[test]
    fn test_init_user_mode_safe_call() {
        // SAFETY: In `#[cfg(test)]` builds `reload_gdt`, `load_tss` and `init_syscall_msrs` are no-op stubs and `TEST_TSS_DESCRIPTOR` is accessed exclusively here.
        unsafe {
            init_user_mode();
            assert!(get_boot_kernel_stack() > 0);
        }
    }
}
