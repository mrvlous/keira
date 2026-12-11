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

//! Hardware, timing, cryptographic coprocessor and virtual machine syscall handlers.

use keira_task::scheduler::{CURRENT_TASK_IDX, TASKS};

use crate::user_copy::{
    copy_from_user, copy_to_user, errno_to_ret, read_user_string, validate_user_ptr, EFAULT,
    EINVAL, ENOENT, ENOMEM, EPERM, ESRCH,
};

#[cfg(not(test))]
extern "C" {
    fn get_uptime_ms() -> u64;
}

/// Host test stub returning synthetic monotonic uptime milliseconds.
///
/// # Safety
/// Only compiled in `#[cfg(test)]` builds in place of the kernel FFI timer symbol.
#[cfg(test)]
unsafe fn get_uptime_ms() -> u64 {
    0
}

/// Syscall 34: Load kernel extension module.
pub fn handle_init_module(arg1: u64, arg2: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    if unsafe { keira_task::scheduler::get_current_euid() } != 0 {
        return errno_to_ret(EPERM);
    }
    let ptr = arg1 as *const u8;
    let size = arg2 as usize;
    if ptr.is_null() || size == 0 {
        return errno_to_ret(EINVAL);
    }

    // Check if user passed an in-memory ELF relocatable object image
    if size >= 16 {
        let mut magic = [0u8; 4];
        // SAFETY: `copy_from_user` validates `arg1` user bounds and readable pages into `magic`.
        if unsafe { copy_from_user(&mut magic, arg1) }.is_ok() && magic == [0x7F, b'E', b'L', b'F']
        {
            static INIT_MOD_BUF: keira_core::sync::IrqMutex<[u8; 16384]> =
                keira_core::sync::IrqMutex::new([0u8; 16384]);
            let elf_len = core::cmp::min(size, 16384);
            let mut elf_buf = INIT_MOD_BUF.lock();
            // SAFETY: `copy_from_user` validates `arg1` readable pages; `elf_len <= 16384`.
            if unsafe { copy_from_user(&mut elf_buf[..elf_len], arg1) }.is_ok() {
                match keira_core::module::sys_init_module_elf("user_ko", &elf_buf[..elf_len]) {
                    Ok(_) => return 0,
                    Err(err) => return err as u64,
                }
            }
        }
    }

    let name_ptr = arg1 as *const u8;
    let mut name_buf = [0u8; 32];
    // SAFETY: `read_user_string` checks null, user bounds and page mappings into `name_buf`.
    let len = match unsafe { read_user_string(name_ptr, &mut name_buf) } {
        Ok(l) => l,
        Err(e) => return errno_to_ret(e),
    };
    if let Ok(name_str) = core::str::from_utf8(&name_buf[..len]) {
        match keira_core::module::sys_init_module(name_str, size) {
            Ok(ret) => ret as u64,
            Err(err) => err as u64,
        }
    } else {
        errno_to_ret(EINVAL)
    }
}

/// Syscall 35: Unload kernel extension module.
pub fn handle_delete_module(arg1: u64, arg2: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    if unsafe { keira_task::scheduler::get_current_euid() } != 0 {
        return errno_to_ret(EPERM);
    }
    let name_ptr = arg1 as *const u8;
    let flags = arg2 as u32;
    let mut name_buf = [0u8; 32];
    // SAFETY: `read_user_string` checks null, user bounds and page mappings into `name_buf`.
    let len = match unsafe { read_user_string(name_ptr, &mut name_buf) } {
        Ok(l) => l,
        Err(e) => return errno_to_ret(e),
    };
    if let Ok(name_str) = core::str::from_utf8(&name_buf[..len]) {
        match keira_core::module::sys_delete_module(name_str, flags) {
            Ok(ret) => ret as u64,
            Err(err) => err as u64,
        }
    } else {
        errno_to_ret(EINVAL)
    }
}

/// Syscall 36: Fast clock monotonic reading.
pub fn handle_clock_gettime_fast() -> u64 {
    if keira_arch::timers::hpet::is_initialized() {
        keira_arch::timers::hpet::get_elapsed_nanos()
    } else {
        // SAFETY: `get_uptime_ms` reads the monotonic kernel timer tick counter in Ring 0.
        unsafe { get_uptime_ms() * 1_000_000 }
    }
}

