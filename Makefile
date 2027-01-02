# SPDX-License-Identifier: GPL-2.0-only

# Master Build System Architecture
#
# Orchestrates the pure Rust kernel and assembly bootstrap compilation pipeline:
#   1. NASM (Assembly)  : Compiles 32-bit and 64-bit boot trampolines & ISR handlers.
#   2. Cargo (Rust Core): Compiles `no_std` 100% Pure Rust kernel static library (`.a`).
#   3. LD (Linker)      : Links object files into a single ELF kernel executable.
#   4. Userland (C)     : Autonomous Ring 3 C runtime and utilities (userland/Makefile).
#   5. GRUB (Bootloader): Packages kernel and USTAR initrd into a bootable ISO.

SHELL           := /bin/bash

# Include Linux-style configuration file if present
-include .config

# Include Linux-grade Kbuild infrastructure helpers
include scripts/Kbuild.include

# Target Architecture: x86_64 (default) or i686 (pure 32-bit x86)
ifndef ARCH
    ifeq ($(CONFIG_ARCH_I686),y)
        ARCH    := i686
    else ifeq ($(CONFIG_ARCH_X86_64),y)
        ARCH    := x86_64
    else
        ARCH    := x86_64
    endif
endif

# Toolchain executables
ASM             := nasm
export CC       := gcc
LD              := ld
NM              := nm
CARGO           := cargo
GRUB_MKRESCUE   := $(shell command -v grub-mkrescue 2>/dev/null || command -v grub2-mkrescue 2>/dev/null || echo grub-mkrescue)

# Project naming & version metadata
KERNEL_NAME     := keira
KERNEL_ELF_NAME := vmkeira
VERSION         := $(shell grep -m 1 '^version = ' Cargo.toml | cut -d '"' -f 2)
VERSION_ID      := $(subst .,_,$(VERSION))
ARCH_UPPER      := $(shell echo $(ARCH) | tr a-z A-Z)

# Architecture-isolated build directory hierarchy
BUILD_ROOT      := build
BUILD_DIR       := $(BUILD_ROOT)/x86/$(ARCH)
BIN_DIR         := $(BUILD_DIR)/bin
ISO_OUT_DIR     := $(BUILD_DIR)/iso
DISK_DIR        := $(BUILD_DIR)/disk
OBJ_DIR         := $(BUILD_DIR)/obj
STAGING_DIR     := $(BUILD_DIR)/staging
# Userland build switch resolved before staging paths and ISO outputs
ifeq ($(CONFIG_USERLAND),y)
    USERLAND    ?= 1
else ifeq ($(CONFIG_USERLAND),n)
    USERLAND    ?= 0
else ifneq ($(wildcard .config),)
    USERLAND    ?= 0
else
    USERLAND    ?= 1
endif
export KEIRA_USERLAND := $(USERLAND)

ifeq ($(USERLAND),0)
    ISO_DIR       := $(STAGING_DIR)/isofiles-bare
    ISO_VOLUME_ID := KEIRA_$(VERSION_ID)_BARE_$(ARCH_UPPER)
    KERNEL_ISO    := $(ISO_OUT_DIR)/$(KERNEL_NAME)-$(VERSION)-bare-$(ARCH).iso
else
    ISO_DIR       := $(STAGING_DIR)/isofiles
    ISO_VOLUME_ID := KEIRA_$(VERSION_ID)_$(ARCH_UPPER)
    KERNEL_ISO    := $(ISO_OUT_DIR)/$(KERNEL_NAME)-$(VERSION)-$(ARCH).iso
endif
GRUB_ISO_FLAGS  := --product-name="Keira" --product-version="$(VERSION)" \
                   -volid "$(ISO_VOLUME_ID)" -appid "Keira $(VERSION) ($(ARCH))"
FS_ROOT         := $(STAGING_DIR)/fs_root
FS_ROOT_STAMP   := $(STAGING_DIR)/.fs-root-stamp-$(USERLAND)

KERNEL_BIN      := $(BIN_DIR)/$(KERNEL_ELF_NAME)
SYSTEM_MAP      := $(BUILD_DIR)/System.map
DISK_IMG        := $(DISK_DIR)/disk.img
EXT4_IMG        := $(DISK_DIR)/ext4.img
SWAP_IMG        := $(DISK_DIR)/swap.img
INITRD_IMG      := $(DISK_DIR)/initramfs.img

ifeq ($(CONFIG_SMP),y)
    ifdef CONFIG_QEMU_CPUS
        SMP     ?= $(CONFIG_QEMU_CPUS)
    else ifdef CONFIG_MAX_CPUS
        SMP     ?= $(CONFIG_MAX_CPUS)
    else
        SMP     ?= 2
    endif
else ifeq ($(CONFIG_SMP),n)
    SMP         ?= 1
else ifdef CONFIG_SMP
    SMP         ?= $(CONFIG_SMP)
else ifneq ($(wildcard .config),)
    SMP         ?= 1
else
    SMP         ?= 2
endif

ifdef CONFIG_DISK_SIZE
    DISK_SIZE   ?= $(CONFIG_DISK_SIZE)
else
    DISK_SIZE   ?= 32
endif

