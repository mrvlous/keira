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

"""Implements bare-metal ISO, x86_64 full and i686 full E2E verification suites."""

import glob
import os
import shutil
import subprocess
import tempfile
import time

from .http_server import KERNEL_VERSION
from .monitor import QemuMonitor, SerialDrain, wait_for_serial
from .supervisor import verify_all_supervisor_cmds

def _verify_ext4_image(ext4_disk, arch):
    """Validates an EXT4 disk image on the host using e2fsck."""
    e2fsck_bin = shutil.which("e2fsck", path=os.environ.get("PATH", "") + ":/sbin:/usr/sbin")
    if not e2fsck_bin:
        print(f"  [FAIL] e2fsck binary not found in PATH or /sbin for {arch}")
        return False
    fsck = subprocess.run(
        [e2fsck_bin, "-fn", ext4_disk], capture_output=True, text=True, check=False
    )
    if fsck.returncode != 0:
        print(f"  [FAIL] Host e2fsck failed on {arch} ext4.img:\n{fsck.stdout}\n{fsck.stderr}")
        return False
    print(f"  [PASS] Host e2fsck -fn validated {arch} ext4.img with 0 errors!")
    return True

def _test_failed(output):
    """Detect failure markers used by userland test binaries."""
    markers = ("[FAIL]", "[FAILED]", "[FAILURE]", "[CHILD ERROR]", "[ASSERTION FAILED]")
    return any(marker in output for marker in markers)

def _launch_qemu(qbin, iso_path, sock_path, disk=None, ext4_disk=None, swap_disk=None):
    """Launches a headless QEMU instance with optional AHCI FAT16/EXT4 drives."""
    if os.path.exists(sock_path):
        os.remove(sock_path)
    cmd = [qbin, "-cdrom", iso_path, "-boot", "d", "-smp", "2"]
    if disk and ext4_disk:
        cmd.extend(
            [
                "-device", "ahci,id=ahci0",
                "-drive", f"file={disk},format=raw,id=sata0,if=none,file.locking=off",
                "-device", "ide-hd,drive=sata0,bus=ahci0.0",
                "-drive", f"file={ext4_disk},format=raw,id=sata1,if=none,file.locking=off",
                "-device", "ide-hd,drive=sata1,bus=ahci0.1",
            ]
        )
        if swap_disk:
            cmd.extend(
                [
                    "-drive", f"file={swap_disk},format=raw,id=sata2,if=none,file.locking=off",
                    "-device", "ide-hd,drive=sata2,bus=ahci0.2",
                ]
            )
    cmd.extend(
        [
            "-device", "e1000,netdev=net0", "-netdev", "user,id=net0",
            "-monitor", f"unix:{sock_path},server,nowait",
            "-serial", "stdio", "-display", "none", "-no-shutdown", "-m", "128M",
        ]
    )
    proc = subprocess.Popen(
        cmd,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )
    proc.serial_drain = SerialDrain(proc.stdout)
    return proc

def verify_bare_iso(arch, screenshots_dir):
    """Verifies a pure Ring 0 bare ISO profile on the requested architecture."""
    print(f"\n{'=' * 70}\n[BARE ISO] {arch}\n{'=' * 70}")
    isos = sorted(glob.glob(f"build/x86/{arch}/iso/keira-*-bare-{arch}.iso"))
    if not isos:
        print(f"[FAIL] Missing bare ISO for {arch}")
        return False
    sock_path = os.path.join(tempfile.gettempdir(), f"e2e_mon_bare_{arch}.sock")
    qbin = "qemu-system-x86_64" if arch == "x86_64" else "qemu-system-i386"
    proc = _launch_qemu(qbin, isos[-1], sock_path)

    ok, log = wait_for_serial(proc, "init: pure Ring 0 kernel profile active", 30.0)
    if not ok:
        print(f"[FAIL] Pure Ring 0 boot timeout ({arch}):\n{log}")
        proc.kill()
        return False
    time.sleep(0.7)
    mon = QemuMonitor(sock_path, screenshots_dir)
    ok_prompt, vga_prompt = mon.wait_for_vga_text("ring0@keira:", timeout=30.0)
    if not ok_prompt:
        print(f"[FAIL] Pure Ring 0 prompt timeout ({arch}):\n{vga_prompt}")
        proc.kill()
        mon.close()
        return False
    ok_sys, vga_sys = mon.send_cmd_wait(
        proc, "system -v", marker=f"Keira Kernel {KERNEL_VERSION}", timeout=6.0, delay=0.4
    )
    mon.send_lines(
        proc, "help\nbuddyinfo\ndaemons\nworkqueue -t\nwaitqueue\ndcache\nicache",
        delay=0.35,
    )
    time.sleep(0.8)
    vga = mon.get_vga_text()
    mon.capture_screenshot("bare_ring0", arch)
    if not ok_sys or "Unknown command" in vga:
        print(f"[FAIL] Bare console verification failed ({arch}):\n{vga_sys}\n{vga}")
        proc.kill()
        mon.close()
        return False
    reboot_cmd = "reboot" if arch == "i686" else "reset"
    power_cmd = "shutdown" if arch == "i686" else "poweroff"
    mon.send_lines(proc, reboot_cmd, delay=0.3)
    ok_rst, log_rst = wait_for_serial(proc, "init: pure Ring 0 kernel profile active", 25.0)
    if not ok_rst:
        print(f"[FAIL] Pure Ring 0 {reboot_cmd} reboot timeout ({arch}):\n{log_rst}")
        proc.kill()
        mon.close()
        return False
    ok_rst_prompt, vga_rst = mon.wait_for_vga_text("ring0@keira:", timeout=30.0)
    if not ok_rst_prompt:
        print(f"[FAIL] Pure Ring 0 reboot prompt timeout ({arch}):\n{vga_rst}")
        proc.kill()
        mon.close()
        return False
    time.sleep(0.5)
    mon.send_lines(proc, power_cmd, delay=0.5)
    time.sleep(0.7)
    vga_off = mon.get_vga_text()
    if "Powering off Keira Kernel" not in vga_off:
        print(f"[FAIL] Bare console poweroff message missing ({arch}):\n{vga_off}")
        proc.kill()
        mon.close()
        return False
    proc.kill()
    mon.close()
    print(f"[PASS] Pure Ring 0 bare ISO ({arch})")
    return True

