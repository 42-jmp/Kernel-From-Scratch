# **************************************************************************** #
#                            KERNEL FROM SCRATCH                               #
# **************************************************************************** #
#
#  Chaîne de compilation :
#
#    src/arch/x86/boot.asm ──nasm──► boot.o ─────┐
#                                                 ├──ld + linker.ld──► kfs.elf
#    src/**/*.rs ──rustc──────────► libkernel.a ─┘                        │
#                                                          objcopy --strip-all
#                                                                         ▼
#                                     grub-mkrescue + iso/grub.cfg ◄── kfs.bin
#                                                │
#                                                ▼
#                                           build/kfs.iso  ──► QEMU
#
#  `make help` liste toutes les commandes.
#
#  La compilation est locale. Rust est installé via rustup si nécessaire ;
#  les autres outils (nasm, ld, grub-mkrescue, xorriso) doivent être installés.

.DEFAULT_GOAL := all
.DELETE_ON_ERROR:
MAKEFLAGS += --no-print-directory

# ── Projet ─────────────────────────────────────────────────────────────────── #

NAME        := kfs
SRC_DIR     := src
ARCH_DIR    := $(SRC_DIR)/arch/x86
ISO_SRC     := iso
TOOLS_DIR   := tools

# Ces variables changent pour la version de test (voir la règle `test`).
BUILD_DIR   ?= build
GRUB_CFG    ?= $(ISO_SRC)/grub.cfg
RUST_CFG    ?=

KERNEL_ELF  := $(BUILD_DIR)/$(NAME).elf
KERNEL_BIN  := $(BUILD_DIR)/$(NAME).bin
ISO         := $(BUILD_DIR)/$(NAME).iso
ISO_DIR     := $(BUILD_DIR)/iso
RUST_LIB    := $(BUILD_DIR)/libkernel.a
RUST_DEP    := $(BUILD_DIR)/libkernel.d
ASM_OBJ     := $(BUILD_DIR)/boot.o

LINKER_SCRIPT := $(ARCH_DIR)/linker.ld
ASM_SRC     := $(ARCH_DIR)/boot.asm
RUST_ROOT   := $(SRC_DIR)/lib.rs

# Taille maximale imposée par le sujet pour l'image.
MAX_ISO_SIZE := 10485760

# ── Outils ─────────────────────────────────────────────────────────────────── #

RUSTC       := rustc
RUSTDOC     := rustdoc
NASM        := nasm
LD          := ld
OBJCOPY     := objcopy
QEMU        := qemu-system-i386
GDB         := gdb
GRUB_MKRESCUE := $(shell command -v grub2-mkrescue 2>/dev/null || command -v grub-mkrescue 2>/dev/null)

# ── Toolchain Rust 32 bits ─────────────────────────────────────────────────── #
#
# Si `rustc` a déjà la bibliothèque `core` pour i686 (rustup), on
# l'utilise. Sinon, la cible `toolchain` installe rustup si nécessaire, puis
# ajoute la cible i686.

TARGET      := i686-unknown-linux-gnu
TOOLCHAIN   := $(CURDIR)/.toolchain
CARGO_HOME  ?= $(HOME)/.cargo
# `minimal` omet rust-docs tout en gardant rustdoc (composant rustc).
RUSTUP_PROFILE ?= minimal
export CARGO_HOME
export PATH  := $(CARGO_HOME)/bin:$(PATH)
RUSTUP      := $(shell command -v rustup 2>/dev/null || printf '%s\n' "$(CARGO_HOME)/bin/rustup")
# Expansions récursives : prises en compte après une installation par `toolchain`.
RUSTC_SYSROOT = $(shell $(RUSTC) --print sysroot 2>/dev/null)
HAS_TARGET  = $(wildcard $(RUSTC_SYSROOT)/lib/rustlib/$(TARGET)/lib/libcore-*.rlib)
SYSROOT     ?= $(if $(HAS_TARGET),$(RUSTC_SYSROOT),$(TOOLCHAIN)/usr)

# ── Options de compilation ─────────────────────────────────────────────────── #
#
# Équivalents Rust des options C demandées par le sujet :
#   -nostdlib / -nodefaultlibs  →  #![no_std] + édition des liens avec -nostdlib
#   -fno-builtin                →  nos propres memcpy/memset (src/klib/mem.rs)
#   -fno-exceptions             →  -C panic=abort (pas de déroulement de pile)
#   -fno-rtti                   →  rien à faire : Rust n'a pas de RTTI
#   -fno-stack-protector        →  rien à faire : rustc n'en ajoute pas

# Récursif lui aussi pour utiliser le sysroot détecté après `toolchain`.
RUSTFLAGS   = --target $(TARGET)                  \
               --sysroot $(SYSROOT)               \
               --edition=2024                     \
               --crate-type staticlib             \
               --crate-name kernel                \
               -C panic=abort                     \
               -C opt-level=2                     \
               -C relocation-model=static         \
               -C no-redzone=yes                  \
               -C force-frame-pointers=yes        \
               -C overflow-checks=yes             \
               -C debug-assertions=yes            \
               -C debuginfo=2                     \
               --check-cfg 'cfg(kernel_test)'     \
               $(RUST_CFG)

