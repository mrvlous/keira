.. SPDX-License-Identifier: GPL-2.0-only

Interactive Line Editor & History Buffer
========================================

Line Editing Architecture
-------------------------

The supervisor console line editor in ``crates/shell/src/terminal/input.rs`` and ``crates/shell/src/history/`` provides interactive command editing across serial UART and VGA text displays.

Interactive Editing Keystrokes
------------------------------

* **Cursor Movement**: Left Arrow and Right Arrow move the cursor position within the buffer, redrawing the line with appropriate ANSI cursor escape sequences.
* **Line Navigation**: Home (``Ctrl+A``) positions the cursor at the prompt start, while End (``Ctrl+E``) jumps to the line end.
* **Character Deletion**: Backspace removes the character preceding the cursor, while Delete removes the character under the cursor.
* **History Traversal**: Up Arrow and Down Arrow cycle through previous commands stored in the 16-entry circular command history ring buffer.
* **Tab Completion**: Tab key triggers prefix matching against registered supervisor command names, completing unambiguous command tokens automatically.
