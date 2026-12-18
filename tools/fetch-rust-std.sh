#!/bin/sh
# =============================================================================
#  fetch-rust-std.sh — Récupère la bibliothèque `core` de Rust pour i686
# =============================================================================
#
#  Usage : tools/fetch-rust-std.sh <sysroot> <cible>
#
#  Le kernel est en 32 bits mais le `rustc` des machines de l'école n'a que
#  les bibliothèques 64 bits, et ni rustup ni les droits root ne sont
#  disponibles. Ce script télécharge le paquet Fedora `rust-std-static` i686
#  correspondant EXACTEMENT à la version de `rustc`, et l'extrait dans
#  <sysroot> sans rien installer sur le système.
#
#  Ne fait rien si les bibliothèques sont déjà présentes.
# =============================================================================

set -eu

SYSROOT="$1"
TARGET="$2"
LIBDIR="$SYSROOT/lib/rustlib/$TARGET/lib"

if ls "$LIBDIR"/libcore-*.rlib >/dev/null 2>&1; then
    exit 0
fi

for tool in dnf curl rpm2cpio cpio; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "error: '$tool' is required to fetch the i686 Rust libraries" >&2
        echo "       (or install them with: rustup target add $TARGET)" >&2
        exit 1
    fi
done

VERSION=$(rustc --version | cut -d' ' -f2)
echo "Fetching rust-std-static-$VERSION (i686)..."

URL=$(dnf -q repoquery --arch=i686 --location "rust-std-static-$VERSION" | head -n 1)
if [ -z "$URL" ]; then
    echo "error: no i686 rust-std-static package found for rustc $VERSION" >&2
    exit 1
fi

# Le sysroot est ".../usr" : le paquet s'extrait dans son dossier parent.
ROOT=$(dirname "$SYSROOT")
mkdir -p "$ROOT"
curl -fsSL "$URL" -o "$ROOT/rust-std.rpm"
(cd "$ROOT" && rpm2cpio rust-std.rpm | cpio -idm --quiet)
rm -f "$ROOT/rust-std.rpm"

ls "$LIBDIR"/libcore-*.rlib >/dev/null 2>&1 || {
    echo "error: libcore not found after extraction in $LIBDIR" >&2
    exit 1
}