def _verify_x86_64_coreutils(proc, mon):
    """Verifies x86_64 coreutils, credentials, file pipelines and procfs."""
    print("  [STEP 1] Coreutils, credentials and procfs utilities...")
    ok_un, vga_un = mon.send_cmd_wait(
        proc, "uname -a", marker=KERNEL_VERSION, timeout=6.0, delay=0.4
    )
    if not ok_un:
        print(f"  [FAIL] uname -a {KERNEL_VERSION} check failed:\n{vga_un}")
        return False
    for cmd in ("hostname", "id", "whoami", "su 1000"):
        mon.send_cmd_wait(proc, cmd, prompt_prefix="keira:/", timeout=6.0, delay=0.4)
    ok_su, vga_su = mon.send_cmd_wait(proc, "id", marker="uid=1000", timeout=6.0, delay=0.4)
    if not ok_su:
        print(f"  [FAIL] su 1000 verification failed:\n{vga_su}")
        return False
    mon.send_cmd_wait(proc, "exit", prompt_prefix="keira:/", timeout=6.0, delay=0.4)

    cmds_files = """
    mkdir -p /tmp/e2e
    touch /tmp/e2e/notes.txt
    echo alpha > /tmp/e2e/notes.txt
    echo beta_line >> /tmp/e2e/notes.txt
    echo gamma >> /tmp/e2e/notes.txt
    ln -s /tmp/e2e/notes.txt /tmp/e2e/notes_link.txt
    chmod 640 /tmp/e2e/notes.txt
    chown 0:0 /tmp/e2e/notes.txt
    wc -l /tmp/e2e/notes.txt
    head -n 2 /tmp/e2e/notes.txt
    tail -n 1 /tmp/e2e/notes.txt
    grep beta_line /tmp/e2e/notes_link.txt
    ls -l /tmp/e2e
    echo cp_payload_2026 > /tmp/e2e/cp_source.txt
    cp /tmp/e2e/cp_source.txt /tmp/e2e/cp_copy.txt
    grep cp_payload_2026 /tmp/e2e/cp_copy.txt
    mkdir -p /tmp/e2e/cp_dir/sub
    echo nested_payload > /tmp/e2e/cp_dir/sub/file.txt
    cp -r /tmp/e2e/cp_dir /tmp/e2e/cp_dir_copy
    grep nested_payload /tmp/e2e/cp_dir_copy/sub/file.txt
    mv /tmp/e2e/cp_copy.txt /tmp/e2e/cp_moved.txt
    test -f /tmp/e2e/cp_moved.txt
    mv /tmp/e2e/cp_dir_copy /tmp/e2e/cp_dir_moved
    echo 10 > /tmp/e2e/sort_num_in.txt
    echo 2 >> /tmp/e2e/sort_num_in.txt
    echo 33 >> /tmp/e2e/sort_num_in.txt
    sort -n /tmp/e2e/sort_num_in.txt > /tmp/e2e/sort_num.txt
    echo delta > /tmp/e2e/sort_lex_in.txt
    echo alpha >> /tmp/e2e/sort_lex_in.txt
    echo gamma >> /tmp/e2e/sort_lex_in.txt
    sort /tmp/e2e/sort_lex_in.txt > /tmp/e2e/sort_lex.txt
    echo b > /tmp/e2e/sort_uniq_in.txt
    echo a >> /tmp/e2e/sort_uniq_in.txt
    echo b >> /tmp/e2e/sort_uniq_in.txt
    sort -u /tmp/e2e/sort_uniq_in.txt > /tmp/e2e/sort_uniq.txt
    sort -r /tmp/e2e/sort_lex.txt > /tmp/e2e/sort_rev.txt
    echo tee_payload_2026 > /tmp/e2e/tee_in.txt
    tee /tmp/e2e/tee_one.txt /tmp/e2e/tee_two.txt < /tmp/e2e/tee_in.txt > /tmp/e2e/tee_stdout.txt
    echo tee_append > /tmp/e2e/tee_append_in.txt
    tee -a /tmp/e2e/tee_one.txt < /tmp/e2e/tee_append_in.txt > /tmp/e2e/tee_append_stdout.txt
    test -f /tmp/e2e/cp_dir_moved/sub/file.txt
    rm /tmp/e2e/notes_link.txt
    mkdir -p /tmp/e2e_mnt
    mount -t tmpfs none /tmp/e2e_mnt
    touch /tmp/e2e_mnt/probe
    umount /tmp/e2e_mnt
    """
    for raw in cmds_files.strip().splitlines():
        mon.send_cmd_wait(proc, raw.strip(), prompt_prefix="keira:/", timeout=6.0, delay=0.25)
    ok_umnt, vga_umnt = mon.send_cmd_wait(
        proc, "echo UMOUNT_OK", marker="UMOUNT_OK", timeout=4.0
    )
    ok_grep, vga_core = mon.send_cmd_wait(
        proc, "grep -n beta /tmp/e2e/notes.txt", marker="2:beta_line", timeout=6.0
    )
    ok_cpmv, vga_cpmv = mon.send_cmd_wait(
        proc, "test -f /tmp/e2e/cp_moved.txt && test -f /tmp/e2e/cp_dir_moved/sub/file.txt && echo CP_MV_OK", marker="CP_MV_OK", timeout=6.0
    )
    ok_sort, vga_sort = mon.send_cmd_wait(
        proc,
        "head -n 1 /tmp/e2e/sort_num.txt && head -n 1 /tmp/e2e/sort_lex.txt && head -n 1 /tmp/e2e/sort_rev.txt && cat /tmp/e2e/sort_uniq.txt",
        marker="alpha",
        timeout=6.0,
    )
    ok_tee, vga_tee = mon.send_cmd_wait(
        proc,
        "cat /tmp/e2e/tee_stdout.txt && cat /tmp/e2e/tee_two.txt && cat /tmp/e2e/tee_one.txt",
        marker="tee_append",
        timeout=6.0,
    )
    mon.capture_screenshot("coreutils_creds", "x86_64")
    if not (ok_umnt and ok_grep and ok_cpmv and ok_sort and ok_tee):
        print(f"  [FAIL] File/grep/cp/mv/sort/tee/umount pipeline failed:\n{vga_umnt}\n{vga_core}\n{vga_cpmv}\n{vga_sort}\n{vga_tee}")
        return False

    ok_df, _ = mon.send_cmd_wait(proc, "df", marker="Mounted on", timeout=5.0, delay=0.35)
    mon.send_cmd_wait(proc, "dmesg | head -n 5", prompt_prefix="keira:/", timeout=5.0, delay=0.35)
    ok_ps, _ = mon.send_cmd_wait(proc, "ps", marker="sh", timeout=5.0, delay=0.35)
    mon.send_cmd_wait(proc, "pmap", prompt_prefix="keira:/", timeout=5.0, delay=0.35)
    ok_si, _ = mon.send_cmd_wait(proc, "sysinfo", marker=KERNEL_VERSION, timeout=5.0, delay=0.35)
    if not (ok_df and ok_ps and ok_si):
        print(f"  [FAIL] df/ps/sysinfo telemetry failed (df={ok_df} ps={ok_ps} si={ok_si})")
        return False
    mon.send_lines(proc, "clear", delay=0.35)
    time.sleep(0.4)
    mon.send_cmd_wait(proc, "cat /proc/buddyinfo", marker="Zone", timeout=4.0)
    mon.send_cmd_wait(proc, "cat /proc/workqueues", marker="kworker", timeout=4.0)
    mon.send_cmd_wait(proc, "cat /proc/cgroups", marker="cgroup id name tasks", timeout=4.0)
    mon.send_cmd_wait(proc, "cat /proc/vmstat", marker="pswpin", timeout=4.0)
    mon.send_cmd_wait(proc, "cat /proc/meminfo", marker="SwapTotal:", timeout=4.0)
    mon.capture_screenshot("procfs_sysinfo", "x86_64")
    return True