/// Syscall 37: Process trace and debugging inspection.
pub fn handle_ptrace(arg2: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    if unsafe { keira_task::scheduler::get_current_euid() } != 0 {
        return errno_to_ret(EPERM);
    }
    let pid = arg2 as usize;
    // SAFETY: `pid < 64` is checked and interrupts are masked while reading `TASKS`.
    unsafe {
        if pid < 64 && TASKS[pid].is_some() {
            0
        } else {
            errno_to_ret(ESRCH)
        }
    }
}

/// Syscall 42: Create a virtual machine instance.
pub fn handle_kvm_create_vm() -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    if unsafe { keira_task::scheduler::get_current_euid() } != 0 {
        return errno_to_ret(EPERM);
    }
    match keira_arch::kvm::sys_kvm_create_vm() {
        Ok(vm_id) => vm_id,
        Err(_) => errno_to_ret(ENOMEM),
    }
}

/// Syscall 43: Run virtual machine vCPU.
pub fn handle_kvm_run_vcpu(arg1: u64, arg2: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    if unsafe { keira_task::scheduler::get_current_euid() } != 0 {
        return errno_to_ret(EPERM);
    }
    match keira_arch::kvm::sys_kvm_run_vcpu(arg1, arg2 as u32) {
        Ok(exit_code) => exit_code,
        Err(_) => errno_to_ret(EINVAL),
    }
}

/// Syscall 44: Kernel log ring buffer inspection (syslog / klogctl).
pub fn handle_syslog(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    if unsafe { keira_task::scheduler::get_current_euid() } != 0 {
        return errno_to_ret(EPERM);
    }
    if arg1 == 10 {
        return keira_core::KLOG_BUFFER_SIZE as u64;
    }

    let (buf_ptr, len) = if arg1 == 2 || arg1 == 3 || arg1 == 4 {
        (arg2, arg3 as usize)
    } else if arg1 > 10 {
        (arg1, arg2 as usize)
    } else {
        (arg2, arg3 as usize)
    };

    if len == 0 {
        return 0;
    }

    // SAFETY: `validate_user_ptr` verifies `buf_ptr` user bounds and writable page mappings.
    if let Err(e) = unsafe { validate_user_ptr(buf_ptr, len as u64, true) } {
        return errno_to_ret(e);
    }

    let mut kbuf = [0u8; 4096];
    let bounded = len.min(kbuf.len());
    // SAFETY: `kbuf` is valid writable stack storage spanning `bounded <= 4096` bytes.
    match unsafe { keira_core::sys_syslog_read(kbuf.as_mut_ptr(), bounded) } {
        Ok(read_bytes) => {
            // SAFETY: `buf_ptr` was validated writable above and `read_bytes <= bounded`.
            if unsafe { copy_to_user(buf_ptr, &kbuf[..read_bytes]) }.is_err() {
                return errno_to_ret(EFAULT);
            }
            read_bytes as u64
        }
        Err(_) => errno_to_ret(EINVAL),
    }
}

/// Syscall 45: Create per-process timer.
pub fn handle_timer_create(arg1: u64, arg2: u64) -> u64 {
    let clock_id = arg1;
    let timer_id_ptr = arg2;
    if timer_id_ptr != 0 {
        if !timer_id_ptr.is_multiple_of(core::mem::align_of::<u64>() as u64) {
            return errno_to_ret(EINVAL);
        }
        // SAFETY: `timer_id_ptr` is non-null and aligned; `validate_user_ptr` checks writable.
        if let Err(e) = unsafe { validate_user_ptr(timer_id_ptr, 8, true) } {
            return errno_to_ret(e);
        }
    }
    let mut kernel_timer_id: u64 = 0;
    let target_ptr = if timer_id_ptr != 0 {
        &mut kernel_timer_id as *mut u64
    } else {
        core::ptr::null_mut()
    };
    // SAFETY: `target_ptr` is null or points to `kernel_timer_id` on stack; Ring 0 masks IRQs.
    let res = unsafe { keira_arch::timers::sys_timer_create(clock_id, target_ptr) };
    match res {
        Ok(_) => {
            if timer_id_ptr != 0 {
                // SAFETY: `timer_id_ptr` was validated aligned and writable for 8 bytes above.
                if unsafe { copy_to_user(timer_id_ptr, &kernel_timer_id.to_ne_bytes()) }.is_err() {
                    return errno_to_ret(EFAULT);
                }
            }
            0
        }
        Err(_) => errno_to_ret(EINVAL),
    }
}

