.. SPDX-License-Identifier: GPL-2.0-only

Terminal Color Palette & UI Styling
===================================

Visual Hierarchy & Palette
--------------------------

The supervisor console styling in ``crates/shell/src/ui/`` defines high-contrast visual styling suitable for both VGA text displays and serial console terminals.

Console Color Encoding
----------------------

* **Standard Prompt (``ring0@keira:/# ``)**: Rendered in high-intensity green on dark backgrounds to distinguish supervisor shell input from Ring 3 userland shells.
* **Informational Logs (``[INFO]``)**: Cyan prefix formatting.
* **Success Confirmations (``[DONE]``)**: Green prefix formatting.
* **Warnings & Alerts (``[WARN]``)**: Yellow bold formatting.
* **Errors & Traps (``[ERR]``)**: Bright red bold formatting.

ANSI Escape Compatibility
-------------------------

When output is directed to serial COM1 (``115200 8N1``), formatting strings emit standard ANSI escape sequences (``\x1b[32m``, ``\x1b[0m``), ensuring uniform rendering across modern terminal emulators.
