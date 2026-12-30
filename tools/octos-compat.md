# Octos for older Linux servers

This optional package is for internal Octoscode builds. It is independent of the Copilot
cache. The normal release matrix and the publisher's downloads stay unchanged. On glibc
2.35–2.37 the client can supply a missing Octos server over SSH. With no matching local
archive it keeps the published package's glibc requirement. On glibc 2.38 and above it
uses the publisher's Octos 2.0.3. The compact runtime must never be an update target
for the full distribution, which can include more tools.

## Build and review

Use an isolated directory, Python 3.12 with pyelftools, Rust 1.100.0, cargo-zigbuild
0.25.1 and Zig 0.14.1. Set SRC to an empty directory, TARGET to the Cargo output
directory, OUT to an empty package directory, and OCTOS_REPO to a local checkout of
[Octos](https://github.com/octos-org/octos/tree/2bf49c1df1b751bf3816768f5e5d46540c7b7241).
Run from the Arcnix root.

```sh
set -eu
revision=2bf49c1df1b751bf3816768f5e5d46540c7b7241
git -C "$OCTOS_REPO" archive "$revision" | tar -xf - -C "$SRC"
rustup target add --toolchain 1.100.0 aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu
(
  cd "$SRC"
  export CARGO_TARGET_DIR="$TARGET" CARGO_PROFILE_RELEASE_STRIP=symbols
  export CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_DEBUG=0
  export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=64
  export RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$SRC=. --remap-path-prefix=$(dirname "$TARGET")=/build"
  for arch in x86_64 aarch64; do
    cargo +1.100.0 zigbuild --locked --release --target "$arch-unknown-linux-gnu.2.35" \
      -p octos-cli --no-default-features --features api -p octos-sandbox
  done
)
python3 tools/octos_compat.py "$SRC" "$TARGET" "$OUT" > candidate-pins.rs
rustfmt --edition 2024 candidate-pins.rs
diff -u crates/arcnix-core/src/software/octoscode_bundle_pins.rs candidate-pins.rs
```

The tool checks the CPU and required GLIBC symbols of both executables. It packages
them with model_catalog.json. Run the binaries on the target systems too. The expected
runtime output is exactly `octos 2.1.0` for this source archive. A checkout with Git
metadata can add a build suffix. Builds may differ with toolchain or build date.
Do not ship changed bytes under an existing pin. Review any different build separately.
Preserve previous installation records and keep a unique component/version/target tuple
for each reviewed package, including in recovery.

## Local packaging

For local development put the reviewed tarballs in `octos-compat/` beside the
executable. For a macOS candidate copy that directory into
`Arcnix.app/Contents/Resources/` before signing in the isolated packaging checkout.
Include the upstream LICENSE and the third-party notices. Follow the internal
candidate checks in [releasing.md](../docs/en/releasing.md). Verify the files from
the mounted image against the pins. No runtime binary is checked into this repository.

Exercise first install, version check, startup and removal on disposable Ubuntu 22.04
and 24.04 SSH accounts. Check a rejected modified transfer and verify that an existing
Octos is retained. Removing Octoscode must leave the shared Octos files alone.
