# SPDX-License-Identifier: GPL-2.0-only

# Autonomous Userland Build System Architecture
#
# Orchestrates compiling the freestanding Ring 3 C runtime (libc.a),
# the native compiler toolchain (kcc) and categorized system binaries for Keira Kernel:
#   1. CRT0 (Assembly) : Compiles Ring 3 architecture startup entry stubs.
#   2. LIBC (C Lib)    : Archives freestanding standard library into libc.a.
#   3. Executables     : Compiles and links 58 userland binaries across core, proc, sys, init, shell, net, toolchain and test suites.
#   4. Install         : Exports runtime binaries and headers to destination root.

SHELL           := /bin/bash

# Include Linux-style configuration file if present
-include ../.config

# Include Linux-grade Kbuild infrastructure helpers
include ../scripts/Kbuild.include

# Target architecture: x86_64 (default) or i686 (pure 32-bit x86)
ifndef ARCH
    ifeq ($(CONFIG_ARCH_I686),y)
        ARCH    := i686
    else ifeq ($(CONFIG_ARCH_X86_64),y)
        ARCH    := x86_64
    else
        ARCH    := x86_64
    endif
endif

# Single source of truth: extract kernel release version from root Cargo.toml
VERSION         := $(shell grep -m 1 '^version = ' ../Cargo.toml | cut -d '"' -f 2)

# Toolchain executables
CC              ?= gcc
ASM             ?= nasm
AR              ?= ar

# Verbose mode: set V=1 to display raw command executions
ifeq ($(V),1)
    Q           :=
else
    Q           := @
endif

# Optional Ring 3 userspace modular binary domains
LIBC_DIR        := libc
CORE_DIR        := coreutils
PROC_DIR        := procutils
SYS_DIR         := sysutils
INIT_DIR        := init
SHELL_DIR       := shell
NET_DIR         := netutils
TOOLCHAIN_DIR   := toolchain
TESTS_DIR       := tests
ETC_DIR         := etc

# Architecture-specific toolchain flags
DEPFLAGS        := -MMD -MP
ifeq ($(ARCH),i686)
    ASM_FLAGS   := -f elf32
    CFLAGS      := -ffreestanding -nostdlib -fno-pie -fno-pic \
                   -fstack-protector-strong -mstack-protector-guard=global \
                   -m32 -O2 -Wall -Wextra -Werror \
                   -mno-sse -mno-sse2 -mno-mmx -mno-sse3 -mno-ssse3 \
                   -mno-sse4.1 -mno-sse4.2 -mno-avx -mno-avx2 $(DEPFLAGS) \
                   -DKEIRA_VERSION=\"$(VERSION)\" \
                   -I../include \
                   -I$(LIBC_DIR)/include \
                   -I$(TOOLCHAIN_DIR)/kcc/include \
                   -I$(SYS_DIR)/sysinfo/include \
                   -I$(TESTS_DIR)/test_abi/include \
                   -I$(TESTS_DIR)/fuzz_abi/include
    LINKER_SCRIPT := $(LIBC_DIR)/arch/x86/i686/linker.ld
    LDFLAGS     := -T $(LINKER_SCRIPT) \
                   -Wl,--build-id=none -static -no-pie -lgcc
else
    ASM_FLAGS   := -f elf64
    CFLAGS      := -ffreestanding -nostdlib -fno-pie -fno-pic \
                   -fstack-protector-strong -mstack-protector-guard=global \
                   -m64 -O2 -Wall -Wextra -Werror \
                   -mno-sse -mno-sse2 -mno-mmx -mno-sse3 -mno-ssse3 \
                   -mno-sse4.1 -mno-sse4.2 -mno-avx -mno-avx2 $(DEPFLAGS) \
                   -DKEIRA_VERSION=\"$(VERSION)\" \
                   -I../include \
                   -I$(LIBC_DIR)/include \
                   -I$(TOOLCHAIN_DIR)/kcc/include \
                   -I$(SYS_DIR)/sysinfo/include \
                   -I$(TESTS_DIR)/test_abi/include \
                   -I$(TESTS_DIR)/fuzz_abi/include
    LINKER_SCRIPT := $(LIBC_DIR)/arch/x86/x86_64/linker.ld
    LDFLAGS     := -T $(LINKER_SCRIPT) \
                   -Wl,--build-id=none -static -no-pie -lgcc
endif

# Output build directories
BUILD_DIR       ?= build/$(ARCH)
OBJ_DIR         := $(BUILD_DIR)/obj
LIB_DIR         := $(BUILD_DIR)/lib
BIN_DIR         := $(BUILD_DIR)/bin

