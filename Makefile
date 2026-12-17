
# **************************************************************************** #
#                            KERNEL FROM SCRATCH                               #
# **************************************************************************** #

.DEFAULT_GOAL := all
.DELETE_ON_ERROR:

# ── Project ────────────────────────────────────────────────────────────────── #

NAME        := kfs
SRC_DIR     := src
BUILD_DIR   := build
ISO_DIR     := $(BUILD_DIR)/iso

KERNEL      := $(BUILD_DIR)/$(NAME).bin
ISO         := $(BUILD_DIR)/$(NAME).iso

# ── Tools ──────────────────────────────────────────────────────────────────── #

RUSTC       := rustc
NASM        := nasm
LD          := ld
QEMU        := qemu-system-i386
DOCKER      ?= docker
DOCKER_IMAGE ?= kfs-build
DOCKER_USER_FLAGS ?= $(if $(findstring podman,$(shell $(DOCKER) --version 2>/dev/null)),--userns=keep-id,--user $(shell id -u):$(shell id -g))
DOCKER_MOUNT_FLAGS ?=

GRUB        := $(shell command -v grub2-mkrescue 2>/dev/null || \
                       command -v grub-mkrescue 2>/dev/null)

# ── Rust toolchain ─────────────────────────────────────────────────────────── #

TARGET      := i686-unknown-linux-gnu
TOOLCHAIN   := $(CURDIR)/.toolchain
VERSION     := $(shell $(RUSTC) --version 2>/dev/null | cut -d' ' -f2)
SYSROOT     ?= $(TOOLCHAIN)/usr
STAMP       ?= $(TOOLCHAIN)/.ready-$(VERSION)

# ── Flags ──────────────────────────────────────────────────────────────────── #

RUSTFLAGS   := --target $(TARGET)             \
               --sysroot $(SYSROOT)           \
               --edition=2024                 \
               --crate-type staticlib         \
               -C panic=abort                 \
               -C opt-level=2                 \
               -C relocation-model=static     \
               -C overflow-checks=no          \
               -C no-redzone=yes

ASMFLAGS    := -f elf32
LDFLAGS     := -m elf_i386 -nostdlib --gc-sections --strip-all -T linker.ld
GRUBFLAGS   := --compress=xz --fonts= --locales= --themes=
QEMUFLAGS   := -machine accel=kvm:tcg -m 128M

# ── Sources ────────────────────────────────────────────────────────────────── #

RUST_SRC    := $(shell find $(SRC_DIR) -name '*.rs')
ASM_SRC     := $(SRC_DIR)/boot.asm

RUST_LIB    := $(BUILD_DIR)/libkernel.a
ASM_OBJ     := $(BUILD_DIR)/boot.o

# ── Terminal ───────────────────────────────────────────────────────────────── #