def _verify_x86_64_network(proc, mon, api_server, online):
    """Verifies x86_64 networking tools, local HTTP server and public HTTP/TLS APIs."""
    print("  [STEP 2] Networking utilities, local HTTP and public internet APIs...")
    ok_ifc, vga_ifc = mon.send_cmd_wait(
        proc, "ifconfig eth0 10.0.2.15 255.255.255.0 10.0.2.2", marker="eth0:", timeout=5.0
    )
    ok_ifs, vga_ifs = mon.send_cmd_wait(proc, "ifconfig -s", marker="Iface", timeout=5.0)
    ok_iw, vga_iw = mon.send_cmd_wait(proc, "iw status", marker="Inter-|", timeout=5.0)
    ok_png, vga_png = mon.send_cmd_wait(
        proc, "ping -c 1 10.0.2.2", marker="packets transmitted", timeout=8.0, delay=0.5
    )
    if not (ok_ifc and ok_ifs and ok_iw and ok_png):
        print(
            f"  [FAIL] Netutils checks failed (ifc={ok_ifc} ifs={ok_ifs} iw={ok_iw} "
            f"png={ok_png})\n{vga_ifc}\n{vga_ifs}\n{vga_iw}\n{vga_png}"
        )
        return False
    for ncmd, expected_marker in (
        ("arp -a", "HWtype"),
        ("route", "Destination"),
        ("netstat", "Active Internet"),
        ("iptables -L", "Chain INPUT"),
        ("iptables -A INPUT -p TCP --dport 8080 -j DROP", None),
        ("iptables -S", "-P INPUT"),
        ("iptables --status", "Netfilter"),
        ("iptables -F", None),
    ):
        ok_n, vga_n = mon.send_cmd_wait(
            proc, ncmd, marker=expected_marker, prompt_prefix="keira:/", timeout=5.0, delay=0.35
        )
        if not ok_n:
            print(f"  [FAIL] Network utility check failed on x86_64: {ncmd}\n{vga_n}")
            return False
    mon.capture_screenshot("netutils", "x86_64")

    api_server.clear_hits()
    port = api_server.port
    for cmd in (
        f"fetch http://10.0.2.2:{port}/api/status",
        f"fetch http://10.0.2.2:{port}/api/time",
        f"fetch http://10.0.2.2:{port}/api/version",
        f"fetch -o /tmp/dl_sample.txt http://10.0.2.2:{port}/download/sample.txt",
        f"fetch -o /tmp/dl_fw.bin http://10.0.2.2:{port}/download/firmware.bin",
    ):
        ok_f, vga_f = mon.send_cmd_wait(
            proc, cmd, prompt_prefix="keira:/", timeout=10.0, delay=0.6
        )
        if not ok_f:
            print(f"  [FAIL] Local HTTP command failed on x86_64: {cmd}\n{vga_f}")
            return False
    ok_dl, vga_dl = mon.send_cmd_wait(
        proc,
        "cat /tmp/dl_sample.txt",
        marker="KEIRA_NETWORK_DOWNLOAD_VERIFIED_SUCCESS_2026",
        timeout=6.0,
        delay=0.3,
    )
    if not ok_dl:
        print(f"  [FAIL] Downloaded sample content mismatch on x86_64:\n{vga_dl}")
        return False

    expected = {
        "/api/status",
        "/api/time",
        "/api/version",
        "/download/sample.txt",
        "/download/firmware.bin",
    }
    served = api_server.hits()
    if not expected.issubset(served):
        print(f"  [FAIL] Local HTTP missing hits: {expected - served}")
        return False

    if not online:
        print("  [SKIP] Public internet HTTP/HTTPS checks skipped (--offline)")
        return True

    mon.send_lines(proc, "clear", delay=0.35)
    ok_ip1, vga_ip1 = mon.send_cmd_wait(
        proc, "curl -v http://icanhazip.com", marker="200 OK", timeout=25.0, delay=1.0
    )
    mon.capture_screenshot("net_online_icanhazip", "x86_64")
    ok_ip2, vga_ip2 = mon.send_cmd_wait(
        proc,
        "fetch http://api.ipify.org/?format=json",
        marker='"ip"',
        timeout=25.0,
        delay=1.0,
    )
    mon.capture_screenshot("net_online_ipify", "x86_64")
    ok_ip3, vga_ip3 = mon.send_cmd_wait(
        proc, "curl http://httpbin.org/ip", marker='"origin"', timeout=25.0, delay=1.0
    )
    mon.capture_screenshot("net_online_httpbin", "x86_64")
    mon.send_cmd_wait(
        proc,
        "fetch -o /tmp/geo.json http://ip-api.com/json",
        prompt_prefix="keira:/",
        timeout=25.0,
        delay=1.0,
    )
    ok_ip4, vga_ip4 = mon.send_cmd_wait(
        proc, "cat /tmp/geo.json", marker='"country"', timeout=10.0, delay=0.5
    )
    mon.capture_screenshot("net_online_ip_api", "x86_64")

    ok_tls1, vga_tls1 = mon.send_cmd_wait(
        proc, "curl -v https://icanhazip.com", marker="200 OK", timeout=35.0, delay=1.2
    )
    mon.capture_screenshot("net_https_tls_icanhazip", "x86_64")
    ok_tls2, vga_tls2 = mon.send_cmd_wait(
        proc,
        "fetch -o /mnt/ext4/ipify.json https://api.ipify.org/?format=json",
        prompt_prefix="keira:/",
        timeout=35.0,
        delay=1.2,
    )
    ok_tls3, vga_tls3 = mon.send_cmd_wait(
        proc, "cat /mnt/ext4/ipify.json", marker='"ip"', timeout=10.0, delay=0.5
    )
    mon.capture_screenshot("net_https_ext4_save", "x86_64")

    if not (ok_ip1 and ok_ip2 and ok_ip3 and ok_ip4 and ok_tls1 and ok_tls2 and ok_tls3):
        print(
            f"  [FAIL] Live HTTP/HTTPS fetch failed! ip1={ok_ip1} ip2={ok_ip2} "
            f"ip3={ok_ip3} ip4={ok_ip4} tls1={ok_tls1} tls2={ok_tls2} tls3={ok_tls3}"
        )
        print(vga_ip1, vga_ip2, vga_ip3, vga_ip4, vga_tls1, vga_tls2, vga_tls3)
        return False
    print("  [PASS] All live HTTP + TLS 1.3 HTTPS public APIs succeeded on x86_64!")
    return True