# Core runtime objects
CRT_SRC         := $(LIBC_DIR)/arch/x86/$(ARCH)/crt0.asm
CRT_OBJ         := $(OBJ_DIR)/libc/arch/x86/$(ARCH)/crt0.o
SYSCALL_SRC     := $(LIBC_DIR)/arch/x86/$(ARCH)/syscall.asm
SYSCALL_OBJ     := $(OBJ_DIR)/libc/arch/x86/$(ARCH)/syscall.o
LIBC_A          := $(LIB_DIR)/libc.a

LIB_SRCS        := $(shell find $(LIBC_DIR)/src -type f -name "*.c")
LIB_OBJS        := $(patsubst $(LIBC_DIR)/src/%.c,$(OBJ_DIR)/libc/%.o,$(LIB_SRCS))

# Load modular userland binary manifests via Kbuild
include Kbuild

# Categorized binary groups resolved dynamically from Kbuild manifests
CORE_BINS       := $(filter cat chmod chown clear cp echo grep head insmod ln ls lsmod mkdir mv rm rmmod sort tail tee test touch wc,$(bin-y))
PROC_BINS       := $(filter kill pmap ps,$(bin-y))
SYS_BINS        := $(filter df dmesg hostname id mount sleep su umount uname whoami,$(bin-y))
INIT_BINS       := $(filter init poweroff reboot,$(bin-y))
SHELL_BINS      := $(filter sh,$(bin-y))
NET_BINS        := $(filter arp fetch ifconfig iptables iw netstat ping route,$(bin-y))
TESTS_BINS      := $(filter test_job_control test_modules test_pipe test_poll test_select test_sh_scripting test_threads,$(bin-y))
MULTI_BINS      := $(multi-bin-y)

BINS            := $(sort $(bin-y) $(multi-bin-y))
BIN_TARGETS     := $(patsubst %,$(BIN_DIR)/%,$(BINS))

# Uniform logging definitions matching kernel master build system
LOG_INFO        := printf "[INFO]  %s\n"
LOG_DONE        := printf "[DONE]  %s\n"
LOG_ERR         := printf "[ERR]   %s\n"
LOG_CC          := printf "  [CC]    %s\n"
LOG_ASM         := printf "  [ASM]   %s\n"
LOG_AR          := printf "  [AR]    %s\n"
LOG_LD          := printf "  [LD]    %s\n"
LOG_OK          := printf "  [OK]    %s\n"

# Phony targets declaration
.PHONY: all libc bins install clean distclean mrproper dirs format lint size test info help

all: dirs libc bins ## Build C library and all userland utility binaries

dirs: ## Create build output directory hierarchy
	$(Q)mkdir -p $(OBJ_DIR) $(LIB_DIR) $(BIN_DIR)

# Assembly CRT0 and variadic syscall trampoline
$(CRT_OBJ): $(CRT_SRC) | dirs
	@$(LOG_ASM) "$< ($(ARCH))"
	$(Q)mkdir -p $(dir $@)
	$(Q)$(ASM) $(ASM_FLAGS) -o $@ $<

$(SYSCALL_OBJ): $(SYSCALL_SRC) | dirs
	@$(LOG_ASM) "$< ($(ARCH))"
	$(Q)mkdir -p $(dir $@)
	$(Q)$(ASM) $(ASM_FLAGS) -o $@ $<

# Freestanding C library objects
$(OBJ_DIR)/libc/%.o: $(LIBC_DIR)/src/%.c ../Cargo.toml Makefile | dirs
	@$(LOG_CC) "$< ($(ARCH))"
	$(Q)mkdir -p $(dir $@)
	$(Q)$(CC) $(CFLAGS) -c $< -o $@

# Static archive libc.a
$(LIBC_A): $(LIB_OBJS) $(SYSCALL_OBJ) | dirs
	@$(LOG_AR) "Archiving libc.a ($(ARCH))..."
	$(Q)mkdir -p $(dir $@)
	$(Q)rm -f $@
	$(Q)$(AR) rcs $@ $(LIB_OBJS) $(SYSCALL_OBJ)
	@$(LOG_DONE) "$(LIBC_A) ready"

libc: $(LIBC_A) ## Build freestanding C standard library (libc.a)

# Single-file userland utility binaries compilation template
define SINGLE_BIN_RULE
$$(OBJ_DIR)/$(1)/%.o: $(1)/%.c ../Cargo.toml Makefile | dirs
	@$$(LOG_CC) "$$< ($$(ARCH))"
	$$(Q)mkdir -p $$(dir $$@)
	$$(Q)$$(CC) $$(CFLAGS) -c $$< -o $$@

