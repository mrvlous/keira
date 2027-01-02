.. SPDX-License-Identifier: GPL-2.0-only

End-to-End QEMU Verification Suite
==================================

``scripts/selftests/e2e_suite.py`` and the modular ``scripts/selftests/e2e/``
package provide dual-architecture (``x86_64`` and ``i686``) end-to-end
checks under headless QEMU.

Suite Architecture
------------------

- ``scripts/selftests/e2e/http_server.py``: Thread-safe local HTTP server
  (``10.0.2.2:8091``) serving JSON and binary test payloads.
- ``scripts/selftests/e2e/monitor.py``: QEMU HMP UNIX socket client,
  deterministic 8x16 VGA font OCR, PNG screendump capture into
  ``build/e2e_screenshots/`` and a background COM1 drain that keeps the
  serial pipe from stalling the guest.
- ``scripts/selftests/e2e/supervisor.py``: Verifies the supervisor base
  diagnostic command dispatch including all alias invocations, while
  ``suites.py`` also exercises ``run`` and ``sh`` transitions.
- ``scripts/selftests/e2e/suites.py``: Executes pure Ring 0 bare ISO checks,
  coreutils, procfs, local HTTP and public TLS 1.3 HTTPS API fetches,
  EXT4 read-write checks with host ``e2fsck -fn``, native ``kcc``
  compilation, all 9 userland test binaries and ``sh`` scripting.

The suite uses existing ISO and disk images under ``build/x86/``; it does not
build them. Build the full and bare profiles for each architecture before
running it. The EXT4 check does not verify persistence across a reboot. QEMU
emulates an e1000 network device, so the suite does not validate wireless
drivers or other physical hardware. Public network checks also depend on
external services and internet access.

On i686, ``fork`` and ``clone`` are backed by flat-memory process image
snapshots in kernel BSS (``crates/task/src/scheduler/i686_mem.rs``). Userland
tests such as ``test_threads``, ``test_job_control`` and the ``fork`` cases in
``test_abi`` therefore execute on both architectures; see
:doc:`../../userland/binaries/diagnostics-and-testing/test-threads`.

Usage
-----

.. code-block:: bash

   # Build full and bare images for both architectures
   make full
   make ARCH=x86_64 kernel-iso
   make ARCH=i686 kernel-iso

   # Run dual-architecture verification (x86_64 & i686)
   make test-e2e

   # Run offline without public internet endpoints
   make test-e2e E2E_ARGS="--offline"

   # Target a single architecture
   python3 scripts/selftests/e2e_suite.py --arch x86_64

   # Override screenshot output directory or local HTTP test server port
   python3 scripts/selftests/e2e_suite.py --screenshots-dir build/e2e_screenshots --port 8091