RESET       := \033[0m
BOLD        := \033[1m
DIM         := \033[2m
CYAN        := \033[36m
GREEN       := \033[32m
RED         := \033[31m

define log
	printf "$(CYAN)$(BOLD)%-8s$(RESET) %s\n" "$(1)" "$(2)"
endef

define log_success
	printf "$(GREEN)$(BOLD)%-8s$(RESET) %s\n" "OK" "$(1)"
endef

define log_error
	printf "$(RED)$(BOLD)%-8s$(RESET) %s\n" "ERROR" "$(1)" >&2
endef

# ── Main targets ───────────────────────────────────────────────────────────── #

.PHONY: all banner check setup run clean fclean re help _image

ifeq ($(KFS_LOCAL),1)

all: banner check $(ISO)
	@printf "\n"
	@$(call log_success,Build successful — $(ISO))
	@printf "$(DIM)Run with: make run$(RESET)\n\n"

banner:
	@printf "\n$(BOLD)KFS — Kernel From Scratch$(RESET)\n"
	@printf "$(DIM)Rust / Assembly · x86 32-bit$(RESET)\n\n"

# ── Environment ────────────────────────────────────────────────────────────── #

check:
	@$(call log,CHECK,Checking build environment)
	@for cmd in $(RUSTC) $(NASM) $(LD) xorriso; do \
		if ! command -v $$cmd >/dev/null 2>&1; then \
			$(call log_error,Missing tool: $$cmd); \
			exit 1; \
		fi; \
	done
	@test -n "$(GRUB)" || { \
		$(call log_error,GRUB not found); \
		exit 1; \
	}

# ── Toolchain setup ────────────────────────────────────────────────────────── #

setup: $(STAMP)
	@$(call log_success,Rust toolchain ready)

$(STAMP): | check
	@$(call log,SETUP,Preparing Rust toolchain)
	@mkdir -p "$(TOOLCHAIN)"
	@set -e; \
	if ! find "$(SYSROOT)/lib/rustlib/$(TARGET)/lib" \
		-name 'libcore-*.rlib' 2>/dev/null | grep -q .; then \
		for cmd in dnf curl rpm2cpio cpio; do \
			command -v $$cmd >/dev/null 2>&1 || { \
				$(call log_error,Missing tool: $$cmd); \
				exit 1; \
			}; \
		done; \
		$(call log,FETCH,Rust $(VERSION) — i686 libraries); \
		url=$$(dnf -q repoquery --arch=i686 --location \
			"rust-std-static-$(VERSION)" | head -n 1); \
		test -n "$$url" || { \
			$(call log_error,No compatible Rust package found); \
			exit 1; \
		}; \
		curl -fsSL "$$url" -o "$(TOOLCHAIN)/rust.rpm"; \
		cd "$(TOOLCHAIN)"; \
		rpm2cpio rust.rpm | cpio -idm --quiet; \
		rm -f rust.rpm; \
	fi
	@touch "$@"

# ── Compilation ────────────────────────────────────────────────────────────── #

$(BUILD_DIR):
	@mkdir -p $@

$(ASM_OBJ): $(ASM_SRC) | $(BUILD_DIR) check
	@$(call log,ASM,$<)
	@$(NASM) $(ASMFLAGS) $< -o $@

$(RUST_LIB): $(RUST_SRC) $(STAMP) | $(BUILD_DIR)
	@$(call log,RUST,$(SRC_DIR)/main.rs)
	@$(RUSTC) $(RUSTFLAGS) $(SRC_DIR)/main.rs -o $@

# ── Linking ────────────────────────────────────────────────────────────────── #

$(KERNEL): $(ASM_OBJ) $(RUST_LIB) linker.ld
	@$(call log,LINK,$@)
	@$(LD) $(LDFLAGS) $(ASM_OBJ) $(RUST_LIB) -o $@

# ── Bootable image ─────────────────────────────────────────────────────────── #

$(ISO): $(KERNEL) grub/grub.cfg
	@$(call log,ISO,$@)
	@mkdir -p $(ISO_DIR)/boot/grub
	@cp $(KERNEL) $(ISO_DIR)/boot/
	@cp grub/grub.cfg $(ISO_DIR)/boot/grub/
	@$(GRUB) $(GRUBFLAGS) -o $@ $(ISO_DIR) > $(BUILD_DIR)/grub.log 2>&1 || { \
		cat $(BUILD_DIR)/grub.log >&2; \
		exit 1; \
	}

else

_image:
	@$(DOCKER) build -t $(DOCKER_IMAGE) .

setup: _image

all: _image
	@$(DOCKER) run --rm $(DOCKER_USER_FLAGS) \
		-v "$(CURDIR):/workspace$(DOCKER_MOUNT_FLAGS)" \
		$(DOCKER_IMAGE) make all

check: _image
	@$(DOCKER) run --rm $(DOCKER_USER_FLAGS) \
		-v "$(CURDIR):/workspace$(DOCKER_MOUNT_FLAGS)" \
		$(DOCKER_IMAGE) cargo check --target $(TARGET)

endif

# ── Virtualization ─────────────────────────────────────────────────────────── #

run: all
	@command -v $(QEMU) >/dev/null 2>&1 || { \
		$(call log_error,QEMU not found); \
		exit 1; \
	}
	@$(call log,QEMU,Starting kernel — KVM preferred / TCG fallback)
	@$(QEMU) $(QEMUFLAGS) -cdrom $(ISO)

# ── Cleaning ───────────────────────────────────────────────────────────────── #

clean:
	@$(call log,CLEAN,Removing build files)
	@rm -rf $(BUILD_DIR)

fclean: clean
	@$(call log,CLEAN,Removing local toolchain)
	@rm -rf $(TOOLCHAIN)

re: clean
	@$(MAKE) --no-print-directory all

# ── Help ───────────────────────────────────────────────────────────────────── #

help:
	@printf "\n$(BOLD)KFS — Available commands$(RESET)\n\n"
	@printf "  $(CYAN)%-18s$(RESET) %s\n" \
		"make"        "Build the bootable kernel" \
		"make check"  "Check Rust code" \
		"make setup"  "Prepare the build environment" \
		"make run"    "Start the kernel with QEMU / KVM" \
		"make clean"  "Remove build files" \
		"make fclean" "Remove build files and toolchain" \
		"make re"     "Rebuild the kernel" \
		"make help"   "Display available commands"
	@printf "\n"