ifdef CONFIG_QEMU_MEM
    QEMU_MEM    ?= $(subst ",,$(CONFIG_QEMU_MEM))
else
    QEMU_MEM    ?= 128M
endif

USER_DIR        ?= userland
USERLAND_SRCS   := $(shell find $(USER_DIR) -path "$(USER_DIR)/build" -prune -o -type f ! -name "*.o" ! -name "*.a" ! -name "*.elf" ! -name "*.d" -print)

# Verbose mode: set V=1 to display raw command executions
ifeq ($(V),1)
    Q           :=
else
    Q           := @
endif

# Architecture-specific compilation flags
ifeq ($(ARCH),i686)
    ASM_FLAGS   := -f elf32 -I arch/x86/common/include/
    LD_FLAGS    := -m elf_i386 -n -T arch/x86/i686/linker.ld --gc-sections --no-warn-rwx-segments
    RUST_TARGET := targets/x86/i686/i686-keira-none.json
    RUST_MODE   := release
    RUST_LIB    := target/i686-keira-none/$(RUST_MODE)/libkeira_kernel.a
    QEMU        := qemu-system-i386
else
    ASM_FLAGS   := -f elf64 -I arch/x86/common/include/
    LD_FLAGS    := -n -T arch/x86/x86_64/linker.ld --gc-sections --no-warn-rwx-segments
    RUST_TARGET := targets/x86/x86_64/x86_64-keira-none.json
    RUST_MODE   := release
    RUST_LIB    := target/x86_64-keira-none/$(RUST_MODE)/libkeira_kernel.a
    QEMU        := qemu-system-x86_64
endif

# Load master root Kbuild manifest
include Kbuild

ASM_SRCS        := $(asm-src-y)
ASM_OBJS        := $(patsubst %.asm,$(OBJ_DIR)/%.asm.o,$(ASM_SRCS))
ALL_OBJS        := $(ASM_OBJS)

# QEMU hardware & emulation flags
ifeq ($(USERLAND),0)
    QEMU_DISK_FLAGS :=
else
    QEMU_DISK_FLAGS := -device ahci,id=ahci0 \
                       -drive file=$(DISK_IMG),format=raw,id=sata0,if=none \
                       -device ide-hd,drive=sata0,bus=ahci0.0 \
                       -drive file=$(EXT4_IMG),format=raw,id=sata1,if=none \
                       -device ide-hd,drive=sata1,bus=ahci0.1 \
                       -drive file=$(SWAP_IMG),format=raw,id=sata2,if=none \
                       -device ide-hd,drive=sata2,bus=ahci0.2
endif

QEMU_FLAGS      := -cdrom $(KERNEL_ISO) \
                   -smp $(SMP) \
                   $(QEMU_DISK_FLAGS) \
                   -device e1000,netdev=net0 \
                   -netdev user,id=net0 \
                   -boot d \
                   -serial stdio \
                   -no-shutdown \
                   -m $(QEMU_MEM)

QEMU_NET_FLAGS  := $(QEMU_FLAGS)

# Terminal logging definitions (plain text)
LOG_ASM         := printf "  [ASM]   %s\n"
LOG_CARGO       := printf "  [CARGO] %s\n"
LOG_LD          := printf "  [LD]    %s\n"
LOG_ISO         := printf "  [ISO]   %s\n"
LOG_DISK        := printf "  [DISK]  %s\n"
LOG_DONE        := printf "[DONE]  %s\n"
LOG_INFO        := printf "[INFO]  %s\n"
LOG_WARN        := printf "[WARN]  %s\n"
LOG_ERR         := printf "[ERR]   %s\n"
LOG_CHECK       := printf "  [OK]    %s\n"
LOG_MISS        := printf "  [MISS]  %s\n"

# Active Ring 0 supervisor diagnostic command manifest
SHELL_CMDS      := system cpu smp memory buddyinfo slabinfo devices drivers \
                   lsmod insmod rmmod modinfo regs irq disk dcache \
                   icache mount pipes daemons sync syslog unwind watchpoint \
                   wipe pidinfo secinfo aslrinfo rnginfo rlimit unixsock vmainfo \
                   waitqueue workqueue pollinfo selectinfo run sh reset power \
                   poweroff help

# Phony targets declaration
.PHONY: all full fll run run-64 run-32 run-x86_64 run-i686 run-bare debug clean mrproper distclean rust kernel kernel-iso iso dirs \
        format lint user libc docs htmldocs docs-clean docs-lint docs-check docs-linkcheck docs-info docs-venv docs-deps pdfdocs disk initrd initramfs help info check \
        size objdump bloat faddr2line qemu-net test test-all test-e2e test-unit test-kbuild fs-root user-format user-lint user-size user-test user-info \
        preflight preflight-qemu preflight-format preflight-lint menuconfig defconfig full_defconfig pure_defconfig kernel_defconfig savedefconfig oldconfig headers_install test-smoke

.DEFAULT_GOAL   := all

# Toolchain preflight dependency guards
preflight: ## Validate presence of all essential build, packaging and filesystem utilities
	@MISSING=""; \
	TOOLS="$(ASM) $(LD) $(CARGO) rustc $(GRUB_MKRESCUE) xorriso tar dd python3"; \
	if [ "$(USERLAND)" != "0" ]; then \
	    TOOLS="$$TOOLS $(CC) mkfs.fat mkfs.ext4 mkswap mmd mcopy"; \
	fi; \
	for tool in $$TOOLS; do \
	    if ! command -v $$tool >/dev/null 2>&1; then \
	        MISSING="$$MISSING $$tool"; \
	    fi; \
	done; \
	if [ -n "$$MISSING" ]; then \
	    printf "\n"; \
	    $(LOG_ERR) "Missing required build tool(s):$$MISSING"; \
	    printf "\n"; \
	    $(LOG_INFO) "Please install missing dependencies using your host package manager:"; \
	    printf "  Ubuntu / Debian:\n"; \
	    printf "    sudo apt-get update && sudo apt-get install -y nasm gcc binutils cargo rustc grub-pc-bin grub-common xorriso dosfstools e2fsprogs mtools tar coreutils python3\n\n"; \
	    printf "  Arch Linux:\n"; \
	    printf "    sudo pacman -S --needed nasm gcc binutils rust grub xorriso dosfstools e2fsprogs mtools tar coreutils python\n\n"; \
	    printf "  Fedora / RHEL:\n"; \
	    printf "    sudo dnf install -y nasm gcc binutils cargo rustc grub2-tools-extra xorriso dosfstools e2fsprogs mtools tar coreutils python3\n\n"; \
	    printf "  Rust Nightly (required):\n"; \
	    printf "    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh && rustup default nightly\n\n"; \
	    exit 1; \
	else \
	    if [ "$$MAKECMDGOALS" = "preflight" ] || [ "$(MAKECMDGOALS)" = "preflight" ]; then \
	        $(LOG_DONE) "All core build tools verified"; \
	    fi; \
	fi

preflight-qemu: ## Validate presence of QEMU hypervisor for current target architecture
	@if ! command -v $(QEMU) >/dev/null 2>&1; then \
	    printf "\n"; \
	    $(LOG_ERR) "Missing QEMU hypervisor: $(QEMU)"; \
	    printf "\n"; \
	    $(LOG_INFO) "Please install QEMU using your host package manager:"; \
	    printf "  Ubuntu / Debian:\n"; \
	    printf "    sudo apt-get update && sudo apt-get install -y qemu-system-x86\n\n"; \
	    printf "  Arch Linux:\n"; \
	    printf "    sudo pacman -S --needed qemu-system-x86 qemu-desktop\n\n"; \
	    printf "  Fedora / RHEL:\n"; \
	    printf "    sudo dnf install -y qemu-system-x86\n\n"; \
	    exit 1; \
	else \
	    if ! echo "$(MAKECMDGOALS)" | grep -qE '(^| )(test|test-all|test-e2e)( |$$)' && \
	       ! $(QEMU) -display help 2>&1 | grep -qE 'gtk|sdl'; then \
	        printf "\n"; \
	        $(LOG_WARN) "QEMU graphical desktop backend (GTK/SDL) not detected"; \
	        $(LOG_INFO) "Install desktop display packages so QEMU window can open:"; \
	        printf "  Arch Linux:\n"; \
	        printf "    sudo pacman -S --needed qemu-desktop\n"; \
	        printf "  Ubuntu / Debian:\n"; \
	        printf "    sudo apt-get install -y qemu-system-gui\n"; \
	        printf "  Fedora / RHEL:\n"; \
	        printf "    sudo dnf install -y qemu-ui-gtk qemu-ui-sdl\n\n"; \
	    fi; \
	    if [ "$$MAKECMDGOALS" = "preflight-qemu" ] || [ "$(MAKECMDGOALS)" = "preflight-qemu" ]; then \
	        $(LOG_DONE) "QEMU hypervisor verified: $(QEMU)"; \
	    fi; \
	fi

preflight-format: ## Validate presence of code formatting utilities
	@MISSING=""; \
	for tool in cargo clang-format; do \
	    if ! command -v $$tool >/dev/null 2>&1; then \
	        MISSING="$$MISSING $$tool"; \
	    fi; \
	done; \
	if [ -n "$$MISSING" ]; then \
	    printf "\n"; \
	    $(LOG_ERR) "Missing formatting tool(s):$$MISSING"; \
	    printf "\n"; \
	    $(LOG_INFO) "Please install formatting tools using your host package manager:"; \
	    printf "  Ubuntu / Debian:\n"; \
	    printf "    sudo apt-get update && sudo apt-get install -y clang-format cargo\n\n"; \
	    printf "  Arch Linux:\n"; \
	    printf "    sudo pacman -S --needed clang rust\n\n"; \
	    printf "  Fedora / RHEL:\n"; \
	    printf "    sudo dnf install -y clang-tools-extra cargo\n\n"; \
	    exit 1; \
	else \
	    if [ "$$MAKECMDGOALS" = "preflight-format" ] || [ "$(MAKECMDGOALS)" = "preflight-format" ]; then \
	        $(LOG_DONE) "All formatting tools verified"; \
	    fi; \
	fi

preflight-lint: ## Validate presence of static analysis utilities
	@if ! command -v clang-tidy >/dev/null 2>&1; then \
	    printf "\n"; \
	    $(LOG_ERR) "Missing static analysis tool: clang-tidy"; \
	    printf "\n"; \
	    $(LOG_INFO) "Please install clang-tidy using your host package manager:"; \
	    printf "  Ubuntu / Debian:\n"; \
	    printf "    sudo apt-get update && sudo apt-get install -y clang-tidy\n\n"; \
	    printf "  Arch Linux:\n"; \
	    printf "    sudo pacman -S --needed clang\n\n"; \
	    printf "  Fedora / RHEL:\n"; \
	    printf "    sudo dnf install -y clang-tools-extra\n\n"; \
	    exit 1; \
	else \
	    if [ "$$MAKECMDGOALS" = "preflight-lint" ] || [ "$(MAKECMDGOALS)" = "preflight-lint" ]; then \
	        $(LOG_DONE) "Static analysis tool verified: clang-tidy"; \
	    fi; \
	fi

# Primary build targets
ifeq ($(USERLAND),0)
    DISK_TARGET :=
else
    DISK_TARGET := $(DISK_IMG) $(EXT4_IMG) $(SWAP_IMG)
endif

all: preflight $(KERNEL_ISO) $(DISK_TARGET) ## Build kernel, ISO image and FAT16/EXT4 disk images for current ARCH

kernel: preflight $(KERNEL_BIN) ## Build only the Ring 0 kernel binary (ELF)

kernel-iso: preflight ## Build pure kernel bootable ISO without userland binaries
	$(Q)$(MAKE) USERLAND=0 iso

run-bare: preflight-qemu ## Launch pure Ring 0 kernel in QEMU without userland disk
	$(Q)$(MAKE) USERLAND=0 run

full: preflight ## Build kernel and ISO images for all supported architectures (x86_64 & i686)
	@$(LOG_INFO) "Building Keira for all architectures (x86_64 & i686)..."
	$(Q)$(MAKE) ARCH=x86_64 all
	$(Q)$(MAKE) ARCH=i686 all
	@$(LOG_DONE) "Full multi-architecture build complete"

fll: full

iso: preflight $(KERNEL_ISO) ## Package GRUB Multiboot2 bootable ISO image

disk: preflight $(DISK_IMG) $(EXT4_IMG) $(SWAP_IMG) ## Create and populate FAT16, EXT4 and swap disk images

initrd initramfs: preflight $(INITRD_IMG) ## Build RAM Disk USTAR initramfs archive

user: preflight ## Build user-space C runtime, standard library and binaries
	@$(LOG_INFO) "Delegating userland build to $(USER_DIR)/Makefile ($(ARCH))..."
	$(Q)$(MAKE) -C $(USER_DIR) all ARCH=$(ARCH) BUILD_DIR=$(CURDIR)/$(BUILD_DIR)/userland V=$(V)
	@$(LOG_DONE) "Userland build complete ($(ARCH))"

libc: preflight ## Build userland freestanding C standard library (libc.a)
	@$(LOG_INFO) "Delegating libc build to $(USER_DIR)/Makefile ($(ARCH))..."
	$(Q)$(MAKE) -C $(USER_DIR) libc ARCH=$(ARCH) BUILD_DIR=$(CURDIR)/$(BUILD_DIR)/userland V=$(V)
	@$(LOG_DONE) "Userland libc build complete ($(ARCH))"

docs htmldocs: ## Build Sphinx technical documentation (HTML)
	@$(LOG_INFO) "Building Sphinx HTML documentation..."
	$(Q)$(MAKE) -C docs html V=$(V)
	@$(LOG_DONE) "Documentation build complete: docs/_build/html/index.html"

docs-clean: ## Remove generated Sphinx documentation build artifacts
	@$(LOG_INFO) "Cleaning documentation artifacts..."
	$(Q)$(MAKE) -C docs clean V=$(V)
	@$(LOG_DONE) "Documentation clean complete"

docs-lint docs-check: ## Verify all documentation files for SPDX and style compliance
	@$(LOG_INFO) "Linting documentation..."
	$(Q)$(MAKE) -C docs lint V=$(V)
	@$(LOG_DONE) "Documentation linting complete"

docs-linkcheck: ## Verify external documentation hyperlinks
	@$(LOG_INFO) "Checking documentation links..."
	$(Q)$(MAKE) -C docs linkcheck V=$(V)
	@$(LOG_DONE) "Documentation linkcheck complete"

docs-info: ## Display Sphinx documentation build environment and metrics
	$(Q)$(MAKE) -C docs info V=$(V)

docs-venv docs-deps: ## Setup Python virtual environment and install Sphinx dependencies
	$(Q)$(MAKE) -C docs venv V=$(V)

pdfdocs: ## Compile PDF technical documentation via LaTeX
	@$(LOG_INFO) "Building Sphinx PDF documentation..."
	$(Q)$(MAKE) -C docs pdfdocs V=$(V)
	@$(LOG_DONE) "Documentation PDF build complete"

user-format: preflight-format ## Format all userland C source and header files
	$(Q)$(MAKE) -C $(USER_DIR) format V=$(V)

user-lint: preflight-lint ## Perform static analysis on userland C code using clang-tidy
	$(Q)$(MAKE) -C $(USER_DIR) lint ARCH=$(ARCH) BUILD_DIR=$(CURDIR)/$(BUILD_DIR)/userland V=$(V)

user-size: ## Display sizes of userland library and compiled executables
	$(Q)$(MAKE) -C $(USER_DIR) size ARCH=$(ARCH) BUILD_DIR=$(CURDIR)/$(BUILD_DIR)/userland V=$(V)

user-test: ## Verify userland diagnostic and ABI test binaries
	$(Q)$(MAKE) -C $(USER_DIR) test ARCH=$(ARCH) BUILD_DIR=$(CURDIR)/$(BUILD_DIR)/userland V=$(V)

user-info: ## Display userland architecture and toolchain configuration
	$(Q)$(MAKE) -C $(USER_DIR) info ARCH=$(ARCH) BUILD_DIR=$(CURDIR)/$(BUILD_DIR)/userland V=$(V)

rust: preflight | dirs ## Build Rust kernel static library
	@$(LOG_CARGO) "Building Rust kernel ($(ARCH) $(RUST_MODE))..."
	$(Q)set -o pipefail; $(CARGO) -Zjson-target-spec -Zbuild-std=core,compiler_builtins build --target $(RUST_TARGET) --$(RUST_MODE) -p keira-kernel 2>&1 | sed 's/^/        /'

dirs: preflight include/generated/autoconf.h ## Create architecture-isolated build output directory hierarchy
	$(Q)mkdir -p $(BUILD_ROOT) $(BUILD_DIR) $(BUILD_DIR)/lib $(BIN_DIR) $(ISO_OUT_DIR) $(DISK_DIR) $(OBJ_DIR) $(STAGING_DIR) include/generated

include/generated/autoconf.h: $(wildcard .config)
	@if [ ! -f .config ]; then \
	    ARCH=$(ARCH) python3 scripts/kconfig/conf.py --defconfig Kconfig; \
	fi
	$(Q)python3 scripts/kconfig/genheader.py .config include/generated/autoconf.h

# Binary & ISO construction rules
ifeq ($(USERLAND),0)
$(KERNEL_ISO): $(KERNEL_BIN) | dirs
	@$(LOG_ISO) "Creating standalone pure-kernel bootable ISO ($(ARCH))..."
	$(Q)rm -rf $(ISO_DIR)
	$(Q)mkdir -p $(ISO_DIR)/boot/grub
	$(Q)cp $(KERNEL_BIN) $(ISO_DIR)/boot/vmkeira-$(VERSION)-$(ARCH)
	$(Q)cp $(SYSTEM_MAP) $(ISO_DIR)/boot/System.map-$(VERSION)-$(ARCH)
	$(Q)printf 'set timeout=0\nset default=0\n\nmenuentry "Keira $(VERSION) ($(ARCH), Ring 0)" {\n\tmultiboot2 /boot/vmkeira-$(VERSION)-$(ARCH) console=ring0 quiet\n\tboot\n}\n' > $(ISO_DIR)/boot/grub/grub.cfg
	$(Q)$(GRUB_MKRESCUE) $(GRUB_ISO_FLAGS) -o $(KERNEL_ISO) $(ISO_DIR) 2>/dev/null
	@$(LOG_DONE) "$(KERNEL_ISO) ready"
else
$(KERNEL_ISO): $(KERNEL_BIN) $(INITRD_IMG) | dirs
	@$(LOG_ISO) "Creating bootable ISO ($(ARCH))..."
	$(Q)rm -rf $(ISO_DIR)
	$(Q)mkdir -p $(ISO_DIR)/boot/grub
	$(Q)cp $(KERNEL_BIN) $(ISO_DIR)/boot/vmkeira-$(VERSION)-$(ARCH)
	$(Q)cp $(SYSTEM_MAP) $(ISO_DIR)/boot/System.map-$(VERSION)-$(ARCH)
	$(Q)cp $(INITRD_IMG) $(ISO_DIR)/boot/initramfs-$(VERSION)-$(ARCH).img
	$(Q)printf 'set timeout=0\nset default=0\n\nmenuentry "Keira $(VERSION) ($(ARCH))" {\n\tmultiboot2 /boot/vmkeira-$(VERSION)-$(ARCH) console=tty0 root=/dev/sda quiet\n\tmodule2 /boot/initramfs-$(VERSION)-$(ARCH).img initrd\n\tboot\n}\n' > $(ISO_DIR)/boot/grub/grub.cfg
	$(Q)$(GRUB_MKRESCUE) $(GRUB_ISO_FLAGS) -o $(KERNEL_ISO) $(ISO_DIR) 2>/dev/null
	@$(LOG_DONE) "$(KERNEL_ISO) ready"
endif

$(KERNEL_BIN): $(ALL_OBJS) $(RUST_LIB) FORCE | dirs
	@$(LOG_LD) "Linking kernel ($(ARCH))..."
	$(Q)$(LD) $(LD_FLAGS) -o $(KERNEL_BIN) $(ALL_OBJS) $(RUST_LIB)
	$(Q)$(NM) -n $(KERNEL_BIN) > $(SYSTEM_MAP)
	@$(LOG_DONE) "$(KERNEL_BIN) ready"

$(RUST_LIB): rust FORCE

FORCE:

$(OBJ_DIR)/%.asm.o: %.asm | dirs
	@$(LOG_ASM) "$< ($(ARCH))"
	$(Q)mkdir -p $(dir $@)
	$(Q)$(ASM) $(ASM_FLAGS) -o $@ $<

# Linux-style configuration generation targets
menuconfig: ## Launch interactive ncurses configuration editor
	$(Q)python3 scripts/kconfig/mconf.py Kconfig
	$(Q)python3 scripts/kconfig/genheader.py .config include/generated/autoconf.h

defconfig full_defconfig: ## Generate default configuration with userland enabled
	$(Q)ARCH=$(ARCH) python3 scripts/kconfig/conf.py --defconfig Kconfig
	$(Q)python3 scripts/kconfig/genheader.py .config include/generated/autoconf.h
	@$(LOG_DONE) "Generated default configuration (.config) with userland enabled ($(ARCH))"

pure_defconfig kernel_defconfig: ## Generate pure freestanding Ring 0 configuration without userland
	$(Q)ARCH=$(ARCH) python3 scripts/kconfig/conf.py --pure-defconfig Kconfig
	$(Q)python3 scripts/kconfig/genheader.py .config include/generated/autoconf.h
	@$(LOG_DONE) "Generated pure Ring 0 kernel configuration (.config) ($(ARCH))"

savedefconfig: ## Save minimal configuration to defconfig
	$(Q)python3 scripts/kconfig/conf.py --savedefconfig defconfig Kconfig
	@$(LOG_DONE) "Saved minimal configuration to defconfig"

oldconfig: ## Validate and refresh existing .config
	$(Q)python3 scripts/kconfig/conf.py --oldconfig Kconfig
	$(Q)python3 scripts/kconfig/genheader.py .config include/generated/autoconf.h
	@$(LOG_DONE) "Refreshed configuration (.config)"

INSTALL_HDR_PATH ?= include/uapi

headers_install: ## Export Ring 3 userland ABI headers to $(INSTALL_HDR_PATH)
	@$(LOG_INFO) "Exporting Ring 3 UAPI headers to $(INSTALL_HDR_PATH)..."
	$(Q)mkdir -p $(INSTALL_HDR_PATH)/sys $(INSTALL_HDR_PATH)/arpa
	$(Q)rm -f $(INSTALL_HDR_PATH)/*.h $(INSTALL_HDR_PATH)/sys/*.h $(INSTALL_HDR_PATH)/arpa/*.h
	$(Q)cp $(USER_DIR)/libc/include/arpa/*.h $(INSTALL_HDR_PATH)/arpa/
	$(Q)cp $(USER_DIR)/libc/include/sys/*.h $(INSTALL_HDR_PATH)/sys/
	$(Q)cp $(USER_DIR)/libc/include/*.h $(INSTALL_HDR_PATH)/
	@$(LOG_DONE) "Ring 3 UAPI headers successfully exported to $(INSTALL_HDR_PATH)"

# Canonical root filesystem & disk image rules
ifeq ($(USERLAND),0)
$(FS_ROOT_STAMP): $(wildcard .config) | dirs
	@$(LOG_INFO) "Populating minimal mountpoint hierarchy for pure kernel mode ($(ARCH))..."
	$(Q)rm -rf $(FS_ROOT) $(STAGING_DIR)/.fs-root-stamp-*
	$(Q)mkdir -p $(FS_ROOT)/dev $(FS_ROOT)/proc $(FS_ROOT)/sys $(FS_ROOT)/mnt $(FS_ROOT)/tmp
	$(Q)touch $(FS_ROOT_STAMP)
	@$(LOG_DONE) "Minimal kernel filesystem layout ready ($(ARCH))"
else
$(FS_ROOT_STAMP): $(USERLAND_SRCS) Cargo.toml $(USER_DIR)/Makefile $(wildcard .config) | dirs
	@$(LOG_INFO) "Populating userland root filesystem staging ($(ARCH))..."
	$(Q)rm -rf $(FS_ROOT) $(STAGING_DIR)/.fs-root-stamp-*
	$(Q)mkdir -p $(FS_ROOT)/bin
	$(Q)mkdir -p $(FS_ROOT)/dev
	$(Q)mkdir -p $(FS_ROOT)/proc
	$(Q)mkdir -p $(FS_ROOT)/sys
	$(Q)mkdir -p $(FS_ROOT)/etc
	$(Q)mkdir -p $(FS_ROOT)/include/sys
	$(Q)mkdir -p $(FS_ROOT)/lib
	$(Q)mkdir -p $(FS_ROOT)/mnt/ext4
	$(Q)mkdir -p $(FS_ROOT)/usr/src
	$(Q)mkdir -p $(FS_ROOT)/tmp
	$(Q)mkdir -p $(FS_ROOT)/var/log
	$(Q)mkdir -p $(FS_ROOT)/var/run
	$(Q)$(MAKE) -C $(USER_DIR) install DESTDIR=$(CURDIR)/$(FS_ROOT) ARCH=$(ARCH) BUILD_DIR=$(CURDIR)/$(BUILD_DIR)/userland V=$(V)
	$(Q)printf "keira\n" > $(FS_ROOT)/etc/hostname
	$(Q)printf "127.0.0.1\tlocalhost\n::1\t\tlocalhost\n10.0.2.15\tkeira\n" > $(FS_ROOT)/etc/hosts
	$(Q)printf '/* Keira Comprehensive KCC Sample Program */\n\nint compute(int x, int y) {\n    int res = (x * y) + (x %% y);\n    return res ^ (x >> 1);\n}\n\nvoid main(void) {\n    printf("Keira KCC Compiler Execution\\n");\n    int i = 0, total = 0;\n    while (i < 10) {\n        i++;\n        if (i == 5) continue;\n        if (i > 8) break;\n        total += compute(i, 3);\n    }\n    printf("KCC compilation & execution complete!\\n");\n}\n' > $(FS_ROOT)/usr/src/main.c
	$(Q)touch $(FS_ROOT)/tmp/.keep
	$(Q)touch $(FS_ROOT_STAMP)
	@$(LOG_DONE) "Userland root filesystem staging ready ($(ARCH))"
endif

fs-root: $(FS_ROOT_STAMP)

$(DISK_IMG): $(FS_ROOT_STAMP)
	@rm -f $(DISK_IMG)
	@$(LOG_DISK) "Creating $(DISK_SIZE)MB FAT16 disk image ($(ARCH))..."
	$(Q)dd if=/dev/zero of=$(DISK_IMG) bs=1M count=$(DISK_SIZE) 2>/dev/null
	$(Q)mkfs.fat -F 16 -n KEIRA_FAT16 $(DISK_IMG) >/dev/null
	@$(LOG_DISK) "Creating nested Keira directory structure ($(ARCH))..."
	$(Q)mmd -i $(DISK_IMG) ::/bin ::/dev ::/proc ::/sys ::/etc ::/include ::/include/sys ::/lib ::/mnt ::/mnt/ext4 ::/usr ::/usr/src ::/tmp ::/var ::/var/log ::/var/run 2>/dev/null || true
	$(Q)for d in $$(cd $(FS_ROOT) && find . -mindepth 1 -type d | sed 's|^\./||' | sort); do \
	    mmd -D s -i $(DISK_IMG) ::/$$d 2>/dev/null || true; \
	done
	@$(LOG_DISK) "Populating disk image with system files ($(ARCH))..."
	$(Q)for f in $$(cd $(FS_ROOT) && find . -type f | sed 's|^\./||'); do \
	    mcopy -o -i $(DISK_IMG) $(FS_ROOT)/$$f ::/$$f; \
	done
	@$(LOG_DONE) "$(DISK_IMG) ready"

$(EXT4_IMG): | dirs
	@rm -f $(EXT4_IMG)
	@$(LOG_DISK) "Creating 16MB EXT4 read-write disk image ($(ARCH))..."
	$(Q)dd if=/dev/zero of=$(EXT4_IMG) bs=1M count=16 2>/dev/null
	$(Q)mkfs.ext4 -F -q -b 4096 -L KEIRA_EXT4_ROOT -O ^has_journal,extent,filetype,^metadata_csum,^64bit,^orphan_file $(EXT4_IMG)
	@$(LOG_DONE) "$(EXT4_IMG) ready"

$(SWAP_IMG): | dirs
	@rm -f $(SWAP_IMG)
	@$(LOG_DISK) "Creating 16MB swap disk image ($(ARCH))..."
	$(Q)dd if=/dev/zero of=$(SWAP_IMG) bs=1M count=16 2>/dev/null
	$(Q)mkswap -q $(SWAP_IMG)
	@$(LOG_DONE) "$(SWAP_IMG) ready"

$(INITRD_IMG): $(FS_ROOT_STAMP) | dirs
	@$(LOG_INFO) "Building RAM Disk (Initramfs) ($(ARCH))..."
	$(Q)cd $(FS_ROOT) && tar -cf $(CURDIR)/$(INITRD_IMG) *
	@$(LOG_DONE) "$(INITRD_IMG) ready"

# QEMU execution & debugging targets
run: preflight-qemu all ## Launch Keira in QEMU virtual machine for current ARCH
	@$(LOG_INFO) "Launching Keira in QEMU ($(ARCH))..."
	$(Q)$(QEMU) $(QEMU_FLAGS)

run-64: run-x86_64 ## Alias for run-x86_64

run-x86_64: preflight-qemu ## Launch Keira 64-bit in QEMU (x86_64)
	$(Q)$(MAKE) ARCH=x86_64 run

run-32: run-i686 ## Alias for run-i686

run-i686: preflight-qemu ## Launch Keira pure 32-bit in QEMU (i686)
	$(Q)$(MAKE) ARCH=i686 run

debug: preflight-qemu all ## Launch Keira in QEMU debug mode (GDB on :1234)
	@$(LOG_INFO) "Launching Keira (debug mode, waiting for GDB on :1234)..."
	$(Q)$(QEMU) $(QEMU_FLAGS) -s -S

qemu-net: preflight-qemu all ## Launch Keira in QEMU with e1000 NIC emulation
	@$(LOG_INFO) "Launching Keira in QEMU with e1000 NIC..."
	$(Q)$(QEMU) $(QEMU_NET_FLAGS)

# Automated testing & verification
test-kbuild: ## Run unit tests for Kconfig engine and Kbuild primitives
	@$(LOG_INFO) "Running Kconfig & Kbuild test suite..."
	$(Q)python3 scripts/kconfig/tests/runner.py
	@$(LOG_DONE) "Kconfig & Kbuild test suite completed successfully"

test-unit: test-kbuild test-smoke ## Run cargo host unit tests, Kconfig tests and QEMU smoke unit tests
	@$(LOG_INFO) "Running cargo host unit tests across workspace..."
	$(Q)$(CARGO) test --workspace -- --test-threads=1
	@$(LOG_DONE) "Host unit tests completed successfully"

test-smoke: ## Run host-side unit tests for the QEMU smoke-test runner
	@$(LOG_INFO) "Running QEMU smoke-test runner unit tests..."
	$(Q)python3 scripts/selftests/tests/runner.py
	@$(LOG_DONE) "QEMU smoke-test runner unit tests completed successfully"

test: preflight-qemu all ## Run automated headless QEMU smoke test for current ARCH
	@$(LOG_INFO) "Running headless QEMU automated test ($(ARCH))..."
	$(Q)python3 scripts/selftests/qemu_smoke.py --timeout 30 --grace-period 2 --log "$(BUILD_DIR)/test.log" -- $(QEMU) $(QEMU_FLAGS) -display none -monitor none
	@$(LOG_DONE) "Automated smoke test complete ($(ARCH))"

test-all: preflight-qemu ## Run automated headless smoke tests on all architectures
	@$(LOG_INFO) "Running automated smoke tests across all architectures..."
	$(Q)$(MAKE) ARCH=x86_64 test
	$(Q)$(MAKE) ARCH=i686 test
	@$(LOG_DONE) "All architecture tests completed successfully"

test-e2e: preflight-qemu ## Run full dual-architecture QEMU E2E verification suite
	@$(LOG_INFO) "Running dual-architecture QEMU E2E verification suite..."
	$(Q)python3 scripts/selftests/e2e_suite.py $(E2E_ARGS)
	@$(LOG_DONE) "Dual-architecture QEMU E2E verification complete"

# Code hygiene, formatting and linting
clean: ## Remove build directory and compiled artifacts across all subsystems
	@$(LOG_INFO) "Cleaning build artifacts..."
	$(Q)if [ -d $(USER_DIR)/build ]; then rm -rf $(USER_DIR)/build; fi
	$(Q)rm -rf $(BUILD_ROOT)
	$(Q)$(CARGO) clean
	$(Q)$(MAKE) -C docs clean V=$(V) 2>/dev/null || true
	$(Q)rm -rf include/generated
	$(Q)rmdir include 2>/dev/null || true
	$(Q)find . -type f \( -name "*~" -o -name "*.swp" -o -name "*.swo" -o -name "*.bak" -o -name "*.tmp" -o -name "*.pyc" \) -delete 2>/dev/null || true
	$(Q)find . -type d -name "__pycache__" -exec rm -rf {} + 2>/dev/null || true
	@$(LOG_DONE) "Clean complete"

mrproper distclean: clean ## Restore repository to pristine state including userland, docs and .config
	$(Q)rm -f .config .config.old .config.bak .config.tmp .config_test* .tmp_config* defconfig
	$(Q)rm -rf include/generated include/uapi
	$(Q)rmdir include 2>/dev/null || true
	@$(LOG_DONE) "Repository cleaned to pristine state (.config removed)"

format: preflight-format ## Format Rust workspace and C userland sources
	@$(LOG_INFO) "Formatting Rust code..."
	$(Q)$(CARGO) fmt --all
	@$(LOG_INFO) "Formatting userland C code..."
	$(Q)$(MAKE) -C $(USER_DIR) format V=$(V)
	@$(LOG_DONE) "Formatting complete"

lint: preflight-lint ## Run comprehensive static analysis on C userland and documentation
	@$(LOG_INFO) "Linting userland C code ($(ARCH))..."
	$(Q)$(MAKE) -C $(USER_DIR) lint ARCH=$(ARCH) V=$(V)
	@$(LOG_INFO) "Linting documentation..."
	$(Q)$(MAKE) -C docs lint V=$(V)
	@$(LOG_DONE) "Comprehensive linting complete"

# Inspection & diagnostic utilities
size: $(KERNEL_BIN) ## Display kernel binary size and section breakdown
	@printf "  Section Sizes ($(ARCH)):\n"
	$(Q)size $(KERNEL_BIN) | sed 's/^/    /'
	@printf "\n  File Size ($(ARCH)):\n"
	@printf "    %s\n\n" "$$(du -h $(KERNEL_BIN) | cut -f1) ($(KERNEL_BIN))"

objdump: $(KERNEL_BIN) ## Dump kernel ELF section headers and layout
	$(Q)objdump -h $(KERNEL_BIN)

bloat: $(KERNEL_BIN) ## Compare kernel binary symbol sizes (PREV=<old_bin> CURR=<new_bin>)
	@$(LOG_INFO) "Analyzing kernel binary footprint delta ($(ARCH))..."
	$(Q)python3 scripts/bloat-o-meter $(if $(PREV),$(PREV),$(KERNEL_BIN)) $(if $(CURR),$(CURR),$(KERNEL_BIN))

faddr2line: $(KERNEL_BIN) ## Translate fault address to source location (ADDR=<addr|sym+offset>)
	@if [ -z "$(ADDR)" ]; then \
	    $(LOG_ERR) "Missing ADDR parameter. Usage: make faddr2line ADDR=<addr|sym+offset>"; \
	    exit 1; \
	fi
	@$(LOG_INFO) "Symbolizing fault address $(ADDR) ($(ARCH))..."
	$(Q)python3 scripts/faddr2line $(if $(BIN),$(BIN),$(KERNEL_BIN)) $(ADDR)

check: ## Verify all required build dependencies are installed
	@MISSING=0; \
	for tool in $(ASM) $(CC) $(LD) $(CARGO) rustc $(GRUB_MKRESCUE) xorriso $(QEMU) \
	            clang-format clang-tidy mkfs.fat mkfs.ext4 mkswap e2fsck mmd mcopy tar dd python3; do \
	    display_name=$$(basename "$$tool"); \
	    if command -v $$tool >/dev/null 2>&1; then \
	        $(LOG_CHECK) "$$display_name"; \
	    else \
	        $(LOG_MISS) "$$display_name"; \
	        MISSING=$$((MISSING + 1)); \
	    fi; \
	done; \
	printf "\n"; \
	if [ $$MISSING -eq 0 ]; then \
	    $(LOG_DONE) "All dependencies satisfied"; \
	else \
	    $(LOG_ERR) "$$MISSING missing dependencies detected"; \
	    printf "\n"; \
	    $(LOG_INFO) "Install missing dependencies using your host package manager:"; \
	    printf "  Ubuntu / Debian:\n"; \
	    printf "    sudo apt-get update && sudo apt-get install -y nasm gcc binutils cargo rustc grub-pc-bin grub-common xorriso qemu-system-x86 clang-format clang-tidy dosfstools e2fsprogs mtools tar coreutils python3\n\n"; \
	    printf "  Arch Linux:\n"; \
	    printf "    sudo pacman -S --needed nasm gcc binutils rust grub xorriso qemu-system-x86 qemu-desktop clang dosfstools e2fsprogs mtools tar coreutils python\n\n"; \
	    printf "  Fedora / RHEL:\n"; \
	    printf "    sudo dnf install -y nasm gcc binutils cargo rustc grub2-tools-extra xorriso qemu-system-x86 clang-tools-extra dosfstools e2fsprogs mtools tar coreutils python3\n\n"; \
	    printf "  Rust Nightly (required):\n"; \
	    printf "    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh && rustup default nightly\n\n"; \
	    exit 1; \
	fi

info: ## Display build configuration and toolchain versions
	@printf "Keira Kernel Build Info\n\n"
	@printf "  Kernel\n"
	@printf "    Version      : $(VERSION)\n"
	@printf "    Architecture : $(ARCH)\n"
	@printf "    Name         : $(KERNEL_NAME)\n"
	@printf "    Binary       : $(KERNEL_BIN)\n"
	@printf "    Symbol Map   : $(SYSTEM_MAP)\n"
ifeq ($(USERLAND),0)
	@printf "    Initramfs    : disabled (USERLAND=0)\n"
	@printf "    ISO          : $(KERNEL_ISO)\n"
	@printf "    Disk Image   : disabled (USERLAND=0)\n"
	@printf "    EXT4 Image   : disabled (USERLAND=0)\n"
else
	@printf "    Initramfs    : $(INITRD_IMG)\n"
	@printf "    ISO          : $(KERNEL_ISO)\n"
	@printf "    Disk Image   : $(DISK_IMG) ($(DISK_SIZE)MB FAT16)\n"
	@printf "    EXT4 Image   : $(EXT4_IMG) (16MB EXT4)\n"
endif
	@printf "    Userland     : $(USERLAND) (0=disabled, 1=enabled)\n\n"
	@printf "  Toolchain\n"
	@printf "    NASM         : $(shell $(ASM) --version 2>/dev/null | head -1 || echo 'not found')\n"
	@printf "    GCC          : $(shell $(CC) --version 2>/dev/null | head -1 || echo 'not found')\n"
	@printf "    LD           : $(shell $(LD) --version 2>/dev/null | head -1 || echo 'not found')\n"
	@printf "    Cargo        : $(shell $(CARGO) --version 2>/dev/null | head -1 || echo 'not found')\n"
	@printf "    Rustc        : $(shell rustc --version 2>/dev/null || echo 'not found')\n"
	@printf "    QEMU         : $(shell $(QEMU) --version 2>/dev/null | head -1 || echo 'not found')\n\n"
	@printf "  Source Files\n"
	@printf "    Assembly     : $(words $(ASM_SRCS)) files\n"
	@printf "    Kernel Core  : Pure Rust (12 crates)\n"
	@printf "    Shell Cmds   : $(words $(SHELL_CMDS)) commands\n"
	@printf "    Drivers      : In-Kernel Subsystems\n\n"
	@printf "  Rust Target\n"
	@printf "    Spec         : $(RUST_TARGET)\n"
	@printf "    Profile      : $(RUST_MODE)\n"
	@printf "    Output       : $(RUST_LIB)\n\n"

help: ## Display all available Makefile targets
	@printf "\nKeira Kernel Build System  v$(VERSION) ($(ARCH))\n\n"
	@printf "  Usage: make <target> [ARCH=x86_64|i686] [USERLAND=0|1] [V=1] [DISK_SIZE=N] [QEMU_MEM=NM]\n\n"
	@printf "  Build Targets:\n"
	@grep -E '^[a-zA-Z0-9_ -]+:.*?## .*$$' Makefile | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "    %-32s %s\n", $$1, $$2}'
	@printf "\n  Variables:\n"
	@printf "    ARCH=x86_64|i686     Target architecture (default: x86_64)\n"
	@printf "    USERLAND=0|1         Enable or disable userland compilation (default: 1)\n"
	@printf "    V=1                  Show raw commands (verbose mode)\n"
	@printf "    DISK_SIZE=N          FAT16 disk size in MB (default: 32)\n"
	@printf "    QEMU_MEM=NM          QEMU guest memory (default: 128M)\n\n"
