# Environnement de compilation complet, pour les machines où les outils
# (rustc + cible i686, nasm, ld, grub-mkrescue, xorriso) ne sont pas installés.
# Le Makefile l'utilise automatiquement : il suffit de lancer `make`.
#
# QEMU est inclus pour que `make test` fonctionne aussi dans le conteneur ;
# `make run` lance en revanche QEMU sur la machine hôte (fenêtre graphique).

FROM rust:1.85.1-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        binutils \
        grub-pc-bin \
        grub-common \
        make \
        nasm \
        qemu-system-x86 \
        xorriso \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add i686-unknown-linux-gnu

ENV KFS_LOCAL=1

WORKDIR /workspace
CMD ["make"]
