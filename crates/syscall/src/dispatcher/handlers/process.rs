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

//! Process lifecycle, execution and identity system call handlers.

#[cfg(not(target_arch = "x86"))]
use keira_fs::elf::loader::load_elf;
use keira_io::vga;
#[cfg(not(target_arch = "x86"))]
use keira_mem::{pmm, vmm};
#[cfg(not(target_arch = "x86"))]
use keira_task::scheduler::spawn_user;
use keira_task::scheduler::{
    fork_current_task, get_current_egid, get_current_euid, get_current_gid, get_current_pgid,
    get_current_uid, get_task_pgid, set_current_gid, set_current_uid, set_task_pgid,
    setsid_current, sys_waitpid, wait_for_task, CURRENT_TASK_IDX, TASKS,
};

#[cfg(target_arch = "x86")]
use crate::user_copy::ENOSYS;
use crate::user_copy::{
    copy_from_user, copy_to_user, errno_to_ret, read_user_string, validate_user_ptr, EACCES,
    EAGAIN, ECHILD, EFAULT, EINVAL, ENOENT, ENOMEM, ENOTDIR, EPERM, ESRCH,
};

/// Syscall 1: Print character to VGA console.
pub fn handle_putc(arg1: u64) -> u64 {
    let c = arg1 as u8;
    let slice = [c];
    if let Ok(s) = core::str::from_utf8(&slice) {
        vga::print_str(s);
    }
    0
}

/// Syscall 2: Exit user mode / terminate process.
pub fn handle_exit(arg1: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked so `CURRENT_TASK_IDX` is stable.
    let current_idx = unsafe { CURRENT_TASK_IDX };
    let exit_code = arg1 as i32;
    if current_idx != 0 {
        // SAFETY: `current_idx` is a valid non-zero task slot and `SCHEDULER_LOCK` is not held.
        unsafe {
            if let Some(ref mut task) = keira_task::scheduler::TASKS[current_idx] {
                if task.clear_child_tid != 0 {
                    let ctid = task.clear_child_tid;
                    task.clear_child_tid = 0;
                    let zero: u32 = 0;
                    let _ = copy_to_user(ctid, &zero.to_ne_bytes());
                    let _ = crate::dispatcher::handlers::ipc::wake_futex_tasks(ctid as usize, 1);
                }
            }
            keira_task::scheduler::exit_current(exit_code);
        }
        0
    } else {
        crate::dispatcher::mark_user_exit_pending();
        exit_code as u64
    }
}

/// Syscall 3: Sleep current thread for specified milliseconds.
pub fn handle_sleep(arg1: u64) -> u64 {
    let ms = arg1;
    let start = keira_arch::get_uptime_ms();
    #[cfg(not(test))]
    while keira_arch::get_uptime_ms().saturating_sub(start) < ms {
        // SAFETY: Ring 0 sleep loop safely enables interrupts to yield until the next timer tick.
        unsafe {
            core::arch::asm!("sti; int 32; cli");
        }
    }
    #[cfg(test)]
    {
        let _ = (ms, start);
    }
    0
}

/// Syscall 4: Retrieve system uptime in milliseconds.
pub fn handle_uptime() -> u64 {
    keira_arch::get_uptime_ms()
}