def verify_x86_64_full(api_server, screenshots_dir, online=True):
    """Runs full x86_64 E2E verification including userland, KCC, EXT4 and supervisor."""
    print(f"\n{'=' * 70}\n[FULL E2E] x86_64\n{'=' * 70}")
    isos = sorted(glob.glob("build/x86/x86_64/iso/keira-[0-9]*-x86_64.iso"))
    if not isos:
        print("[FAIL] Missing x86_64 ISO")
        return False
    disk = "build/x86/x86_64/disk/disk.img"
    ext4_disk = "build/x86/x86_64/disk/ext4.img"
    swap_disk = "build/x86/x86_64/disk/swap.img"
    sock = os.path.join(tempfile.gettempdir(), "e2e_mon_full_x86_64.sock")
    proc = _launch_qemu("qemu-system-x86_64", isos[-1], sock, disk, ext4_disk, swap_disk)

    ok, log = wait_for_serial(proc, "init: userspace execution interface ready", 30.0)
    if not ok:
        print(f"[FAIL] x86_64 boot timeout:\n{log}")
        proc.kill()
        return False
    time.sleep(1.2)
    mon = QemuMonitor(sock, screenshots_dir)
    ok_prompt, vga_prompt = mon.wait_for_vga_text("keira:/#", timeout=30.0)
    if not ok_prompt:
        print(f"[FAIL] x86_64 prompt timeout:\n{vga_prompt}")
        proc.kill()
        mon.close()
        return False
    mon.capture_screenshot("boot_sh", "x86_64")

    if not _verify_x86_64_coreutils(proc, mon):
        proc.kill()
        mon.close()
        return False
    if not _verify_x86_64_network(proc, mon, api_server, online):
        proc.kill()
        mon.close()
        return False

    print("  [STEP 2B] Testing Read-Write EXT4 + [kflushd] writeback...")
    for cmd in (
        "mkdir /mnt/ext4/e2e_rw",
        "echo EXT4_PERSIST_KEIRA_2026 > /mnt/ext4/e2e_rw/hello.txt",
        "ln /mnt/ext4/e2e_rw/hello.txt /mnt/ext4/e2e_rw/hello_link.txt",
        "ls -l /mnt/ext4/e2e_rw",
        "cat /proc/daemons",
        "df",
    ):
        mon.send_cmd_wait(proc, cmd, prompt_prefix="keira:/", timeout=8.0, delay=0.35)
    ok_e4, vga_e4 = mon.send_cmd_wait(
        proc,
        "cat /mnt/ext4/e2e_rw/hello.txt && cat /mnt/ext4/e2e_rw/hello_link.txt && rm /mnt/ext4/e2e_rw/hello.txt && cat /mnt/ext4/e2e_rw/hello_link.txt",
        marker="EXT4_PERSIST_KEIRA_2026",
        timeout=10.0,
        delay=0.5,
    )
    mon.capture_screenshot("ext4_rw_kflushd", "x86_64")
    if not ok_e4:
        print(f"  [FAIL] EXT4 RW check failed:\n{vga_e4}")
        proc.kill()
        mon.close()
        return False

    print("  [STEP 3] Testing native KCC C compiler...")
    ok_kv, vga_kv = mon.send_cmd_wait(proc, "kcc -v", marker=KERNEL_VERSION, timeout=6.0)
    if not ok_kv:
        print(f"  [FAIL] kcc -v {KERNEL_VERSION} check failed:\n{vga_kv}")
        proc.kill()
        mon.close()
        return False
    mon.send_lines(
        proc,
        "cat /usr/src/main.c > /tmp/ktest.c\nkcc -o /tmp/kapp /tmp/ktest.c",
        delay=0.7,
    )
    ok_k1, vga_k1 = mon.send_cmd_wait(
        proc, "/tmp/kapp", marker="KCC compilation & execution complete!", timeout=6.0
    )
    mon.send_lines(
        proc,
        "echo 'int add(int a, int b) { return a + b; }' > /tmp/custom.c\n"
        'echo \'void main(void) { if (add(19, 23) == 42) { printf("KCC_CUSTOM_OK=42\\n"); } '
        'else { printf("KCC_CUSTOM_FAIL\\n"); } }\' >> /tmp/custom.c\n'
        "kcc -o /tmp/custom /tmp/custom.c",
        delay=0.6,
    )
    ok_k2, vga_k2 = mon.send_cmd_wait(proc, "/tmp/custom", marker="KCC_CUSTOM_OK=42", timeout=6.0)
    mon.capture_screenshot("kcc_compiler", "x86_64")
    if not (ok_k1 and ok_k2):
        print(f"  [FAIL] KCC execution failed! k1={ok_k1} k2={ok_k2}\n{vga_k1}\n{vga_k2}")
        proc.kill()
        mon.close()
        return False

    print("  [STEP 4] Running all 9 userland test binaries & sh scripting...")
    for tc in (
        "/bin/test_job_control",
        "/bin/test_pipe",
        "/bin/test_poll",
        "/bin/test_select",
        "/bin/test_threads",
        "/bin/test_modules",
        "/bin/test_sh_scripting",
        "/bin/test_abi",
        "/bin/fuzz_abi",
    ):
        if "fuzz_abi" in tc:
            ok_t, vga_t = mon.send_cmd_wait(
                proc,
                tc,
                marker=(
                    f"Keira Kernel v{KERNEL_VERSION} Production Stability Criteria: 100% MET [OK]"
                ),
                timeout=240.0,
                delay=2.0,
            )
        else:
            ok_t, vga_t = mon.send_cmd_wait(
                proc, tc, timeout=30.0, delay=1.0, prompt_prefix="keira:/"
            )
        if not ok_t or _test_failed(vga_t):
            print(f"  [FAIL] Test binary failed on x86_64: {tc}\n{vga_t}")
            proc.kill()
            mon.close()
            return False
    mon.capture_screenshot("user_tests_abi", "x86_64")

    ok_scr, vga_scr = mon.send_cmd_wait(
        proc,
        "/bin/sh /etc/test_scripting.sh arg_one",
        marker=f"version={KERNEL_VERSION}",
        timeout=10.0,
        delay=0.7,
    )
    if not ok_scr:
        print(f"  [FAIL] test_scripting.sh version={KERNEL_VERSION} check failed:\n{vga_scr}")
        proc.kill()
        mon.close()
        return False
    mon.send_cmd_wait(proc, "sleep 2 &", prompt_prefix="keira:/", timeout=5.0, delay=0.4)
    mon.send_cmd_wait(proc, "jobs", marker="Running", timeout=5.0, delay=0.4)
    mon.send_cmd_wait(proc, "fg 1", prompt_prefix="keira:/", timeout=8.0, delay=0.4)
    mon.send_cmd_wait(proc, "lsmod", prompt_prefix="keira:/", timeout=5.0, delay=0.4)
    mon.send_cmd_wait(proc, "insmod user_mod 8192", prompt_prefix="keira:/", timeout=5.0, delay=0.4)
    ok_mod, vga_mod = mon.send_cmd_wait(proc, "lsmod", marker="user_mod", timeout=5.0, delay=0.4)
    mon.send_cmd_wait(proc, "rmmod user_mod", prompt_prefix="keira:/", timeout=5.0, delay=0.4)
    ok_tst, vga_tst = mon.send_cmd_wait(
        proc, "/bin/test -f /etc/hostname && echo TEST_OK", marker="TEST_OK", timeout=5.0
    )
    ok_brk, vga_brk = mon.send_cmd_wait(
        proc, "[ 10 -gt 5 ] && echo BRACKET_OK", marker="BRACKET_OK", timeout=5.0
    )
    ok_ec, _ = mon.send_cmd_wait(proc, "/bin/echo ECHO64_OK", marker="ECHO64_OK", timeout=5.0)
    ok_cl, _ = mon.send_cmd_wait(proc, "/bin/clear --help", marker="Usage:", timeout=5.0)
    ok_po, _ = mon.send_cmd_wait(proc, "/bin/poweroff --help", marker="Usage:", timeout=5.0)
    ok_rb, _ = mon.send_cmd_wait(proc, "/bin/reboot --help", marker="Usage:", timeout=5.0)
    mon.send_cmd_wait(proc, "kill -l", prompt_prefix="keira:/", timeout=5.0, delay=0.4)
    mon.capture_screenshot("user_scripting_modules", "x86_64")
    if not (ok_mod and ok_tst and ok_brk and ok_ec and ok_cl and ok_po and ok_rb):
        print(
            f"  [FAIL] Userland jobs/modules/test checks failed "
            f"(mod={ok_mod} tst={ok_tst} brk={ok_brk})\n{vga_mod}\n{vga_tst}\n{vga_brk}"
        )
        proc.kill()
        mon.close()
        return False

    print("  [STEP 5] Exiting to Ring 0 supervisor console...")
    mon.send_cmd_wait(proc, "exit", marker="ring0@keira:", timeout=5.0, delay=0.7)
    if not verify_all_supervisor_cmds(proc, mon, "x86_64"):
        proc.kill()
        mon.close()
        return False

    ok_r64, _ = mon.send_cmd_wait(
        proc, "run /bin/uname -a", marker=KERNEL_VERSION, timeout=6.0
    )
    mon.capture_screenshot("sup_run_bin", "x86_64")
    ok_sh64, _ = mon.send_cmd_wait(proc, "sh", prompt_prefix="keira:/", timeout=6.0, delay=0.6)
    ok_ex64, _ = mon.send_cmd_wait(proc, "exit", marker="ring0@keira:", timeout=5.0, delay=0.6)
    if not (ok_r64 and ok_sh64 and ok_ex64):
        print(f"  [FAIL] Ring 0 run/sh transition failed (r={ok_r64} sh={ok_sh64} ex={ok_ex64})")
        proc.kill()
        mon.close()
        return False
    mon.send_lines(proc, "sync", delay=0.6)
    mon.send_lines(proc, "poweroff", delay=0.5)
    time.sleep(0.8)
    vga_off64 = mon.get_vga_text()
    mon.capture_screenshot("poweroff", "x86_64")
    proc.kill()
    mon.close()
    if "Powering off Keira Kernel" not in vga_off64:
        print(f"  [FAIL] x86_64 Ring 0 poweroff message missing:\n{vga_off64}")
        return False

    if not _verify_ext4_image(ext4_disk, "x86_64"):
        return False
    print("[PASS] x86_64 full E2E verification passed!")
    return True

