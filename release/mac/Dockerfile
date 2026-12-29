# Builds the library for Macs on Linux, so nobody has to wait for a Mac. Made
# only for releases:
#   docker build -t offangle-mac release/mac
#   docker run --rm -v "$PWD:/game:ro" -v "$PWD/out:/out" offangle-mac
# Then /out has the library for both kinds of Macs, and `fingerprint`, which
# tells on a Mac whether it has the same rules as the others.
#
# Rust and Zig are fixed by their checksums, so newer versions only come in on
# purpose: change them here and in requirements.txt.
FROM rust:1.101.0-slim-bookworm@sha256:caa025454039d15b7ee1b7b546feda744fd691614fb9a9299c92b33459e0d7de

# Zig brings what is needed to link for macOS.
COPY requirements.txt /tmp/
RUN apt-get update \
    && apt-get install -y --no-install-recommends python3-pip \
    && rm -rf /var/lib/apt/lists/* \
    && pip install --no-cache-dir --break-system-packages --only-binary :all: --require-hashes -r /tmp/requirements.txt \
    && rustup target add aarch64-apple-darwin x86_64-apple-darwin

ENV MACOSX_DEPLOYMENT_TARGET=11.0 CARGO_TARGET_DIR=/target
# Zig keeps code that nothing uses, unless Rust leaves it out before. Without
# this the library is almost four times as big.
ENV CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_STRIP=symbols
WORKDIR /game
# One kind of Mac after the other, as both at once need more than 6 GB. The last
# round only joins them.
CMD ["bash", "-euc", "\
    for target in aarch64 x86_64 universal2; do \
        cargo zigbuild --release --locked --target $target-apple-darwin -p bridge; \
        cargo zigbuild --release --locked --target $target-apple-darwin -p net --example fingerprint; \
    done; \
    cd /target/universal2-apple-darwin/release; \
    cp libbridge.dylib examples/fingerprint /out/"]