/// Syscall 5: Execute ELF user program with argument passing.
pub fn handle_exec(arg1: u64, arg2: u64) -> u64 {
    let filename_ptr = arg1 as *const u8;
    let mut name_buf = [0u8; 128];
    // SAFETY: `read_user_string` checks null, user bounds and page mappings into `name_buf`.
    let len = match unsafe { read_user_string(filename_ptr, &mut name_buf) } {
        Ok(l) => l,
        Err(e) => return errno_to_ret(e),
    };

    if let Ok(filename_str) = core::str::from_utf8(&name_buf[..len]) {
        // SAFETY: Syscall runs with interrupts masked so `CURRENT_TASK_IDX` is stable.
        let task_id = unsafe { CURRENT_TASK_IDX };
        if !keira_task::security::check_path_access(
            task_id as u64,
            filename_str,
            keira_task::security::MAC_EXEC,
        ) {
            return errno_to_ret(EACCES);
        }

        // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
        let euid = unsafe { get_current_euid() };
        // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
        let egid = unsafe { get_current_egid() };
        if keira_fs::vfs::check_access(filename_str, keira_fs::vfs::X_OK, euid, egid).is_err() {
            return errno_to_ret(EACCES);
        }

        let mut arg_storage: [[u8; 128]; 16] = [[0u8; 128]; 16];
        let mut arg_slices: [&str; 16] = [""; 16];
        let mut argc = 0;

        if arg2 != 0 {
            #[cfg(target_arch = "x86_64")]
            let ptr_size = 8;
            #[cfg(target_arch = "x86")]
            let ptr_size = 4;

            for (i, storage) in arg_storage.iter_mut().enumerate() {
                let mut ptr_bytes = [0u8; 8];
                // SAFETY: `copy_from_user` checks user bounds and readable pages for `ptr_bytes`.
                if unsafe {
                    copy_from_user(
                        &mut ptr_bytes[..ptr_size],
                        arg2 + (i as u64 * ptr_size as u64),
                    )
                }
                .is_ok()
                {
                    let user_str_ptr = if ptr_size == 8 {
                        u64::from_le_bytes(ptr_bytes) as usize
                    } else {
                        u32::from_le_bytes([ptr_bytes[0], ptr_bytes[1], ptr_bytes[2], ptr_bytes[3]])
                            as usize
                    };
                    if user_str_ptr == 0 {
                        break;
                    }
                    // SAFETY: `read_user_string` validates bounds and pages into `storage`.
                    if let Ok(l) = unsafe { read_user_string(user_str_ptr as *const u8, storage) } {
                        if let Ok(s) = core::str::from_utf8(&storage[..l]) {
                            arg_slices[i] = s;
                            argc += 1;
                        }
                    }
                } else {
                    break;
                }
            }
        }

        if argc == 0 {
            arg_slices[0] = filename_str;
            argc = 1;
        }

        let mut target_binary = filename_str;
        let mut interp_buf = [0u8; 128];
        let mut shebang_arg_slices: [&str; 18] = [""; 18];
        let mut is_shebang = false;

        let mut shebang_hdr = [0u8; 128];
        if let Ok(hdr_len) = keira_fs::vfs::read_file_offset(filename_str, 0, &mut shebang_hdr) {
            if hdr_len >= 2 && shebang_hdr[0] == b'#' && shebang_hdr[1] == b'!' {
                if let Some((interpreter, opt_arg)) =
                    keira_fs::elf::parse_shebang(&shebang_hdr[..hdr_len])
                {
                    let resolved = interpreter;
                    let rbytes = resolved.as_bytes();
                    if rbytes.len() <= interp_buf.len() {
                        interp_buf[..rbytes.len()].copy_from_slice(rbytes);
                        if let Ok(s) = core::str::from_utf8(&interp_buf[..rbytes.len()]) {
                            target_binary = s;
                            let mut scount = 0;
                            shebang_arg_slices[scount] = s;
                            scount += 1;
                            if let Some(arg) = opt_arg {
                                shebang_arg_slices[scount] = arg;
                                scount += 1;
                            }
                            shebang_arg_slices[scount] = filename_str;
                            scount += 1;
                            for &arg in arg_slices.iter().take(argc).skip(1) {
                                if scount < 16 {
                                    shebang_arg_slices[scount] = arg;
                                    scount += 1;
                                }
                            }
                            argc = scount;
                            is_shebang = true;
                        }
                    }
                }
            }
        }

        let exec_args = if is_shebang {
            if !keira_fs::vfs::exists(target_binary) {
                return errno_to_ret(ENOENT);
            }
            &shebang_arg_slices[..argc]
        } else {
            &arg_slices[..argc]
        };

        #[cfg(target_arch = "x86")]
        {
            let _ = (filename_str, target_binary, exec_args);
            return errno_to_ret(ENOSYS);
        }

        #[cfg(not(target_arch = "x86"))]
        // SAFETY: Ring 0 syscall owns `child_pml4` and mapped stack pages before `spawn_user`.
        unsafe {
            let child_pml4 = match vmm::clone_kernel_pml4() {
                Ok(p) => p,
                Err(_) => return errno_to_ret(ENOMEM),
            };
            let parent_pml4 = vmm::active_pml4();
            vmm::switch_address_space(child_pml4);

            let entry_point = match load_elf(target_binary) {
                Ok(ep) => {
                    let elf_bytes = keira_fs::elf::last_loaded_elf_slice();
                    let _ = keira_crypto::tpm::measure_binary(elf_bytes, target_binary);
                    ep
                }
                Err(_) => {
                    vmm::switch_address_space(parent_pml4);
                    #[cfg(target_arch = "x86_64")]
                    vmm::free_user_pages(child_pml4, 0x600000000000);
                    #[cfg(target_arch = "x86")]
                    vmm::free_user_pages(child_pml4, 0x0200_0000);
                    return errno_to_ret(ENOENT);
                }
            };

            let (stack_aslr, mmap_aslr, brk_aslr) = keira_task::generate_task_aslr_offsets();

            let stack_pages = 256;
            #[cfg(target_arch = "x86_64")]
            let (stack_bottom, top_stack_page): (u64, u64) = (
                0x7FFFFFD80000 - stack_aslr,
                (0x7FFFFFE00000 - stack_aslr) - pmm::PAGE_SIZE,
            );
            #[cfg(target_arch = "x86")]
            let (stack_bottom, top_stack_page): (u64, u64) = (
                0x07F00000 - stack_aslr,
                (0x07FFF000 - stack_aslr) - pmm::PAGE_SIZE,
            );

            for p in 0..stack_pages {
                let page_vaddr = stack_bottom + (p * pmm::PAGE_SIZE);
                let Some(frame) = pmm::alloc_frame() else {
                    vmm::switch_address_space(parent_pml4);
                    vmm::free_user_pages(child_pml4, top_stack_page + pmm::PAGE_SIZE);
                    return errno_to_ret(ENOMEM);
                };
                #[cfg(target_arch = "x86_64")]
                let stack_flags =
                    vmm::PAGE_USER | vmm::PAGE_WRITABLE | vmm::PAGE_PRESENT | vmm::PAGE_NO_EXECUTE;
                #[cfg(not(target_arch = "x86_64"))]
                let stack_flags = vmm::PAGE_USER | vmm::PAGE_WRITABLE | vmm::PAGE_PRESENT;
                if vmm::map_page(page_vaddr, frame, stack_flags).is_err() {
                    pmm::free_frame(frame);
                    vmm::switch_address_space(parent_pml4);
                    vmm::free_user_pages(child_pml4, top_stack_page + pmm::PAGE_SIZE);
                    return errno_to_ret(ENOMEM);
                }
                let ptr = page_vaddr as *mut u8;
                core::ptr::write_bytes(ptr, 0, pmm::PAGE_SIZE as usize);
            }

            let ptr = top_stack_page as *mut u8;
            #[cfg(target_arch = "x86_64")]
            let initial_user_rsp =
                keira_task::stack::setup_user_stack_64(ptr, top_stack_page, exec_args, entry_point);
            #[cfg(target_arch = "x86")]
            let initial_user_rsp =
                keira_task::stack::setup_user_stack_32(ptr, top_stack_page, exec_args, entry_point);

            vmm::switch_address_space(parent_pml4);

            let stack_charge = stack_pages * pmm::PAGE_SIZE;
            match spawn_user("user_app", entry_point, initial_user_rsp, child_pml4) {
                Ok(pid) => {
                    if keira_task::charge_task_memory(pid, stack_charge).is_err() {
                        keira_task::release_task_cgroup_accounting(pid);
                        let tasks = &mut *core::ptr::addr_of_mut!(keira_task::scheduler::TASKS);
                        tasks[pid] = None;
                        vmm::switch_address_space(parent_pml4);
                        vmm::free_user_pages(child_pml4, top_stack_page + pmm::PAGE_SIZE);
                        return errno_to_ret(ENOMEM);
                    }
                    if let Some(ref mut task) = keira_task::scheduler::TASKS[pid] {
                        task.set_comm(filename_str);
                        task.set_cmdline(exec_args);
                        task.stack_aslr_offset = stack_aslr;
                        task.mmap_aslr_offset = mmap_aslr;
                        task.brk_aslr_offset = brk_aslr;
                        task.program_break += brk_aslr;
                        task.program_break_start += brk_aslr;
                        for fd_entry in &task.fds {
                            if fd_entry.is_open {
                                if fd_entry.is_socket {
                                    keira_net::socket::dup_socket(fd_entry.socket_id as u64);
                                } else if fd_entry.is_pipe {
                                    keira_ipc::pipe::dup_pipe_endpoint(
                                        fd_entry.pipe_id,
                                        fd_entry.pipe_write,
                                    );
                                }
                            }
                        }
                    }
                    pid as u64
                }
                Err(e) => {
                    vmm::free_user_pages(child_pml4, top_stack_page + pmm::PAGE_SIZE);
                    if e == keira_task::ERR_RLIMIT_NPROC {
                        errno_to_ret(EAGAIN)
                    } else {
                        errno_to_ret(ENOMEM)
                    }
                }
            }
        }
    } else {
        errno_to_ret(EINVAL)
    }
}