def verify_i686_full(api_server, screenshots_dir, online=True):
    """Runs full i686 E2E verification including supervisor, KCC, networking and ABI fuzz."""
    print(f"\n{'=' * 70}\n[FULL E2E] i686\n{'=' * 70}")
    isos = sorted(glob.glob("build/x86/i686/iso/keira-[0-9]*-i686.iso"))
    if not isos:
        print("[FAIL] Missing i686 ISO")
        return False
    disk = "build/x86/i686/disk/disk.img"
    ext4_disk = "build/x86/i686/disk/ext4.img"
    swap_disk = "build/x86/i686/disk/swap.img"
    sock = os.path.join(tempfile.gettempdir(), "e2e_mon_full_i686.sock")
    proc = _launch_qemu("qemu-system-i386", isos[-1], sock, disk, ext4_disk, swap_disk)

    ok, log = wait_for_serial(proc, "init: userspace execution interface ready", 30.0)
    if not ok:
        print(f"[FAIL] i686 boot timeout:\n{log}")
        proc.kill()
        return False
    time.sleep(1.0)
    mon = QemuMonitor(sock, screenshots_dir)
    ok_prompt, vga_prompt = mon.wait_for_vga_text("ring0@keira:", timeout=30.0)
    if not ok_prompt:
        print(f"[FAIL] i686 prompt timeout:\n{vga_prompt}")
        proc.kill()
        mon.close()
        return False
    mon.capture_screenshot("boot_ring0", "i686")

    if not verify_all_supervisor_cmds(proc, mon, "i686"):
        proc.kill()
        mon.close()
        return False

    print("  [STEP 2] Running userland binaries, kcc and network fetch on i686...")
    for uc in (
        "run /bin/uname -a", "run /bin/hostname", "run /bin/id", "run /bin/whoami",
        "run /bin/df", "run /bin/ps", "run /bin/pmap", "run /bin/sysinfo",
        "run /bin/cat /proc/buddyinfo", "run /bin/cat /proc/workqueues",
        "run /bin/cat /proc/cgroups",
        "run /bin/grep localhost /etc/hosts", "run /bin/wc -l /etc/hosts",
        "run /bin/head -n 2 /etc/hosts", "run /bin/tail -n 1 /etc/hosts",
        "run /bin/lsmod", "run /bin/mkdir -p /tmp/e2e_32", "run /bin/touch /tmp/e2e_32/f.txt",
        "run /bin/echo cp32_payload > /tmp/e2e_32/f.txt",
        "run /bin/cp /tmp/e2e_32/f.txt /tmp/e2e_32/copy.txt",
        "run /bin/grep cp32_payload /tmp/e2e_32/copy.txt",
        "run /bin/mv /tmp/e2e_32/copy.txt /tmp/e2e_32/moved.txt",
        "run /bin/cp -r /tmp/e2e_32 /tmp/e2e_32_copy",
        "run /bin/mv /tmp/e2e_32_copy /tmp/e2e_32_moved",
        "run /bin/test -f /tmp/e2e_32_moved/moved.txt",
        "run /bin/echo sort_b > /tmp/e2e_32/sort_a.txt",
        "run /bin/echo sort_a > /tmp/e2e_32/sort_b.txt",
        "run /bin/sort /tmp/e2e_32/sort_a.txt /tmp/e2e_32/sort_b.txt",
        "run /bin/sort -r /tmp/e2e_32/sort_a.txt",
        "run /bin/ln -s /tmp/e2e_32/f.txt /tmp/e2e_32/l.txt",
        "run /bin/chmod 640 /tmp/e2e_32/f.txt", "run /bin/chown 0:0 /tmp/e2e_32/f.txt",
        "run /bin/ls -l /tmp/e2e_32", "run /bin/rm /tmp/e2e_32/l.txt",
        "run /bin/mkdir -p /tmp/e2e_m32", "run /bin/mount -t tmpfs none /tmp/e2e_m32",
        "run /bin/umount /tmp/e2e_m32",
        "run /bin/test_job_control", "run /bin/test_pipe",
        "run /bin/test_poll", "run /bin/test_select", "run /bin/test_threads",
        "run /bin/test_modules", "run /bin/test_sh_scripting", "run /bin/test_abi",
        "run /bin/init --help", "run /bin/insmod e2e_u32 4096",
        "run /bin/rmmod e2e_u32", "run /bin/test -f /etc/hostname",
        "run /bin/kill -l", "run /bin/dmesg", "run /bin/sleep 1",
        "run /bin/su --help", "run /bin/echo ECHO32_OK",
        "run /bin/clear --help", "run /bin/poweroff --help",
        "run /bin/reboot --help",
        "run /bin/mkdir -p /mnt/ext4/e2e_rw32",
        "run /bin/touch /mnt/ext4/e2e_rw32/hello.txt",
        "run /bin/ln /mnt/ext4/e2e_rw32/hello.txt /mnt/ext4/e2e_rw32/hello_link.txt",
        "run /bin/cp /mnt/ext4/e2e_rw32/hello_link.txt /mnt/ext4/e2e_rw32/hardlink_copy.txt",
        "run /bin/rm /mnt/ext4/e2e_rw32/hello.txt",
        "run /bin/cat /mnt/ext4/e2e_rw32/hello_link.txt",
        "run /bin/ls -l /mnt/ext4/e2e_rw32",
    ):
        # test_abi now exercises fork, clone and IPC cases on i686, so allow extra headroom.
        timeout_u = 90.0 if "test_abi" in uc else 30.0
        ok_u, vga_u = mon.send_cmd_wait(
            proc, uc, timeout=timeout_u, delay=0.75, prompt_prefix="ring0@keira:"
        )
        if not ok_u or _test_failed(vga_u) or ("uname" in uc and KERNEL_VERSION not in vga_u):
            print(f"  [FAIL] Command failed on i686: {uc}\n{vga_u}")
            proc.kill()
            mon.close()
            return False
    mon.capture_screenshot("user_tests", "i686")

    ok_kv32, vga_kv32 = mon.send_cmd_wait(
        proc, "run /bin/kcc -v", marker=KERNEL_VERSION, timeout=10.0, delay=0.6
    )
    ok_kc32, _ = mon.send_cmd_wait(
        proc,
        "run /bin/kcc -o /tmp/k32 /usr/src/main.c",
        timeout=10.0,
        delay=1.0,
        prompt_prefix="ring0@keira:",
    )
    ok_k32, vga_k32 = mon.send_cmd_wait(
        proc,
        "run /tmp/k32",
        marker="KCC compilation & execution complete!",
        timeout=10.0,
        delay=0.8,
    )
    if not (ok_kv32 and ok_kc32 and ok_k32):
        print(
            f"  [FAIL] i686 KCC execution failed: "
            f"kv={ok_kv32} kc={ok_kc32} k={ok_k32}\n{vga_kv32}\n{vga_k32}"
        )
        proc.kill()
        mon.close()
        return False

    ok_ifc32, vga_ifc32 = mon.send_cmd_wait(
        proc, "run /bin/ifconfig eth0 10.0.2.15 255.255.255.0 10.0.2.2",
        marker="eth0:", timeout=5.0, delay=0.5,
    )
    ok_ifs32, vga_ifs32 = mon.send_cmd_wait(
        proc, "run /bin/ifconfig -s", marker="Iface", timeout=5.0, delay=0.5
    )
    ok_iw32, vga_iw32 = mon.send_cmd_wait(
        proc, "run /bin/iw status", marker="Inter-|", timeout=5.0, delay=0.5
    )
    ok_png32, vga_png32 = mon.send_cmd_wait(
        proc, "run /bin/ping -c 1 10.0.2.2", marker="packets transmitted", timeout=8.0, delay=0.6
    )
    if not (ok_ifc32 and ok_ifs32 and ok_iw32 and ok_png32):
        print(
            f"  [FAIL] i686 netutils failed (ifc={ok_ifc32} ifs={ok_ifs32} iw={ok_iw32} "
            f"png={ok_png32})\n{vga_ifc32}\n{vga_ifs32}\n{vga_iw32}\n{vga_png32}"
        )
        proc.kill()
        mon.close()
        return False
    for nc, expected_marker in (
        ("run /bin/arp -a", "HWtype"),
        ("run /bin/route", "Destination"),
        ("run /bin/netstat", "Active Internet"),
        ("run /bin/iptables -L", "Chain INPUT"),
        ("run /bin/iptables -A INPUT -p TCP --dport 8080 -j DROP", None),
        ("run /bin/iptables -F", None),
    ):
        ok_n32, vga_n32 = mon.send_cmd_wait(
            proc, nc, marker=expected_marker, timeout=5.0, delay=0.55,
            prompt_prefix="ring0@keira:",
        )
        if not ok_n32:
            print(f"  [FAIL] i686 netutil failed: {nc}\n{vga_n32}")
            proc.kill()
            mon.close()
            return False

    api_server.clear_hits()
    port = api_server.port
    for fcmd in (
        f"run /bin/fetch http://10.0.2.2:{port}/api/status",
        f"run /bin/fetch http://10.0.2.2:{port}/api/time",
        f"run /bin/fetch http://10.0.2.2:{port}/api/version",
        f"run /bin/fetch -o /tmp/dl32_sample.txt http://10.0.2.2:{port}/download/sample.txt",
        f"run /bin/fetch -o /tmp/dl32_fw.bin http://10.0.2.2:{port}/download/firmware.bin",
    ):
        ok_f32, vga_f32 = mon.send_cmd_wait(
            proc, fcmd, timeout=10.0, delay=0.8, prompt_prefix="ring0@keira:",
        )
        if not ok_f32:
            print(f"  [FAIL] i686 local HTTP command failed: {fcmd}\n{vga_f32}")
            proc.kill()
            mon.close()
            return False
    ok_dl32, vga_dl32 = mon.send_cmd_wait(
        proc,
        "run /bin/cat /tmp/dl32_sample.txt",
        marker="KEIRA_NETWORK_DOWNLOAD_VERIFIED_SUCCESS_2026",
        timeout=6.0,
        delay=0.4,
    )
    expected32 = {
        "/api/status",
        "/api/time",
        "/api/version",
        "/download/sample.txt",
        "/download/firmware.bin",
    }
    served32 = api_server.hits()
    if not ok_dl32 or not expected32.issubset(served32):
        print(
            f"  [FAIL] i686 local HTTP failed (dl={ok_dl32}, missing={expected32 - served32})\n"
            f"{vga_dl32}"
        )
        proc.kill()
        mon.close()
        return False

    if online:
        ok_ip32, vga_ip32 = mon.send_cmd_wait(
            proc, "run /bin/curl -v http://icanhazip.com", marker="200 OK", timeout=25.0, delay=1.2
        )
        ok_tls32, vga_tls32 = mon.send_cmd_wait(
            proc, "run /bin/curl -v https://icanhazip.com", marker="200 OK", timeout=35.0, delay=1.2
        )
        mon.send_cmd_wait(
            proc,
            "run /bin/fetch -o /mnt/ext4/geo32.json https://api.ipify.org/?format=json",
            prompt_prefix="ring0@keira:",
            timeout=35.0,
            delay=1.2,
        )
        ok_geo32, vga_geo32 = mon.send_cmd_wait(
            proc, "run /bin/cat /mnt/ext4/geo32.json", marker='"ip"', timeout=10.0, delay=0.5
        )
        mon.send_cmd_wait(proc, "sync", prompt_prefix="ring0@keira:", timeout=5.0, delay=0.4)
        mon.capture_screenshot("net_kcc_online", "i686")
        if not (ok_ip32 and ok_tls32 and ok_geo32):
            print(
                f"  [FAIL] i686 public internet HTTP/HTTPS fetch failed! "
                f"ip32={ok_ip32} tls32={ok_tls32} geo32={ok_geo32}\n"
                f"{vga_ip32}\n{vga_tls32}\n{vga_geo32}"
            )
            proc.kill()
            mon.close()
            return False

    ok_scr32, vga_scr32 = mon.send_cmd_wait(
        proc,
        "run /bin/sh /etc/test_scripting.sh arg_one",
        marker=f"version={KERNEL_VERSION}",
        timeout=10.0,
        delay=1.2,
    )
    mon.capture_screenshot("sh_scripting", "i686")
    if not ok_scr32:
        print(f"  [FAIL] i686 sh scripting version check failed:\n{vga_scr32}")
        proc.kill()
        mon.close()
        return False

    ok_fz32, vga_fz32 = mon.send_cmd_wait(
        proc,
        "run /bin/fuzz_abi",
        marker=f"Keira Kernel v{KERNEL_VERSION} Production Stability Criteria: 100% MET [OK]",
        timeout=360.0,
        delay=2.0,
    )
    if not ok_fz32:
        print(f"  [FAIL] i686 fuzz_abi failed:\n{vga_fz32}")
        proc.kill()
        mon.close()
        return False
    mon.capture_screenshot("fuzz_abi", "i686")

    ok_sh32, _ = mon.send_cmd_wait(proc, "sh", prompt_prefix="keira:/", timeout=6.0, delay=0.6)
    ok_ex32, _ = mon.send_cmd_wait(proc, "exit", marker="ring0@keira:", timeout=5.0, delay=0.6)
    if not (ok_sh32 and ok_ex32):
        print(f"  [FAIL] i686 Ring 0 sh transition failed (sh={ok_sh32} ex={ok_ex32})")
        proc.kill()
        mon.close()
        return False

    mon.send_lines(proc, "sync\npoweroff", delay=0.5)
    time.sleep(0.8)
    vga_off32 = mon.get_vga_text()
    mon.capture_screenshot("poweroff", "i686")
    proc.kill()
    mon.close()
    if "Powering off Keira Kernel" not in vga_off32:
        print(f"  [FAIL] i686 Ring 0 poweroff message missing:\n{vga_off32}")
        return False

    if not _verify_ext4_image(ext4_disk, "i686"):
        return False
    print("[PASS] i686 full E2E verification passed!")
    return True
