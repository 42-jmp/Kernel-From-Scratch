FROM rust:1.85.1-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        binutils \
        grub-pc-bin \
        make \
        nasm \
        xorriso \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add i686-unknown-linux-gnu \
    && ln -s "$(rustc --print sysroot)" /opt/kfs-rust-sysroot \
    && touch /opt/kfs-rust-ready

ENV SYSROOT=/opt/kfs-rust-sysroot \
    STAMP=/opt/kfs-rust-ready \
    KFS_LOCAL=1

WORKDIR /workspace
CMD ["make"]