/// Syscall 13: Wait for specific task termination.
pub fn handle_wait(arg1: u64) -> u64 {
    let child_id = arg1 as usize;
    // SAFETY: Called from Ring 0 syscall task context without holding `SCHEDULER_LOCK`.
    unsafe {
        wait_for_task(child_id);
    }
    0
}

/// Syscall 14: Get current process identifier.
pub fn handle_getpid() -> u64 {
    // SAFETY: Syscall runs with interrupts masked so `CURRENT_TASK_IDX` is stable.
    unsafe { CURRENT_TASK_IDX as u64 }
}

/// Syscall 15: Get current working directory.
pub fn handle_getcwd(arg1: u64, arg2: u64) -> u64 {
    let buf_ptr = arg1;
    let len = arg2;
    // SAFETY: Interrupts are masked for `TASKS`; `copy_to_user` validates `buf_ptr` before writes.
    unsafe {
        let task = &TASKS[CURRENT_TASK_IDX];
        if let Some(t) = task {
            let to_copy = (t.cwd_len).min(len as usize);
            if copy_to_user(buf_ptr, &t.cwd[..to_copy]).is_ok() {
                if to_copy < len as usize {
                    let _ = copy_to_user(buf_ptr + to_copy as u64, &[0u8]);
                }
                return to_copy as u64;
            }
        }
    }
    errno_to_ret(EFAULT)
}

