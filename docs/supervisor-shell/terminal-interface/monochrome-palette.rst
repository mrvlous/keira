.. SPDX-License-Identifier: GPL-2.0-only

Terminal Color Palette & UI Styling
===================================

Visual Hierarchy & Palette
--------------------------

The supervisor console styling in ``crates/shell/src/terminal/prompt.rs`` and ``crates/shell/src/cmds/`` uses ``keira_io::vga::set_color()`` to enforce the **Standard 3 Monochrome Linux Console Palette** across VGA text mode and serial output.

Console Color Encoding
----------------------

* **Headers, Prompts & Stdout (``vga::Color::White``, ``#FFFFFF``)**: Default stdout, titles and the supervisor prompt (``ring0@keira:/# ``) on a black background (``vga::Color::Black``).
* **Muted & Secondary Text (``vga::Color::LightGrey``, ``#AAAAAA``)**: Boot banner (``print_logo()``), inactive devices and secondary diagnostics.
* **Success Badges (``vga::Color::LightGreen``, ``#55FF55``)**: Status tokens such as ``[OK]``, ``[Mounted]`` and ``RUNNING``.
* **Warning Badges (``vga::Color::Yellow``, ``#FFFF55``)**: Alerts, fallback notices and warnings (``[ WARN ]``, ``Warning``).
* **Error Messages (``vga::Color::LightRed``, ``#FF5555``)**: Critical failures and permission errors (``[FAILED]``, ``Error``, ``error``).

.. caution::

   Non-standard or recreational colors (``Cyan``, ``LightCyan``, ``Magenta``, ``LightBlue`` and ``Brown``) are strictly prohibited across all supervisor shell commands and kernel logs.

Serial & Plain-Text Output
--------------------------

Output directed to serial COM1 (``115200 8N1``) and build logs remains clean plain text without recreational color clutter, preserving readability across terminal emulators and CI log pipelines.
