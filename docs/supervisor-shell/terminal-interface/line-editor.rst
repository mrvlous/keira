.. SPDX-License-Identifier: GPL-2.0-only

Interactive Line Editor & History Buffer
========================================

Line Editing Architecture
-------------------------

The supervisor console line editor in ``crates/shell/src/terminal/input.rs`` (``shell_handle_keypress``), ``crates/shell/src/history/`` and ``crates/shell/src/autocomplete/`` provides interactive command input into a 256-byte ``INPUT_BUFFER`` (``BUFFER_SIZE = 256``).

Interactive Editing Keystrokes
------------------------------

* **Line Cancel (``Ctrl+C``)**: Aborts the current input line, resets ``BUFFER_LEN`` to zero and reprints the prompt (or dispatches ``SIGINT`` when a foreground user job is active).
* **Screen Redraw (``Ctrl+L``)**: Reinitializes the VGA console in ``vga::Color::White`` on ``vga::Color::Black`` and redraws the prompt and active ``INPUT_BUFFER``.
* **Character Deletion (Backspace)**: Removes the trailing byte from ``INPUT_BUFFER`` and calls ``vga::backspace()``.
* **History Traversal (Up / Down Arrows)**: ``KEY_UP`` (``0x80``) and ``KEY_DOWN`` (``0x81``) cycle through previous commands stored in the 16-entry circular ``HISTORY`` ring buffer (``HISTORY_SIZE = 16``).
* **Tab Completion (``Tab``)**: Invokes ``handle_autocomplete()`` to match registered supervisor command names and complete unambiguous prefixes.