/// Normalizes a relative or absolute path against a current working directory base.
pub fn normalize_path(cwd: &str, target: &str, out: &mut [u8]) -> Result<usize, i64> {
    if target.is_empty() {
        if cwd.len() > out.len() {
            return Err(EINVAL);
        }
        out[..cwd.len()].copy_from_slice(cwd.as_bytes());
        return Ok(cwd.len());
    }

    let mut segments: [&str; 32] = [""; 32];
    let mut seg_count = 0;

    if !target.starts_with('/') {
        for seg in cwd.split('/') {
            if !seg.is_empty() && seg != "." {
                if seg_count < segments.len() {
                    segments[seg_count] = seg;
                    seg_count += 1;
                } else {
                    return Err(EINVAL);
                }
            }
        }
    }

    for seg in target.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        } else if seg == ".." {
            seg_count = seg_count.saturating_sub(1);
        } else if seg_count < segments.len() {
            segments[seg_count] = seg;
            seg_count += 1;
        } else {
            return Err(EINVAL);
        }
    }

    if seg_count == 0 {
        if out.is_empty() {
            return Err(EINVAL);
        }
        out[0] = b'/';
        return Ok(1);
    }

    let mut written = 0;
    for &seg in &segments[..seg_count] {
        if written + 1 + seg.len() > out.len() {
            return Err(EINVAL);
        }
        out[written] = b'/';
        written += 1;
        out[written..written + seg.len()].copy_from_slice(seg.as_bytes());
        written += seg.len();
    }

    Ok(written)
}

/// Syscall 16: Change current working directory.
pub fn handle_chdir(arg1: u64) -> u64 {
    let path_ptr = arg1 as *const u8;
    let mut path_buf = [0u8; 128];
    // SAFETY: `read_user_string` checks null, user bounds and page mappings into `path_buf`.
    let len = match unsafe { read_user_string(path_ptr, &mut path_buf) } {
        Ok(l) => l,
        Err(e) => return errno_to_ret(e),
    };

    let target_str = match core::str::from_utf8(&path_buf[..len]) {
        Ok(s) => s,
        Err(_) => return errno_to_ret(EINVAL),
    };

    // SAFETY: Interrupts are masked in syscall context while updating `TASKS[CURRENT_TASK_IDX]`.
    unsafe {
        let task = &mut TASKS[CURRENT_TASK_IDX];
        if let Some(t) = task {
            let current_cwd = core::str::from_utf8(&t.cwd[..t.cwd_len]).unwrap_or("/");

            let mut resolved_buf = [0u8; 128];
            let resolved_len = match normalize_path(current_cwd, target_str, &mut resolved_buf) {
                Ok(l) => l,
                Err(e) => return errno_to_ret(e),
            };

            let resolved_str = match core::str::from_utf8(&resolved_buf[..resolved_len]) {
                Ok(s) => s,
                Err(_) => return errno_to_ret(EINVAL),
            };

            if !keira_fs::vfs::exists(resolved_str) {
                return errno_to_ret(ENOENT);
            }

            if !keira_fs::vfs::is_dir(resolved_str) {
                return errno_to_ret(ENOTDIR);
            }

            t.cwd_len = resolved_len;
            t.cwd[..resolved_len].copy_from_slice(&resolved_buf[..resolved_len]);
            0
        } else {
            errno_to_ret(EFAULT)
        }
    }
}

