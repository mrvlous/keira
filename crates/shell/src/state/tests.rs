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

//! Unit tests for shell state, spinlock safety and environment variables.

#[cfg(test)]
pub mod test {
    use crate::state::*;

    #[test]
    fn test_spin_lock_execution() {
        let val = with_spin_lock(|| 42);
        assert_eq!(val, 42);
    }

    #[test]
    fn test_get_and_set_env_var() {
        let mut buf = [0u8; 64];
        // SAFETY: Reads and updates static environment variable storage without concurrent shell threads.
        unsafe {
            let res = get_env_var("PATH", &mut buf);
            assert!(res.is_ok());

            let res_shell = get_env_var("SHELL", &mut buf);
            assert!(res_shell.is_ok());

            let set_res = set_env_var("PATH", "/custom/bin");
            assert!(set_res.is_ok());

            let get_res = get_env_var("PATH", &mut buf).unwrap();
            assert_eq!(&buf[..get_res], b"/custom/bin");

            // Reset back
            let _ = set_env_var("PATH", "/bin");
        }
    }
}