/// Syscall 46: Arm and configure per-process timer.
pub fn handle_timer_settime(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked so `TIMER_TABLE` access is serialized.
    unsafe {
        keira_arch::timers::sys_timer_settime(arg1, arg2 as u32, arg3)
            .unwrap_or(errno_to_ret(EINVAL))
    }
}

/// Syscall 49: Open performance monitoring event counter.
pub fn handle_perf_event_open(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    keira_arch::perf::sys_perf_event_open(arg1 as u32, arg2, arg3).unwrap_or(errno_to_ret(EINVAL))
}

/// Syscall 52: Secure computing filter application.
pub fn handle_seccomp(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    keira_task::security::sys_seccomp(arg1 as u32, arg2 as u32, arg3)
        .unwrap_or(errno_to_ret(EINVAL))
}

/// Syscall 53: Get time of day in microseconds.
pub fn handle_gettimeofday() -> u64 {
    // SAFETY: `get_uptime_ms` reads the monotonic kernel timer tick counter in Ring 0.
    unsafe { get_uptime_ms() * 1000 }
}

/// Syscall 54: Set time of day (privileged).
pub fn handle_settimeofday(arg1: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked so `CURRENT_TASK_IDX` is stable.
    if unsafe { CURRENT_TASK_IDX } != 0 {
        return errno_to_ret(EPERM);
    }
    // SAFETY: `validate_user_ptr` verifies `arg1` user bounds and readable pages for 16 bytes.
    if let Err(e) = unsafe { validate_user_ptr(arg1, 16, false) } {
        return errno_to_ret(e);
    }
    0
}

/// Syscall 66: POSIX clock_gettime.
#[cfg(target_arch = "x86")]
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
struct UserTimespec {
    tv_sec: i64,
    tv_nsec: i32,
}

#[cfg(not(target_arch = "x86"))]
#[repr(C)]
#[derive(Clone, Copy)]
struct UserTimespec {
    tv_sec: i64,
    tv_nsec: i64,
}

/// Syscall 66: Retrieve current time with nanosecond precision.
pub fn handle_clock_gettime(arg1: u64, arg2: u64) -> u64 {
    let _clock_id = arg1 as u32;
    let tp_ptr = arg2;
    if tp_ptr == 0 {
        return errno_to_ret(EFAULT);
    }
    let align = core::mem::align_of::<UserTimespec>() as u64;
    if !tp_ptr.is_multiple_of(align) {
        return errno_to_ret(EINVAL);
    }
    let size = core::mem::size_of::<UserTimespec>();
    // SAFETY: `tp_ptr` is non-null and aligned; `validate_user_ptr` checks writable user pages.
    if let Err(e) = unsafe { validate_user_ptr(tp_ptr, size as u64, true) } {
        return errno_to_ret(e);
    }
    let (sec, nsec) = if keira_arch::timers::hpet::is_initialized() {
        let nanos = keira_arch::timers::hpet::get_elapsed_nanos();
        (
            (nanos / 1_000_000_000) as i64,
            (nanos % 1_000_000_000) as i64,
        )
    } else {
        // SAFETY: `get_uptime_ms` reads the monotonic kernel timer tick counter in Ring 0.
        let uptime = unsafe { get_uptime_ms() };
        ((uptime / 1000) as i64, ((uptime % 1000) * 1_000_000) as i64)
    };
    #[cfg(target_arch = "x86")]
    let ts = UserTimespec {
        tv_sec: sec,
        tv_nsec: nsec as i32,
    };
    #[cfg(not(target_arch = "x86"))]
    let ts = UserTimespec {
        tv_sec: sec,
        tv_nsec: nsec,
    };
    // SAFETY: `ts` is an initialized stack `UserTimespec` valid for `size`-byte reads.
    let ts_slice = unsafe { core::slice::from_raw_parts(&ts as *const _ as *const u8, size) };
    // SAFETY: `tp_ptr` was validated writable above and `ts_slice` spans `ts`.
    if unsafe { copy_to_user(tp_ptr, ts_slice) }.is_err() {
        return errno_to_ret(EFAULT);
    }
    0
}