/// Syscall 30: Fork current process.
pub fn handle_fork() -> u64 {
    // SAFETY: Called from Ring 0 syscall entry without `SCHEDULER_LOCK`; `child_pid` is new.
    unsafe {
        match fork_current_task() {
            Ok(child_pid) => {
                if let Some(ref task) = keira_task::scheduler::TASKS[child_pid] {
                    for fd_entry in &task.fds {
                        if fd_entry.is_open {
                            if fd_entry.is_socket {
                                keira_net::socket::dup_socket(fd_entry.socket_id as u64);
                            } else if fd_entry.is_pipe {
                                keira_ipc::pipe::dup_pipe_endpoint(
                                    fd_entry.pipe_id,
                                    fd_entry.pipe_write,
                                );
                            }
                        }
                    }
                }
                child_pid as u64
            }
            Err(e) => {
                if e == keira_task::ERR_RLIMIT_NPROC {
                    errno_to_ret(EAGAIN)
                } else {
                    errno_to_ret(ENOMEM)
                }
            }
        }
    }
}

/// Syscall 41: Clone thread or process with shared address space and POSIX clone flags.
pub fn handle_clone_thread(arg1: u64, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> u64 {
    let flags = arg1;
    let child_stack = arg2;
    let ptid = arg3;
    let ctid = arg4;
    let newtls = arg5;

    if ptid != 0 {
        if !ptid.is_multiple_of(4) {
            return errno_to_ret(EFAULT);
        }
        // SAFETY: `ptid` is non-null and 4-byte aligned; `validate_user_ptr` checks writable pages.
        if let Err(e) = unsafe { validate_user_ptr(ptid, 4, true) } {
            return errno_to_ret(e);
        }
    }
    if ctid != 0 {
        if !ctid.is_multiple_of(4) {
            return errno_to_ret(EFAULT);
        }
        // SAFETY: `ctid` is non-null and 4-byte aligned; `validate_user_ptr` checks writable pages.
        if let Err(e) = unsafe { validate_user_ptr(ctid, 4, true) } {
            return errno_to_ret(e);
        }
    }

    // SAFETY: `ptid` and `ctid` were validated above; `SCHEDULER_LOCK` is not held here.
    unsafe {
        match keira_task::clone_current_task(flags, child_stack, ptid, ctid, newtls) {
            Ok(child_pid) => {
                if let Some(ref task) = keira_task::scheduler::TASKS[child_pid] {
                    for fd_entry in &task.fds {
                        if fd_entry.is_open {
                            if fd_entry.is_socket {
                                keira_net::socket::dup_socket(fd_entry.socket_id as u64);
                            } else if fd_entry.is_pipe {
                                keira_ipc::pipe::dup_pipe_endpoint(
                                    fd_entry.pipe_id,
                                    fd_entry.pipe_write,
                                );
                            }
                        }
                    }
                }
                child_pid as u64
            }
            Err(e) => {
                if e == keira_task::ERR_RLIMIT_NPROC {
                    errno_to_ret(EAGAIN)
                } else {
                    errno_to_ret(ENOMEM)
                }
            }
        }
    }
}

/// Syscall 59: Process control options (name set/get).
pub fn handle_prctl(arg1: u64, arg2: u64) -> u64 {
    let option = arg1 as i32;
    match option {
        15 => {
            // SAFETY: `validate_user_ptr` checks `arg2` bounds and readable pages for 16 bytes.
            if let Err(e) = unsafe { validate_user_ptr(arg2, 16, false) } {
                return errno_to_ret(e);
            }
            0
        }
        16 => {
            // SAFETY: `validate_user_ptr` checks `arg2` bounds and writable pages for 16 bytes.
            if let Err(e) = unsafe { validate_user_ptr(arg2, 16, true) } {
                return errno_to_ret(e);
            }
            let name = b"keira_task\0";
            // SAFETY: `arg2` was validated writable for 16 bytes above and `name` fits within it.
            if unsafe { copy_to_user(arg2, name) }.is_ok() {
                0
            } else {
                errno_to_ret(EFAULT)
            }
        }
        _ => errno_to_ret(EINVAL),
    }
}

/// Syscall 60: Get current user ID.
pub fn handle_getuid() -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    unsafe { get_current_uid() as u64 }
}

