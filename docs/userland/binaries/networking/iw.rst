.. SPDX-License-Identifier: GPL-2.0-only


iw
==

``iw`` is the Ring 3 wireless LAN diagnostic utility in
``userland/netutils/iw.c``.

Synopsis
--------

.. code-block:: text

   iw [dev | status | help]

Description
-----------

``iw`` reads ``/proc/net/wireless`` and displays active IEEE 802.11 interface
telemetry:

- ``iw dev``: Reports detected wireless hardware (``wlan0``) or indicates when
  no wireless controller is present on the PCI/USB bus.
- ``iw status`` (or ``iw`` with no arguments): Prints the raw
  ``/proc/net/wireless`` table (link quality, signal level, noise level and
  packet counters).
- ``iw help`` (or ``-h`` / ``--help``): Prints usage information.