/// Syscall 67: High resolution sleep with nanoseconds precision.
pub fn handle_nanosleep(arg1: u64) -> u64 {
    if arg1 == 0 {
        return errno_to_ret(EFAULT);
    }
    let align = core::mem::align_of::<UserTimespec>() as u64;
    if !arg1.is_multiple_of(align) {
        return errno_to_ret(EINVAL);
    }
    let size = core::mem::size_of::<UserTimespec>();
    // SAFETY: `arg1` is non-null and aligned; `validate_user_ptr` checks readable user pages.
    if let Err(e) = unsafe { validate_user_ptr(arg1, size as u64, false) } {
        return errno_to_ret(e);
    }
    let mut ts_bytes = [0u8; core::mem::size_of::<UserTimespec>()];
    // SAFETY: `arg1` was validated readable above and `ts_bytes` spans `UserTimespec`.
    if unsafe { copy_from_user(&mut ts_bytes, arg1) }.is_err() {
        return errno_to_ret(EFAULT);
    }
    // SAFETY: `ts_bytes` holds `size_of::<UserTimespec>()` initialized bytes from user space.
    let req = unsafe { core::ptr::read_unaligned(ts_bytes.as_ptr() as *const UserTimespec) };
    let tv_sec = req.tv_sec;
    let tv_nsec = req.tv_nsec as i64;
    if tv_sec < 0 || !(0..1_000_000_000).contains(&tv_nsec) {
        return errno_to_ret(EINVAL);
    }
    let total_nanos = (tv_sec as u64)
        .saturating_mul(1_000_000_000)
        .saturating_add(tv_nsec as u64);
    if total_nanos == 0 {
        return 0;
    }
    #[cfg(not(test))]
    {
        let ms = total_nanos / 1_000_000;
        if ms > 0 {
            // SAFETY: `get_uptime_ms` reads the monotonic kernel timer tick counter in Ring 0.
            let start = unsafe { get_uptime_ms() };
            // SAFETY: `get_uptime_ms` reads the monotonic kernel timer tick counter in Ring 0.
            while unsafe { get_uptime_ms() }.saturating_sub(start) < ms {
                // SAFETY: Ring 0 sleep loop safely enables interrupts and halts until next IRQ.
                unsafe {
                    core::arch::asm!("sti; hlt");
                }
            }
        } else if keira_arch::timers::hpet::is_initialized() {
            keira_arch::timers::hpet::delay_nanos(total_nanos);
        } else {
            // SAFETY: Ring 0 sleep path safely enables interrupts and halts until next IRQ.
            unsafe {
                core::arch::asm!("sti; hlt");
            }
        }
    }
    #[cfg(test)]
    {
        let _ = total_nanos;
    }
    0
}

/// Syscall 74: RAID / Logical Volume Management controls.
pub fn handle_raid_lvm(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    // SAFETY: Ring 0 syscall masks interrupts across `VOL_GROUPS`, `RAID_ARRAYS` and VGA state.
    unsafe { keira_fs::lvm::sys_raid_lvm(arg1 as u32, arg2, arg3).unwrap_or(errno_to_ret(EINVAL)) }
}

/// Syscall 77: Direct TSC cycle timestamp reading.
pub fn handle_perf_event(arg2: u64) -> u64 {
    let out_ptr = arg2;
    if out_ptr != 0 {
        // SAFETY: `out_ptr` is non-null; `validate_user_ptr` checks writable bounds for 8 bytes.
        if let Err(e) = unsafe { validate_user_ptr(out_ptr, 8, true) } {
            return errno_to_ret(e);
        }
        let tsc = keira_arch::cpu::rdtsc();
        // SAFETY: `out_ptr` was validated writable for 8 bytes above and `tsc` is 8 bytes.
        if unsafe { copy_to_user(out_ptr, &tsc.to_ne_bytes()) }.is_ok() {
            0
        } else {
            errno_to_ret(EFAULT)
        }
    } else {
        errno_to_ret(EFAULT)
    }
}

