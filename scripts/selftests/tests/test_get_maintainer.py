# SPDX-License-Identifier: GPL-2.0-only
#
# Copyright (C) 2026 Moh. Ananda Firmansyah Putra
#
# This program is free software; you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation; version 2 of the License.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
# GNU General Public License for more details.

"""Unit Tests for MAINTAINERS Subsystem Lookup and Parser Behavior."""

import os
import sys
import tempfile
import unittest

sys.path.insert(
    0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
)
import get_maintainer  # noqa: E402

SAMPLE_MAINTAINERS = """# SPDX-License-Identifier: GPL-2.0-only

List of maintainers and subsystem file patterns.

The fields are:
\tP: Person (Maintainer Name)
\tM: Maintainer Email
\tS: Subsystem Status

SUBSYSTEM A
P: Alice Example
M: alice@example.org
S: Maintained
F: alpha/
F: docs/alpha/

SUBSYSTEM B
P: Bob Example
M: bob@example.org
S: Maintained
F: beta/file.txt

THE REST
P: Fallback Person
M: fallback@example.org
S: Odd Fixes
F: *
"""


class TestMaintainersParser(unittest.TestCase):
    """Validates parser handling of field legends and catch-all sections."""

    def setUp(self):
        handle, self.tmp_path = tempfile.mkstemp(prefix="keira-maintainers-", suffix=".txt")
        with os.fdopen(handle, "w", encoding="utf-8") as fixture:
            fixture.write(SAMPLE_MAINTAINERS)

    def tearDown(self):
        if os.path.exists(self.tmp_path):
            os.remove(self.tmp_path)

    def test_field_legend_not_parsed_as_section(self):
        sections = get_maintainer.parse_maintainers(self.tmp_path)
        titles = [title for title, _ in sections]
        self.assertNotIn("The fields are:", titles)
        self.assertEqual(len(sections), 3)

    def test_specific_section_preferred_over_fallback(self):
        sections = get_maintainer.parse_maintainers(self.tmp_path)
        matches = get_maintainer.find_maintainers("alpha/driver.c", sections)
        self.assertEqual(len(matches), 1)
        self.assertEqual(matches[0][0], "SUBSYSTEM A")

    def test_fallback_used_for_unmatched_path(self):
        sections = get_maintainer.parse_maintainers(self.tmp_path)
        matches = get_maintainer.find_maintainers("gamma/unknown.c", sections)
        self.assertEqual(len(matches), 1)
        self.assertEqual(matches[0][0], "THE REST")


if __name__ == "__main__":
    unittest.main()