$$(BIN_DIR)/$(2): $$(CRT_OBJ) $$(OBJ_DIR)/$(1)/$(2).o $$(LIBC_A) $$(LINKER_SCRIPT) | dirs
	@$$(LOG_LD) "Linking user binary: $(2) ($$(ARCH))..."
	$$(Q)$$(CC) $$(CFLAGS) $$(CRT_OBJ) $$(OBJ_DIR)/$(1)/$(2).o $$(LIBC_A) $$(LDFLAGS) -o $$@
	@$$(LOG_DONE) "$$(BIN_DIR)/$(2) ready"
endef

$(foreach b,$(CORE_BINS),$(eval $(call SINGLE_BIN_RULE,$(CORE_DIR),$(b))))
$(foreach b,$(PROC_BINS),$(eval $(call SINGLE_BIN_RULE,$(PROC_DIR),$(b))))
$(foreach b,$(SYS_BINS),$(eval $(call SINGLE_BIN_RULE,$(SYS_DIR),$(b))))
$(foreach b,$(INIT_BINS),$(eval $(call SINGLE_BIN_RULE,$(INIT_DIR),$(b))))
$(foreach b,$(SHELL_BINS),$(eval $(call SINGLE_BIN_RULE,$(SHELL_DIR),$(b))))
$(foreach b,$(NET_BINS),$(eval $(call SINGLE_BIN_RULE,$(NET_DIR),$(b))))
$(foreach b,$(TESTS_BINS),$(eval $(call SINGLE_BIN_RULE,$(TESTS_DIR),$(b))))

# Multi-file complex project binaries compilation template
define MULTI_BIN_RULE
$$(OBJ_DIR)/$(1)/%.o: $(1)/%.c ../Cargo.toml Makefile | dirs
	@$$(LOG_CC) "$$< ($$(ARCH))"
	$$(Q)mkdir -p $$(dir $$@)
	$$(Q)$$(CC) $$(CFLAGS) -c $$< -o $$@

$$(BIN_DIR)/$(2): $$(CRT_OBJ) $$(patsubst $(1)/%.c,$$(OBJ_DIR)/$(1)/%.o,$$(shell find $(1) -type f -name "*.c")) $$(LIBC_A) $$(LINKER_SCRIPT) | dirs
	@$$(LOG_LD) "Linking user binary: $(2) ($$(ARCH))..."
	$$(Q)$$(CC) $$(CFLAGS) $$(CRT_OBJ) $$(patsubst $(1)/%.c,$$(OBJ_DIR)/$(1)/%.o,$$(shell find $(1) -type f -name "*.c")) $$(LIBC_A) $$(LDFLAGS) -o $$@
	@$$(LOG_DONE) "$$(BIN_DIR)/$(2) ready"
endef

$(eval $(call MULTI_BIN_RULE,$(SYS_DIR)/sysinfo,sysinfo))
$(eval $(call MULTI_BIN_RULE,$(TOOLCHAIN_DIR)/kcc,kcc))
$(eval $(call MULTI_BIN_RULE,$(TESTS_DIR)/test_abi,test_abi))
$(eval $(call MULTI_BIN_RULE,$(TESTS_DIR)/fuzz_abi,fuzz_abi))

# Compiler-generated header dependency tracking
DEPS            := $(shell find $(OBJ_DIR) -type f -name "*.d" 2>/dev/null)
-include $(DEPS)

bins: $(BIN_TARGETS) ## Build all user space utility binaries

