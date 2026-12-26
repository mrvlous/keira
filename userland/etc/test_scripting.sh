#!/bin/sh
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

# Standalone Shell Scripting Engine Test Suite
#
# Validates variable expansion, positional arguments, conditional execution,
# iterative loops and builtin test expressions in Ring 3 userspace.

echo "[TEST] Starting Keira POSIX shell scripting verification suite..."

# 1. Variable Assignment & Interpolation
NAME=keira
VERSION=0.11.0
echo "[TEST 1] Variables: name=$NAME version=$VERSION pid=$$"

# 2. Positional Parameters & Argument Count
echo "[TEST 2] Positional args: script=$0 arg1=$1 count=$#"

# 3. Builtin test / [ Evaluator
echo "[TEST 3] Evaluating file attribute and string test conditions..."
if [ -f /etc/hostname ]; then
    echo "  [OK]   /etc/hostname exists and is regular file"
else
    echo "  [FAIL] /etc/hostname missing"
    exit 1
fi

if [ -d /bin ]; then
    echo "  [OK]   /bin directory verified"
else
    echo "  [FAIL] /bin directory missing"
    exit 1
fi

if [ "$NAME" = "keira" ]; then
    echo "  [OK]   String equality test matched"
else
    echo "  [FAIL] String equality failed"
    exit 1
fi

if [ 42 -gt 10 ]; then
    echo "  [OK]   Integer comparison test matched"
else
    echo "  [FAIL] Integer comparison failed"
    exit 1
fi

# 4. Multi-Branch Conditional (if-elif-else-fi)
STATUS_CODE=200
if [ $STATUS_CODE -eq 404 ]; then
    echo "  [FAIL] Unexpected 404 status"
    exit 1
elif [ $STATUS_CODE -eq 200 ]; then
    echo "  [OK]   Status code 200 matched in elif branch"
else
    echo "  [FAIL] Else branch erroneously hit"
    exit 1
fi

# 5. Iterative For Loop (for-in-do-done)
echo "[TEST 4] Executing for loop over word list..."
for item in alpha beta gamma delta; do
    echo "  [INFO] $item"
done

# 6. Iterative While Loop (while-do-done)
echo "[TEST 5] Executing while loop countdown..."
COUNT=3
while [ $COUNT -gt 0 ]; do
    echo "  [INFO] countdown=$COUNT"
    if [ $COUNT -eq 3 ]; then
        COUNT=2
    elif [ $COUNT -eq 2 ]; then
        COUNT=1
    else
        COUNT=0
    fi
done

# 7. Exit Code Propagation ($?)
test -f /etc/hostname
LAST_ERR=$?
echo "[TEST 6] Exit status test: last_status=$LAST_ERR"

# 8. Core File Copy and Move Utilities
echo "[TEST 7] Evaluating cp and mv file operations..."
echo "script_copy_payload" > /tmp/sh_cp_src.txt
cp /tmp/sh_cp_src.txt /tmp/sh_cp_dst.txt
if [ -f /tmp/sh_cp_dst.txt ]; then
    echo "  [OK]   cp created destination file"
else
    echo "  [FAIL] cp destination missing"
    exit 1
fi
mv /tmp/sh_cp_dst.txt /tmp/sh_mv_dst.txt
if [ -f /tmp/sh_mv_dst.txt ]; then
    echo "  [OK]   mv created moved destination file"
else
    echo "  [FAIL] mv destination missing"
    exit 1
fi
if [ -f /tmp/sh_cp_dst.txt ]; then
    echo "  [FAIL] mv left source behind"
    exit 1
fi
if grep script_copy_payload /tmp/sh_mv_dst.txt > /tmp/sh_cp_grep.txt; then
    echo "  [OK]   cp/mv payload verified"
else
    echo "  [FAIL] cp/mv payload mismatch"
    exit 1
fi

# 9. Hard Link Creation and Unlink Retention on EXT4
echo "[TEST 8] Evaluating hard link behavior on EXT4..."
rm -f /mnt/ext4/sh_hardlink_origin.txt /mnt/ext4/sh_hardlink_alias.txt
echo "hard_link_script_payload" > /mnt/ext4/sh_hardlink_origin.txt
ln /mnt/ext4/sh_hardlink_origin.txt /mnt/ext4/sh_hardlink_alias.txt
if [ -f /mnt/ext4/sh_hardlink_alias.txt ]; then
    echo "  [OK]   ln created hard link alias"
else
    echo "  [FAIL] hard link alias missing"
    exit 1
fi
rm /mnt/ext4/sh_hardlink_origin.txt
if [ -f /mnt/ext4/sh_hardlink_alias.txt ]; then
    echo "  [OK]   hard link alias survived origin unlink"
else
    echo "  [FAIL] hard link alias vanished after origin unlink"
    exit 1
fi
if grep hard_link_script_payload /mnt/ext4/sh_hardlink_alias.txt > /tmp/sh_hardlink_grep.txt; then
    echo "  [OK]   hard link payload preserved"
else
    echo "  [FAIL] hard link payload mismatch"
    exit 1
fi

# 10. Sorting and Tee Pipeline Utilities
echo "[TEST 9] Evaluating sort and tee pipeline utilities..."
echo gamma > /tmp/sh_sort_in.txt
echo alpha >> /tmp/sh_sort_in.txt
echo beta >> /tmp/sh_sort_in.txt
sort /tmp/sh_sort_in.txt > /tmp/sh_sort_out.txt
head -n 1 /tmp/sh_sort_out.txt > /tmp/sh_sort_first.txt
if grep alpha /tmp/sh_sort_first.txt > /tmp/sh_sort_first_check.txt; then
    echo "  [OK]   sort ordering verified"
else
    echo "  [FAIL] sort ordering mismatch"
    exit 1
fi
echo 10 > /tmp/sh_sort_numin.txt
echo 2 >> /tmp/sh_sort_numin.txt
echo 33 >> /tmp/sh_sort_numin.txt
sort -n /tmp/sh_sort_numin.txt > /tmp/sh_sort_num.txt
head -n 1 /tmp/sh_sort_num.txt > /tmp/sh_sort_num_first.txt
if grep 2 /tmp/sh_sort_num_first.txt > /tmp/sh_sort_num_check.txt; then
    echo "  [OK]   sort numeric ordering verified"
else
    echo "  [FAIL] sort numeric ordering mismatch"
    exit 1
fi
echo tee_script_payload | tee /tmp/sh_tee_file.txt > /tmp/sh_tee_stdout.txt
if grep tee_script_payload /tmp/sh_tee_file.txt > /tmp/sh_tee_file_check.txt; then
    echo "  [OK]   tee file capture verified"
else
    echo "  [FAIL] tee file capture mismatch"
    exit 1
fi
echo tee_script_append | tee -a /tmp/sh_tee_file.txt > /tmp/sh_tee_append.txt
if grep tee_script_append /tmp/sh_tee_file.txt > /tmp/sh_tee_append_check.txt; then
    echo "  [OK]   tee append mode verified"
else
    echo "  [FAIL] tee append mode mismatch"
    exit 1
fi

echo "[TEST] All shell scripting language tests passed successfully!"
exit 0
