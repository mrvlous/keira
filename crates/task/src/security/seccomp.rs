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

//! Secure Computing (seccomp) syscall filtering and sandbox enforcement.

pub mod model {
    pub mod modes {
        pub const SECCOMP_SET_MODE_STRICT: u32 = 0;
        pub const SECCOMP_SET_MODE_FILTER: u32 = 1;

        #[derive(Debug, Copy, Clone, PartialEq, Eq)]
        pub enum SeccompMode {
            Disabled,
            Strict,
            Filter,
        }

        #[derive(Debug, Copy, Clone, PartialEq, Eq)]
        pub struct SeccompState {
            pub mode: SeccompMode,
            pub allowed_mask: [u64; 2],
            pub total_checked: u64,
            pub total_violations: u64,
            pub last_violation_syscall: u64,
        }

        impl SeccompState {
            /// Returns a fresh, unrestricted seccomp state for a new task.
            pub const fn disabled() -> Self {
                Self {
                    mode: SeccompMode::Disabled,
                    allowed_mask: [u64::MAX, u64::MAX],
                    total_checked: 0,
                    total_violations: 0,
                    last_violation_syscall: 0,
                }
            }

            /// Activates a sandbox mode once and refuses every later relaxation attempt.
            pub fn set_mode(&mut self, mode: SeccompMode) -> bool {
                if mode == SeccompMode::Disabled || self.mode != SeccompMode::Disabled {
                    return self.mode == mode;
                }
                self.mode = mode;
                true
            }

            /// Evaluates one syscall against this task's active sandbox mode.
            pub fn check_syscall(&mut self, syscall_num: u64) -> bool {
                self.total_checked = self.total_checked.saturating_add(1);

                let allowed = match self.mode {
                    SeccompMode::Disabled => true,
                    SeccompMode::Strict => {
                        // Strict allows only essential I/O, exit, seccomp and sigreturn.
                        matches!(syscall_num, 1 | 2 | 7 | 8 | 15 | 16 | 52 | 65)
                    }
                    SeccompMode::Filter => {
                        let word_idx = (syscall_num / 64) as usize;
                        let bit_idx = (syscall_num % 64) as usize;
                        word_idx < self.allowed_mask.len()
                            && (self.allowed_mask[word_idx] & (1u64 << bit_idx)) != 0
                    }
                };

                if !allowed {
                    self.total_violations = self.total_violations.saturating_add(1);
                    self.last_violation_syscall = syscall_num;
                }
                allowed
            }

            /// Adds a syscall to a not-yet-active filter; active filters cannot be loosened.
            pub fn allow_syscall(&mut self, syscall_num: u64) -> bool {
                if self.mode != SeccompMode::Disabled {
                    return false;
                }
                let word_idx = (syscall_num / 64) as usize;
                let bit_idx = (syscall_num % 64) as usize;
                if let Some(word) = self.allowed_mask.get_mut(word_idx) {
                    *word |= 1u64 << bit_idx;
                    true
                } else {
                    false
                }
            }

            /// Removes a syscall from the filter allow-list.
            pub fn deny_syscall(&mut self, syscall_num: u64) {
                let word_idx = (syscall_num / 64) as usize;
                let bit_idx = (syscall_num % 64) as usize;
                if let Some(word) = self.allowed_mask.get_mut(word_idx) {
                    *word &= !(1u64 << bit_idx);
                }
            }

            /// Reports whether a syscall would be allowed without mutating telemetry.
            pub fn is_syscall_allowed(&self, syscall_num: u64) -> bool {
                match self.mode {
                    SeccompMode::Disabled => true,
                    SeccompMode::Strict => {
                        matches!(syscall_num, 1 | 2 | 7 | 8 | 15 | 16 | 52 | 65)
                    }
                    SeccompMode::Filter => {
                        let word_idx = (syscall_num / 64) as usize;
                        let bit_idx = (syscall_num % 64) as usize;
                        word_idx < self.allowed_mask.len()
                            && (self.allowed_mask[word_idx] & (1u64 << bit_idx)) != 0
                    }
                }
            }

            /// Returns `(total_checked, total_violations, last_violation_syscall)`.
            pub fn get_stats(&self) -> (u64, u64, u64) {
                (
                    self.total_checked,
                    self.total_violations,
                    self.last_violation_syscall,
                )
            }

            /// Restores the task to an unrestricted sandbox state for supervisor cleanup.
            pub fn reset(&mut self) {
                *self = Self::disabled();
            }
        }
    }
    pub use self::modes::*;
}

pub mod sandbox {
    pub mod filter {
        use crate::scheduler::core::{CURRENT_TASK_IDX, MAX_TASKS, TASKS};
        use crate::security::seccomp::model::{SeccompMode, SeccompState};