ASMFLAGS    := -f elf32 -g -F dwarf
LDFLAGS     := -m elf_i386 -nostdlib --gc-sections -T $(LINKER_SCRIPT)
GRUBFLAGS   := --compress=xz --fonts= --locales= --themes=

QEMUFLAGS   := -machine accel=kvm:tcg -m 128M -serial stdio
TEST_QEMUFLAGS := -machine accel=kvm:tcg -m 128M -serial stdio -display none \
                  -no-reboot -device isa-debug-exit,iobase=0xf4,iosize=0x04
# Code de sortie de QEMU quand les tests réussissent : (0x10 << 1) | 1.
TEST_SUCCESS := 33
TEST_TIMEOUT := 60

# ── Affichage ──────────────────────────────────────────────────────────────── #

RESET       := \033[0m
BOLD        := \033[1m
CYAN        := \033[36m
GREEN       := \033[32m
RED         := \033[31m

log         = printf "$(CYAN)$(BOLD)%-8s$(RESET) %s\n" "$(1)" "$(2)"
log_ok      = printf "$(GREEN)$(BOLD)%-8s$(RESET) %s\n" "OK" "$(1)"
log_error   = printf "$(RED)$(BOLD)%-8s$(RESET) %s\n" "ERROR" "$(1)" >&2

.PHONY: all iso check test doc run run-term debug gdb clean fclean clean-rustup \
        re help toolchain

# ══════════════════════════════════════════════════════════════════════════════ #
# ── Compilation locale ─────────────────────────────────────────────────────── #

all: $(ISO)
	@$(call log_ok,$(ISO) ($$(du -h $(ISO) | cut -f1)) — run it with: make run)

iso: all

toolchain:
	@if ! ls "$(SYSROOT)/lib/rustlib/$(TARGET)/lib"/libcore-*.rlib >/dev/null 2>&1; then \
		if [ ! -x "$(RUSTUP)" ]; then \
			$(call log,RUSTUP,installing rustup); \
			if command -v curl >/dev/null 2>&1; then \
				curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile "$(RUSTUP_PROFILE)" || exit 1; \
			elif command -v wget >/dev/null 2>&1; then \
				wget -qO- https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile "$(RUSTUP_PROFILE)" || exit 1; \
			else \
				$(call log_error,curl or wget is required to install rustup); \
				exit 1; \
			fi; \
		fi; \
		$(call log,RUSTUP,adding $(TARGET)); \
		"$(RUSTUP)" target add "$(TARGET)"; \
	fi

$(BUILD_DIR):
	@mkdir -p $@

$(ASM_OBJ): $(ASM_SRC) | $(BUILD_DIR)
	@$(call log,ASM,$<)
	@$(NASM) $(ASMFLAGS) $< -o $@

# rustc écrit dans libkernel.d la liste des fichiers .rs utilisés : make sait
# ainsi quoi recompiler quand un fichier change.
$(RUST_LIB): $(RUST_ROOT) | $(BUILD_DIR) toolchain
	@$(call log,RUST,$(RUST_ROOT)$(if $(RUST_CFG), [$(RUST_CFG)]))
	@$(RUSTC) $(RUSTFLAGS) --emit=link=$@,dep-info=$(RUST_DEP) $<
	@sed -i 's|^libkernel.a:|$@:|' $(RUST_DEP)

-include $(RUST_DEP)

$(KERNEL_ELF): $(ASM_OBJ) $(RUST_LIB) $(LINKER_SCRIPT)
	@$(call log,LINK,$@)
	@$(LD) $(LDFLAGS) $(ASM_OBJ) $(RUST_LIB) -o $@

# kfs.elf garde les symboles (pour GDB) ; kfs.bin, sans, va dans l'ISO.
$(KERNEL_BIN): $(KERNEL_ELF)
	@$(call log,STRIP,$@)
	@$(OBJCOPY) --strip-all $< $@

$(ISO): $(KERNEL_BIN) $(GRUB_CFG)
	@$(call log,ISO,$@)
	@mkdir -p $(ISO_DIR)/boot/grub
	@cp $(KERNEL_BIN) $(ISO_DIR)/boot/$(NAME).bin
	@cp $(GRUB_CFG) $(ISO_DIR)/boot/grub/grub.cfg
	@$(GRUB_MKRESCUE) $(GRUBFLAGS) -o $@ $(ISO_DIR) > $(BUILD_DIR)/grub.log 2>&1 || { \
		cat $(BUILD_DIR)/grub.log >&2; exit 1; }
	@size=$$(stat -c %s $@); if [ $$size -gt $(MAX_ISO_SIZE) ]; then \
		$(call log_error,image too big: $$size bytes > 10 MB); rm -f $@; exit 1; fi

# Vérifie le code sans produire de binaire (rapide), versions normale et test.
check: | $(BUILD_DIR) toolchain
	@$(call log,CHECK,kernel)
	@$(RUSTC) $(RUSTFLAGS) --emit=metadata -o $(BUILD_DIR)/check.rmeta $(RUST_ROOT)
	@$(call log,CHECK,kernel [--cfg kernel_test])
	@$(RUSTC) $(RUSTFLAGS) --cfg kernel_test --emit=metadata -o $(BUILD_DIR)/check.rmeta $(RUST_ROOT)
	@$(call log_ok,no errors)

# Compile une version spéciale du kernel qui exécute les tests puis quitte
# QEMU ; le code de sortie dit si tout est passé.
test:
	@$(MAKE) BUILD_DIR=$(BUILD_DIR)/test GRUB_CFG=$(ISO_SRC)/grub-test.cfg \
		RUST_CFG="--cfg kernel_test" $(BUILD_DIR)/test/$(NAME).iso
	@$(call log,TEST,booting the test kernel in QEMU)
	@timeout $(TEST_TIMEOUT) $(QEMU) $(TEST_QEMUFLAGS) -cdrom $(BUILD_DIR)/test/$(NAME).iso; \
	status=$$?; \
	if [ $$status -eq $(TEST_SUCCESS) ]; then $(call log_ok,all tests passed); \
	elif [ $$status -eq 124 ]; then $(call log_error,timeout after $(TEST_TIMEOUT)s); exit 1; \
	else $(call log_error,tests failed (QEMU exit code $$status)); exit 1; fi

# Documentation HTML générée depuis les commentaires `///` et `//!`.
doc: | $(BUILD_DIR) toolchain
	@$(call log,DOC,$(BUILD_DIR)/doc/kernel/index.html)
	@$(RUSTDOC) --target $(TARGET) --sysroot $(SYSROOT) --edition=2024 \
		--crate-type staticlib --crate-name kernel --document-private-items \
		--check-cfg 'cfg(kernel_test)' -o $(BUILD_DIR)/doc $(RUST_ROOT)
	@$(call log_ok,open $(BUILD_DIR)/doc/kernel/index.html in a browser)

# ══════════════════════════════════════════════════════════════════════════════ #

# ── Exécution ──────────────────────────────────────────────────────────────── #

# Lance le kernel ; les logs du port série s'affichent dans ce terminal.
run: all
	@$(call log,QEMU,$(ISO) — serial output below, close the window to quit)
	@$(QEMU) $(QEMUFLAGS) -cdrom $(ISO)

# Même chose, mais l'écran VGA s'affiche dans le terminal (utile en SSH).
# Quitter : Échap puis 2, puis taper `quit` (moniteur QEMU).
run-term: all
	@$(QEMU) -machine accel=kvm:tcg -m 128M -display curses -cdrom $(ISO)

# Démarre QEMU en pause, en attente de GDB (lancer `make gdb` à côté).
debug: all
	@$(call log,DEBUG,QEMU waits for GDB on :1234 — run 'make gdb' in another terminal)
	@$(QEMU) $(QEMUFLAGS) -no-reboot -no-shutdown -s -S -cdrom $(ISO)

gdb:
	@$(GDB) -q -x $(TOOLS_DIR)/gdbinit $(KERNEL_ELF)

# ── Nettoyage ──────────────────────────────────────────────────────────────── #

# `clean` garde l'image rendue (build/kfs.iso, versionnée), `fclean` non.
clean:
	@$(call log,CLEAN,build files)
	@find $(BUILD_DIR) -mindepth 1 -not -name '$(NAME).iso' -delete 2>/dev/null || true
	@rm -rf $(BUILD_DIR)/test $(BUILD_DIR)/iso $(BUILD_DIR)/doc

fclean:
	@$(call log,CLEAN,build directory and local toolchain)
	@rm -rf $(BUILD_DIR) $(TOOLCHAIN)

# Désinstalle rustup et toutes ses toolchains sans supprimer tout CARGO_HOME.
clean-rustup:
	@if [ -x "$(RUSTUP)" ]; then \
		$(call log,RUSTUP,uninstalling rustup and all toolchains); \
		"$(RUSTUP)" self uninstall -y; \
	else \
		$(call log,RUSTUP,rustup not found — nothing to do); \
	fi

re: fclean
	@$(MAKE) all

# ── Aide ───────────────────────────────────────────────────────────────────── #

help:
	@printf "\n$(BOLD)KFS — available commands$(RESET)\n\n"
	@printf "  $(CYAN)%-18s$(RESET) %s\n" \
		"make"          "Build the kernel and the bootable image build/kfs.iso" \
		"make run"      "Boot the kernel in QEMU (serial logs in this terminal)" \
		"make run-term" "Boot the kernel with the screen drawn in the terminal" \
		"make test"     "Run the in-kernel test suite in a headless QEMU" \
		"make check"    "Type-check the code quickly, without building" \
		"make doc"      "Generate the HTML documentation in build/doc" \
		"make debug"    "Start QEMU paused, waiting for GDB" \
		"make gdb"      "Attach GDB to 'make debug' (breaks on kernel_entry)" \
		"make clean"        "Remove build files (keeps build/kfs.iso)" \
		"make fclean"       "Remove everything that was generated" \
		"make clean-rustup" "Uninstall rustup and ALL its toolchains" \
		"make re"           "Rebuild everything from scratch"
