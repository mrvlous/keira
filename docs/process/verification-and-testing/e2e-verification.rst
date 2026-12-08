.. SPDX-License-Identifier: GPL-2.0-only


End-to-End QEMU Verification Suite
==================================

``scripts/selftests/e2e_suite.py`` and the modular ``scripts/selftests/e2e/``
package provide full dual-architecture (``x86_64`` and ``i686``) end-to-end
system verification under headless QEMU.

Suite Architecture
------------------

- ``scripts/selftests/e2e/http_server.py``: Thread-safe local HTTP server
  (``10.0.2.2:8091``) serving JSON and binary test payloads.
- ``scripts/selftests/e2e/monitor.py``: QEMU HMP UNIX socket client,
  deterministic 8x16 VGA font OCR and PNG screendump capture into
  ``build/e2e_screenshots/``.
- ``scripts/selftests/e2e/supervisor.py``: Verifies all 41 Ring 0 supervisor
  diagnostic commands and aliases.
- ``scripts/selftests/e2e/suites.py``: Executes pure Ring 0 bare ISO checks,
  coreutils, procfs, local HTTP and public TLS 1.3 HTTPS API fetches,
  read-write EXT4 persistence with host ``e2fsck -fn``, native ``kcc``
  compilation, all 9 userland test suites and ``sh`` scripting.

Usage
-----

.. code-block:: bash

   # Run full dual-architecture verification (x86_64 & i686)
   make test-e2e

   # Run offline without public internet endpoints
   make test-e2e E2E_ARGS="--offline"

   # Target a single architecture
   python3 scripts/selftests/e2e_suite.py --arch x86_64