/// Syscall 78: Berkeley Packet Filter program and map manipulation.
pub fn handle_bpf(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    match arg1 {
        0 => keira_net::bpf_get_status().total_executions,
        1 => keira_net::bpf_map_lookup(arg2 as u32, arg3 as u32).unwrap_or(0),
        2 => {
            let key = (arg3 >> 32) as u32;
            let val = arg3 & 0xFFFF_FFFF;
            if keira_net::bpf_map_update(arg2 as u32, key, val).is_ok() {
                0
            } else {
                errno_to_ret(EINVAL)
            }
        }
        3 => {
            if keira_net::bpf_map_delete(arg2 as u32, arg3 as u32).is_ok() {
                0
            } else {
                errno_to_ret(ENOENT)
            }
        }
        _ => errno_to_ret(EINVAL),
    }
}

/// Syscall 79: Hardware TPM 2.0 PCR reading, quote generation and secret sealing.
pub fn handle_tpm2(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    match arg1 {
        0 => {
            let out_ptr = arg3 as *mut u8;
            if out_ptr.is_null() {
                return errno_to_ret(EFAULT);
            }
            match keira_crypto::tpm::read_pcr(arg2 as usize) {
                Ok(digest) => {
                    // SAFETY: `arg3` is non-null; `copy_to_user` validates writable `digest` dst.
                    if unsafe { copy_to_user(arg3, &digest) }.is_ok() {
                        0
                    } else {
                        errno_to_ret(EFAULT)
                    }
                }
                Err(_) => errno_to_ret(EINVAL),
            }
        }
        1 => {
            // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
            if unsafe { keira_task::scheduler::get_current_euid() } != 0 {
                return errno_to_ret(EPERM);
            }
            let mut data_buf = [0u8; 32];
            // SAFETY: `copy_from_user` validates `arg3` bounds and readable pages into `data_buf`.
            if unsafe { copy_from_user(&mut data_buf, arg3) }.is_err() {
                return errno_to_ret(EFAULT);
            }
            match keira_crypto::tpm::extend_pcr(arg2 as usize, &data_buf, "SYSCALL_EXTEND") {
                Ok(_) => 0,
                Err(_) => errno_to_ret(EINVAL),
            }
        }
        2 => {
            let quote = keira_crypto::tpm::quote_pcrs(arg2 as u32);
            // SAFETY: `copy_to_user` validates `arg3` bounds and writable pages for `quote`.
            if unsafe { copy_to_user(arg3, &quote) }.is_ok() {
                0
            } else {
                errno_to_ret(EFAULT)
            }
        }
        3 => keira_crypto::tpm::get_status().total_measurements,
        4 => {
            let pcr_mask = (arg3 >> 32) as u32;
            let data_len = (arg3 & 0xFFFF_FFFF) as usize;
            if data_len == 0 || data_len > keira_crypto::tpm::TPM_MAX_SECRET_LEN {
                return errno_to_ret(EINVAL);
            }
            let mut secret_buf = [0u8; keira_crypto::tpm::TPM_MAX_SECRET_LEN];
            // SAFETY: `data_len <= TPM_MAX_SECRET_LEN`; `copy_from_user` checks `arg2` pages.
            if unsafe { copy_from_user(&mut secret_buf[..data_len], arg2) }.is_err() {
                return errno_to_ret(EFAULT);
            }
            match keira_crypto::tpm::seal_secret(&secret_buf[..data_len], pcr_mask) {
                Ok(blob) => {
                    // SAFETY: `blob` is an initialized `TpmSealedBlob` valid for struct reads.
                    let blob_bytes = unsafe {
                        core::slice::from_raw_parts(
                            &blob as *const _ as *const u8,
                            core::mem::size_of::<keira_crypto::tpm::TpmSealedBlob>(),
                        )
                    };
                    // SAFETY: `copy_to_user` checks `arg2` writable pages; `blob_bytes` is valid.
                    if unsafe { copy_to_user(arg2, blob_bytes) }.is_ok() {
                        0
                    } else {
                        errno_to_ret(EFAULT)
                    }
                }
                Err(_) => errno_to_ret(EINVAL),
            }
        }
        5 => {
            let mut blob = keira_crypto::tpm::TpmSealedBlob {
                magic: [0; 4],
                pcr_mask: 0,
                expected_quote: [0; 32],
                nonce: [0; 12],
                data_len: 0,
                ciphertext: [0; keira_crypto::tpm::TPM_MAX_SECRET_LEN],
                auth_tag: [0; 16],
            };
            // SAFETY: `blob` is a stack `TpmSealedBlob` exclusively borrowed for struct writes.
            let blob_slice = unsafe {
                core::slice::from_raw_parts_mut(
                    &mut blob as *mut _ as *mut u8,
                    core::mem::size_of::<keira_crypto::tpm::TpmSealedBlob>(),
                )
            };
            // SAFETY: `copy_from_user` validates `arg2` readable pages into `blob_slice`.
            if unsafe { copy_from_user(blob_slice, arg2) }.is_err() {
                return errno_to_ret(EFAULT);
            }
            let mut out_buf = [0u8; keira_crypto::tpm::TPM_MAX_SECRET_LEN];
            match keira_crypto::tpm::unseal_secret(&blob, &mut out_buf) {
                Ok(decrypted_len) => {
                    // SAFETY: `decrypted_len <= out_buf.len()`; `copy_to_user` validates `arg3`.
                    if unsafe { copy_to_user(arg3, &out_buf[..decrypted_len]) }.is_ok() {
                        decrypted_len as u64
                    } else {
                        errno_to_ret(EFAULT)
                    }
                }
                Err(_) => errno_to_ret(EPERM),
            }
        }
        _ => errno_to_ret(EINVAL),
    }
}

