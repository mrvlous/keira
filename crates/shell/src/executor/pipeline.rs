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

//! Subsystem module: pipeline.

pub mod pipe {
    use crate::executor::dispatch::entry::execute_command;

    /// Check if command line contains a pipeline operator '|' and execute both stages.
    pub fn execute_pipeline(trimmed: &str) -> bool {
        if let Some(pipe_pos) = trimmed.find('|') {
            let cmd1_part = trimmed[..pipe_pos].trim();
            let cmd2_part = trimmed[pipe_pos + 1..].trim();
            if !cmd1_part.is_empty() && !cmd2_part.is_empty() {
                // SAFETY: Pipeline runs synchronously in supervisor shell with exclusive
                // access to `keira_io::vga` redirection globals.
                unsafe {
                    keira_io::vga::REDIRECT_TO_FILE = true;
                    keira_io::vga::REDIRECT_LEN = 0;
                    keira_io::vga::REDIRECT_BUFFER = [0; 4096];
                }

                execute_command(cmd1_part);

                // SAFETY: `copy_len` is clamped to 4096 and supervisor holds exclusive
                // access to `keira_io::vga` pipe and redirection buffers.
                unsafe {
                    keira_io::vga::REDIRECT_TO_FILE = false;
                    let redirect_len = keira_io::vga::REDIRECT_LEN;
                    keira_io::vga::PIPE_BUFFER = [0; 4096];
                    let copy_len = core::cmp::min(redirect_len, 4096);
                    keira_io::vga::PIPE_BUFFER[..copy_len]
                        .copy_from_slice(&keira_io::vga::REDIRECT_BUFFER[..copy_len]);
                    keira_io::vga::PIPE_LEN = copy_len;
                    keira_io::vga::PIPE_ACTIVE = true;
                    keira_io::vga::PIPE_READ_INDEX = 0;
                }

                execute_command(cmd2_part);

                // SAFETY: Stage 2 has finished and supervisor holds exclusive access to
                // reset `keira_io::vga` pipe state.
                unsafe {
                    keira_io::vga::PIPE_ACTIVE = false;
                    keira_io::vga::PIPE_LEN = 0;
                }
                return true;
            }
        }
        false
    }
}

pub use self::pipe::*;
pub mod redirect {
    use keira_io::vga;

    use crate::executor::dispatch::router::execute_command_inner;

    /// Parse input redirection `<` and load file into VGA pipe buffer.
    pub fn parse_input_redirection(cmd: &str) -> (&str, Option<&str>) {
        if let Some(pos) = cmd.find('<') {
            let cmd_part = &cmd[..pos];
            let file_part = &cmd[pos + 1..];
            let filename = file_part.trim();
            if !filename.is_empty() {
                return (cmd_part.trim(), Some(filename));
            }
        }
        (cmd, None)
    }

    /// Parse output redirection `>` or `>>` returning base command, optional target file and append flag.
    pub fn parse_output_redirection(cmd: &str) -> (&str, Option<&str>, bool) {
        if let Some(pos) = cmd.find(">>") {
            let cmd_part = &cmd[..pos];
            let file_part = &cmd[pos + 2..];
            let filename = file_part.trim();
            if !filename.is_empty() {
                return (cmd_part.trim(), Some(filename), true);
            }
        } else if let Some(pos) = cmd.find('>') {
            let cmd_part = &cmd[..pos];
            let file_part = &cmd[pos + 1..];
            let filename = file_part.trim();
            if !filename.is_empty() {
                return (cmd_part.trim(), Some(filename), false);
            }
        }
        (cmd, None, false)
    }

    /// Execute command with redirected output captured and persisted to VFS.
    ///
    /// # Safety
    /// Modifies global static redirection flags and buffers in `keira_io::vga`.
    pub unsafe fn execute_with_redirection(
        actual_cmd: &str,
        target_file: Option<&str>,
        is_append: bool,
        input_file: Option<&str>,
    ) {
        if let Some(filename) = target_file {
            keira_io::vga::REDIRECT_TO_FILE = true;
            keira_io::vga::REDIRECT_LEN = 0;
            keira_io::vga::REDIRECT_BUFFER = [0; 4096];

            execute_command_inner(actual_cmd.trim());

            keira_io::vga::REDIRECT_TO_FILE = false;

            if let Err(e) = keira_fs::fat::create_file(filename) {
                if e != "File or directory already exists" {
                    vga::set_color(vga::Color::LightRed, vga::Color::Black);
                    vga::print_str("Error creating redirection file: ");
                    vga::print_str(e);
                    vga::print_str("\n");
                    vga::set_color(vga::Color::White, vga::Color::Black);
                    if input_file.is_some() {
                        keira_io::vga::PIPE_ACTIVE = false;
                    }
                    return;
                }
            }

            let content = &keira_io::vga::REDIRECT_BUFFER[..keira_io::vga::REDIRECT_LEN];
            let res = if is_append {
                keira_fs::fat::append_file_content(filename, content).map(|_| ())
            } else {
                keira_fs::fat::write_file_content(filename, content)
            };

            match res {
                Ok(_) => {}
                Err(e) => {
                    vga::set_color(vga::Color::LightRed, vga::Color::Black);
                    vga::print_str("Error writing redirected output: ");
                    vga::print_str(e);
                    vga::print_str("\n");
                    vga::set_color(vga::Color::White, vga::Color::Black);
                }
            }
        } else {
            execute_command_inner(actual_cmd.trim());
        }

        if input_file.is_some() {
            keira_io::vga::PIPE_ACTIVE = false;
            keira_io::vga::PIPE_LEN = 0;
        }
    }
}

pub use self::redirect::*;