/// Syscall 61: Set current user ID.
pub fn handle_setuid(arg1: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked while updating `TASKS[CURRENT_TASK_IDX]`.
    unsafe {
        match set_current_uid(arg1 as u32) {
            Ok(()) => 0,
            Err(_) => errno_to_ret(EPERM),
        }
    }
}

/// Syscall 62: Wait for process status changes.
pub fn handle_waitpid(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    // SAFETY: `arg2` is checked aligned and writable; `status` is stack storage without locks.
    unsafe {
        if arg2 != 0 {
            if !arg2.is_multiple_of(4) {
                return errno_to_ret(EFAULT);
            }
            if let Err(e) = validate_user_ptr(arg2, 4, true) {
                return errno_to_ret(e);
            }
        }
        let mut status: i32 = 0;
        let status_ptr = if arg2 != 0 {
            &mut status as *mut i32
        } else {
            core::ptr::null_mut()
        };
        let target_pid: i64 = {
            #[cfg(target_arch = "x86")]
            {
                (arg1 as i32) as i64
            }
            #[cfg(not(target_arch = "x86"))]
            {
                arg1 as i64
            }
        };
        match sys_waitpid(target_pid, status_ptr, arg3 as i32) {
            Ok(reaped_pid) => {
                if reaped_pid > 0 && arg2 != 0 {
                    if let Err(e) = copy_to_user(arg2, &status.to_ne_bytes()) {
                        return errno_to_ret(e);
                    }
                }
                reaped_pid as u64
            }
            Err(e) => {
                if e == "EINVAL" {
                    errno_to_ret(EINVAL)
                } else if e == "EFAULT" {
                    errno_to_ret(EFAULT)
                } else {
                    errno_to_ret(ECHILD)
                }
            }
        }
    }
}

/// Syscall 63: Get parent process ID.
pub fn handle_getppid() -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading `TASKS[CURRENT_TASK_IDX]`.
    unsafe {
        let task = &TASKS[CURRENT_TASK_IDX];
        if let Some(t) = task {
            t.parent_id as u64
        } else {
            0
        }
    }
}

/// Syscall 68: Get current group ID.
pub fn handle_getgid() -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    unsafe { get_current_gid() as u64 }
}

/// Syscall 69: Set current group ID.
pub fn handle_setgid(arg1: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked while updating `TASKS[CURRENT_TASK_IDX]`.
    unsafe {
        match set_current_gid(arg1 as u32) {
            Ok(()) => 0,
            Err(_) => errno_to_ret(EPERM),
        }
    }
}

/// Syscall 90: Get effective user ID.
pub fn handle_geteuid() -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    unsafe { get_current_euid() as u64 }
}

/// Syscall 91: Get effective group ID.
pub fn handle_getegid() -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task credentials.
    unsafe { get_current_egid() as u64 }
}

/// Syscall 111: Set process group ID.
pub fn handle_setpgid(arg1: u64, arg2: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked while updating target `TASKS` pgid.
    unsafe {
        match set_task_pgid(arg1 as usize, arg2 as usize) {
            Ok(()) => 0,
            Err("No such process") => errno_to_ret(ESRCH),
            Err("Invalid process ID") | Err("Invalid process group ID") => errno_to_ret(EINVAL),
            Err(_) => errno_to_ret(EPERM),
        }
    }
}

/// Syscall 112: Get process group ID of current process.
pub fn handle_getpgrp() -> u64 {
    // SAFETY: Syscall runs with interrupts masked while reading current task pgid.
    unsafe { get_current_pgid() as u64 }
}

/// Syscall 113: Get process group ID of specified process.
pub fn handle_getpgid(arg1: u64) -> u64 {
    if arg1 == 0 {
        return handle_getpgrp();
    }
    // SAFETY: Syscall runs with interrupts masked while reading target `TASKS` pgid.
    unsafe {
        match get_task_pgid(arg1 as usize) {
            Ok(pgid) => pgid as u64,
            Err("Invalid process ID") => errno_to_ret(EINVAL),
            Err(_) => errno_to_ret(ESRCH),
        }
    }
}

/// Syscall 114: Create a new session and set process group ID.
pub fn handle_setsid() -> u64 {
    // SAFETY: Syscall runs with interrupts masked while updating `TASKS[CURRENT_TASK_IDX]`.
    unsafe {
        match setsid_current() {
            Ok(sid) => sid as u64,
            Err(_) => errno_to_ret(EPERM),
        }
    }
}