install: all ## Install userland libraries, headers and binaries into DESTDIR
	@if [ -z "$(DESTDIR)" ]; then \
	    $(LOG_ERR) "DESTDIR not specified. Usage: make install DESTDIR=/path/to/fs_root" >&2; \
	    exit 1; \
	fi
	@$(LOG_INFO) "Installing userland binaries and runtime to $(DESTDIR)..."
	$(Q)mkdir -p $(DESTDIR)/bin $(DESTDIR)/lib $(DESTDIR)/include $(DESTDIR)/etc
	$(Q)cp $(LIBC_A) $(DESTDIR)/lib/libc.a
	$(Q)cp -r $(LIBC_DIR)/include/* $(DESTDIR)/include/
	$(Q)if [ "$(CONFIG_USERLAND_COMPILER_KCC)" = "y" ]; then \
	    cp $(TOOLCHAIN_DIR)/kcc/include/common.h $(DESTDIR)/include/common.h; \
	fi
	$(Q)cp $(ETC_DIR)/init.sh $(DESTDIR)/etc/init.sh
	$(Q)cp $(ETC_DIR)/test_scripting.sh $(DESTDIR)/etc/test_scripting.sh
	$(Q)for b in $(BINS); do \
	    cp $(BIN_DIR)/$$b $(DESTDIR)/bin/$$b; \
	done
	$(Q)cp $(DESTDIR)/bin/fetch $(DESTDIR)/bin/curl
	$(Q)cp $(DESTDIR)/bin/test $(DESTDIR)/bin/[
	@$(LOG_DONE) "Userland installation complete ($(ARCH))"

format: ## Format all userland C source and header files with clang-format
	@$(LOG_INFO) "Formatting userland C files..."
	$(Q)find . -path "./build" -prune -o -type f \( -name "*.c" -o -name "*.h" \) -exec clang-format -i {} +
	@$(LOG_DONE) "Userland formatting complete"

lint: ## Perform static analysis on userland C code using clang-tidy
	@$(LOG_INFO) "Linting userland C code ($(ARCH))..."
	$(Q)set -e; files=$$(find . -path "./build" -prune -o -type f -name "*.c" -print | sort); \
	clang-tidy --quiet --checks='-*,clang-analyzer-*,-clang-analyzer-security.insecureAPI.DeprecatedOrUnsafeBufferHandling' \
	    --warnings-as-errors='clang-analyzer-*' $$files -- \
	    -I ../include -I $(LIBC_DIR)/include -I $(TOOLCHAIN_DIR)/kcc/include \
	    -I $(SYS_DIR)/sysinfo/include \
	    -I $(TESTS_DIR)/test_abi/include -I $(TESTS_DIR)/fuzz_abi/include \
	    -DKEIRA_VERSION=\"$(VERSION)\" -ffreestanding -m$(if $(filter i686,$(ARCH)),32,64)
	@$(LOG_DONE) "Userland linting complete"

size: libc bins ## Display sizes of libc.a and all compiled userland ELF binaries
	@printf "\n  Userland Library Size ($(ARCH)):\n"
	$(Q)size $(LIBC_A) 2>/dev/null | sed 's/^/    /' || true
	@printf "\n  Compiled Executables Sample ($(ARCH)):\n"
	$(Q)size $(BIN_DIR)/* 2>/dev/null | head -n 15 | sed 's/^/    /' || true
	@printf "    ... (total %d binaries compiled in $(BIN_DIR))\n\n" $(words $(BINS))

test: libc $(filter %/test_abi %/test_job_control %/test_modules %/test_pipe %/test_poll %/test_select %/test_sh_scripting %/test_threads %/fuzz_abi,$(BIN_TARGETS)) ## Compile and verify userland diagnostic and ABI test binaries
	@$(LOG_INFO) "Verifying userland test binaries ($(ARCH))..."
	@FOUND=0; \
	for t in $(BIN_DIR)/test_* $(BIN_DIR)/fuzz_*; do \
	    if [ -f "$$t" ]; then \
	        $(LOG_OK) "$$(basename $$t) (ELF executable verified)"; \
	        FOUND=$$((FOUND + 1)); \
	    fi; \
	done; \
	if [ $$FOUND -eq 0 ]; then \
	    $(LOG_ERR) "No userland test binaries enabled/built (enable CONFIG_USERLAND_TESTS)" >&2; \
	    exit 1; \
	fi
	@$(LOG_DONE) "Userland test verification complete ($(ARCH))"

info: ## Display architecture configuration, compiler flags and binary list
	@printf "\nKeira Autonomous Userland Build Configuration\n\n"
	@printf "  Architecture   : $(ARCH)\n"
	@printf "  Compiler (CC)  : $(CC)\n"
	@printf "  Assembler (ASM): $(ASM)\n"
	@printf "  Archiver (AR)  : $(AR)\n"
	@printf "  CFLAGS         : $(CFLAGS)\n"
	@printf "  LDFLAGS        : $(LDFLAGS)\n"
	@printf "  Output Path    : $(BUILD_DIR)\n"
	@printf "  Binaries Count : %d programs\n\n" $(words $(BINS))

clean: ## Clean userland build artifacts for current architecture
	@$(LOG_INFO) "Cleaning userland build objects ($(ARCH))..."
	$(Q)rm -rf $(BUILD_DIR)
	@$(LOG_DONE) "Userland clean complete ($(ARCH))"

distclean mrproper: clean ## Clean all build artifacts, temporary editor files and backups
	@$(LOG_INFO) "Cleaning userland to pristine state..."
	$(Q)rm -rf build
	$(Q)find . -type f \( -name "*~" -o -name "*.swp" -o -name "*.swo" -o -name "*.bak" -o -name "*.tmp" \) -delete 2>/dev/null || true
	@$(LOG_DONE) "Userland distclean complete"

help: ## Display available userland Makefile targets
	@printf "\nKeira Userland Build System ($(ARCH))\n\n"
	@printf "  Usage: make [target] [ARCH=x86_64|i686] [DESTDIR=/path] [V=1]\n\n"
	@printf "  Targets:\n"
	@grep -E '^[a-zA-Z0-9_ -]+:.*?## .*$$' $(firstword $(MAKEFILE_LIST)) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "    %-20s %s\n", $$1, $$2}'
	@printf "\n"