/// Syscall 80: PCI configuration space access bridge.
pub fn handle_pci_bridge(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    if unsafe { keira_task::scheduler::get_current_euid() } != 0 {
        return errno_to_ret(EPERM);
    }
    // SAFETY: Ring 0 masks interrupts across PCI ports `0xCF8` and `0xCFC`; caller checked EUID 0.
    unsafe { keira_io::bus::pci::pci_read_config_u32(arg1 as u8, arg2 as u8, arg3 as u8, 0) as u64 }
}

/// Syscall 101: Obtain cryptographic random entropy bytes from silicon hardware.
pub fn handle_getrandom(buf_ptr: u64, buflen: u64, _flags: u64) -> u64 {
    let len = buflen as usize;
    if len == 0 {
        return 0;
    }
    if len > 32 * 1024 * 1024 {
        return errno_to_ret(EINVAL);
    }
    // SAFETY: `validate_user_ptr` checks `buf_ptr` user bounds and writable pages for `buflen`.
    if unsafe { crate::user_copy::validate::validate_user_ptr(buf_ptr, buflen, true) }.is_err() {
        return errno_to_ret(EFAULT);
    }

    let mut chunk_buf = [0u8; 64];
    let mut written = 0;
    while written < len {
        let chunk_size = (len - written).min(chunk_buf.len());
        for i in 0..chunk_size.div_ceil(4) {
            let entropy = keira_arch::cpu::get_entropy_u32();
            let bytes = entropy.to_ne_bytes();
            let start = i * 4;
            let end = (start + 4).min(chunk_buf.len());
            if start < chunk_buf.len() {
                chunk_buf[start..end].copy_from_slice(&bytes[..end - start]);
            }
        }
        let dest = buf_ptr + written as u64;
        // SAFETY: `buf_ptr` was validated writable above and `chunk_size <= chunk_buf.len()`.
        if unsafe { copy_to_user(dest, &chunk_buf[..chunk_size]) }.is_err() {
            return errno_to_ret(EFAULT);
        }
        written += chunk_size;
    }
    written as u64
}

/// Canonical POSIX system identity descriptor (390 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UtsName {
    pub sysname: [u8; 65],
    pub nodename: [u8; 65],
    pub release: [u8; 65],
    pub version: [u8; 65],
    pub machine: [u8; 65],
    pub domainname: [u8; 65],
}

