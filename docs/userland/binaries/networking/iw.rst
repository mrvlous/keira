.. SPDX-License-Identifier: GPL-2.0-only


iw
==

``iw`` is the Ring 3 wireless LAN diagnostic and control utility in
``userland/netutils/iw.c``.

Synopsis
--------

.. code-block:: text

   iw [dev | status | scan | connect <ssid> [psk] | disconnect | help]

Description
-----------

``iw`` reads ``/proc/net/wireless`` and issues wireless ioctl requests
(``SIOCSIWSCAN``, ``SIOCSIWESSID``, ``SIOCGIWESSID``) to control ``wlan0``:

- ``iw dev``: Reports detected wireless hardware (``wlan0``) or indicates when
  no wireless controller is present on the PCI/USB bus.
- ``iw status`` (or ``iw`` with no arguments): Prints the raw
  ``/proc/net/wireless`` table (link quality, signal level, noise level and
  packet counters).
- ``iw scan``: Triggers an IEEE 802.11 active scan on ``wlan0``.
- ``iw connect <ssid> [psk]``: Associates ``wlan0`` with an access point using
  Open System or WPA2-PSK (AES-128-CCMP).
- ``iw disconnect``: Disassociates ``wlan0`` from the current access point.
- ``iw help`` (or ``-h`` / ``--help``): Prints usage information.