        /// Executes `f` against the current task's seccomp state.
        fn with_current_task<R>(f: impl FnOnce(&mut SeccompState) -> R) -> Option<R> {
            // SAFETY: `CURRENT_TASK_IDX` is bounds-checked before indexing `TASKS`. Syscall
            // dispatch and task lifecycle mutations are serialized against the current task.
            unsafe {
                let idx = CURRENT_TASK_IDX;
                if idx >= MAX_TASKS {
                    return None;
                }
                let tasks = &raw mut TASKS;
                (*tasks)[idx].as_mut().map(|task| f(&mut task.seccomp))
            }
        }

        pub fn check_syscall(syscall_num: u64) -> bool {
            with_current_task(|state| state.check_syscall(syscall_num)).unwrap_or(true)
        }

        pub fn set_mode(mode: SeccompMode) -> bool {
            with_current_task(|state| state.set_mode(mode)).unwrap_or(false)
        }

        pub fn get_mode() -> SeccompMode {
            with_current_task(|state| state.mode).unwrap_or(SeccompMode::Disabled)
        }

        pub fn allow_syscall(syscall_num: u64) -> bool {
            with_current_task(|state| state.allow_syscall(syscall_num)).unwrap_or(false)
        }

        pub fn deny_syscall(syscall_num: u64) {
            let _ = with_current_task(|state| state.deny_syscall(syscall_num));
        }

        pub fn is_syscall_allowed(syscall_num: u64) -> bool {
            with_current_task(|state| state.is_syscall_allowed(syscall_num)).unwrap_or(true)
        }

        pub fn get_stats() -> (u64, u64, u64) {
            with_current_task(|state| state.get_stats()).unwrap_or((0, 0, 0))
        }

        pub fn reset() {
            let _ = with_current_task(|state| state.reset());
        }
    }
    pub mod syscall {
        use super::filter::set_mode;
        use crate::security::seccomp::model::{
            SeccompMode, SECCOMP_SET_MODE_FILTER, SECCOMP_SET_MODE_STRICT,
        };

        pub const ERR_INVALID_OP: &str = "Invalid seccomp operation";
        pub const ERR_ACTIVE: &str = "seccomp: active sandbox cannot be relaxed";
        pub const ERR_NO_TASK: &str = "seccomp: current task unavailable";

        pub fn sys_seccomp(op: u32, flags: u32, _args_ptr: u64) -> Result<u64, &'static str> {
            if op != SECCOMP_SET_MODE_STRICT && op != SECCOMP_SET_MODE_FILTER {
                return Err(ERR_INVALID_OP);
            }
            if flags != 0 {
                return Err(ERR_INVALID_OP);
            }

            let mode = if op == SECCOMP_SET_MODE_STRICT {
                SeccompMode::Strict
            } else {
                SeccompMode::Filter
            };

            if set_mode(mode) {
                if mode == SeccompMode::Strict {
                    keira_core::pr_info!("seccomp", "strict mode sandbox enforced");
                } else {
                    keira_core::pr_info!("seccomp", "filter mode sandbox enforced");
                }
                Ok(0)
            } else {
                Err(ERR_ACTIVE)
            }
        }
    }
    pub use self::filter::*;
    pub use self::syscall::*;
}

pub use self::model::*;
pub use self::sandbox::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seccomp_strict_and_filter_lifecycle() {
        let mut state = SeccompState::disabled();
        assert!(state.set_mode(SeccompMode::Strict));
        assert_eq!(state.mode, SeccompMode::Strict);

        // Allowed: 1, 2, 7, 8, 15, 16, 52, 65
        assert!(state.check_syscall(1));
        assert!(state.check_syscall(2));
        assert!(state.check_syscall(7));
        assert!(state.check_syscall(15));
        assert!(state.check_syscall(52));

        // Denied in strict
        assert!(!state.check_syscall(10));
        assert!(!state.check_syscall(21)); // fork

        let (checked, violations, last_viol) = state.get_stats();
        assert!(checked > 0);
        assert_eq!(violations, 2);
        assert_eq!(last_viol, 21);

        state.reset();
        assert!(state.set_mode(SeccompMode::Filter));

        // Initially all allowed in bitmask
        assert!(state.check_syscall(20));

        // Deny syscall 20 and confirm an active filter cannot be loosened
        state.deny_syscall(20);
        assert!(!state.check_syscall(20));
        assert!(!state.allow_syscall(20));
        assert!(!state.check_syscall(20));
        assert!(!state.set_mode(SeccompMode::Strict));
        assert!(!state.set_mode(SeccompMode::Disabled));

        state.reset();
    }

    #[test]
    fn test_seccomp_state_is_independent_per_task() {
        let mut parent = SeccompState::disabled();
        let mut child = parent;
        assert!(parent.set_mode(SeccompMode::Filter));
        parent.deny_syscall(10);

        assert!(!parent.check_syscall(10));
        assert!(child.check_syscall(10));
        assert_eq!(child.mode, SeccompMode::Disabled);
        assert_eq!(parent.get_stats().1, 1);
        assert_eq!(child.get_stats().1, 0);
    }
}