/// Syscall 108: Query kernel system identity and hardware architecture.
pub fn handle_uname(buf_ptr: u64) -> u64 {
    let uts_sz = core::mem::size_of::<UtsName>() as u64;
    // SAFETY: `validate_user_ptr` checks `buf_ptr` user bounds and writable pages for `UtsName`.
    if unsafe { validate_user_ptr(buf_ptr, uts_sz, true) }.is_err() {
        return errno_to_ret(EFAULT);
    }

    let mut uts = UtsName {
        sysname: [0u8; 65],
        nodename: [0u8; 65],
        release: [0u8; 65],
        version: [0u8; 65],
        machine: [0u8; 65],
        domainname: [0u8; 65],
    };

    let sysname_src = b"Keira";
    uts.sysname[..sysname_src.len()].copy_from_slice(sysname_src);

    let mut hbuf = [0u8; 64];
    if let Ok(len) = keira_fs::vfs::read_file("/etc/hostname", &mut hbuf) {
        let mut actual = len;
        while actual > 0
            && (hbuf[actual - 1] == b'\n' || hbuf[actual - 1] == b'\r' || hbuf[actual - 1] == b' ')
        {
            actual -= 1;
        }
        let copy_len = actual.min(64);
        uts.nodename[..copy_len].copy_from_slice(&hbuf[..copy_len]);
    } else {
        let default_host = b"keira";
        uts.nodename[..default_host.len()].copy_from_slice(default_host);
    }

    let release_src = env!("CARGO_PKG_VERSION").as_bytes();
    uts.release[..release_src.len()].copy_from_slice(release_src);

    let version_src = b"#1 SMP 2026";
    uts.version[..version_src.len()].copy_from_slice(version_src);

    #[cfg(target_arch = "x86_64")]
    let machine_src = b"x86_64";
    #[cfg(target_arch = "x86")]
    let machine_src = b"i686";
    uts.machine[..machine_src.len()].copy_from_slice(machine_src);

    let domain_src = b"(none)";
    uts.domainname[..domain_src.len()].copy_from_slice(domain_src);

    // SAFETY: `uts` is an initialized stack `UtsName` valid for reading its struct byte size.
    let slice = unsafe {
        core::slice::from_raw_parts(
            (&uts as *const UtsName) as *const u8,
            core::mem::size_of::<UtsName>(),
        )
    };

    // SAFETY: `buf_ptr` was validated writable above and `slice` spans `uts`.
    if unsafe { copy_to_user(buf_ptr, slice) }.is_err() {
        return errno_to_ret(EFAULT);
    }

    0
}

pub const LINUX_REBOOT_MAGIC1: u32 = 0xfee1dead;
pub const LINUX_REBOOT_MAGIC2: u32 = 672274793;
pub const LINUX_REBOOT_MAGIC2A: u32 = 85072278;
pub const LINUX_REBOOT_MAGIC2B: u32 = 369367448;
pub const LINUX_REBOOT_MAGIC2C: u32 = 537993216;

pub const LINUX_REBOOT_CMD_RESTART: u32 = 0x01234567;
pub const LINUX_REBOOT_CMD_HALT: u32 = 0xcdef0123;
pub const LINUX_REBOOT_CMD_POWER_OFF: u32 = 0x4321fedc;
pub const LINUX_REBOOT_CMD_RESTART2: u32 = 0xa1b2c3d4;

/// Syscall 109: Reboot the machine or initiate ACPI poweroff.
pub fn handle_reboot(magic1: u64, magic2: u64, cmd: u64, _arg: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    let uid = unsafe { keira_task::scheduler::get_current_uid() };
    if uid != 0 {
        return errno_to_ret(EPERM);
    }

    let m1 = magic1 as u32;
    let m2 = magic2 as u32;
    if m1 != LINUX_REBOOT_MAGIC1
        || (m2 != LINUX_REBOOT_MAGIC2
            && m2 != LINUX_REBOOT_MAGIC2A
            && m2 != LINUX_REBOOT_MAGIC2B
            && m2 != LINUX_REBOOT_MAGIC2C)
    {
        return errno_to_ret(EINVAL);
    }

    match cmd as u32 {
        LINUX_REBOOT_CMD_RESTART | LINUX_REBOOT_CMD_RESTART2 => {
            #[cfg(not(test))]
            {
                keira_io::vga::print_str("[kernel] Restarting system via ACPI...\n");
                keira_arch::power::acpi::reboot();
            }
            #[cfg(test)]
            0
        }
        LINUX_REBOOT_CMD_POWER_OFF | LINUX_REBOOT_CMD_HALT => {
            #[cfg(not(test))]
            {
                keira_io::vga::print_str("[kernel] Powering off system via ACPI...\n");
                keira_arch::power::acpi::poweroff();
            }
            #[cfg(test)]
            0
        }
        _ => errno_to_ret(EINVAL),
    }
}
