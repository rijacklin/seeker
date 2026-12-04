# Development

How to build, check and cross-build Seeker. Development happens in WSL2 on the Windows desktop; the
binaries run natively on each OS ([`m1-inputs.md`](m1-inputs.md), section 2).

## Toolchain

The Rust version is pinned in [`rust-toolchain.toml`](../rust-toolchain.toml). `rustup` installs it
automatically, or run `rustup toolchain install`.

Nothing else is needed for a Linux build: no `protoc`, no CMake.

## Everyday commands

```bash
cargo test --workspace
```

```bash
cargo run --package seeker
```

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
```

```bash
scripts/check-architecture.sh
```

`cargo run` prints the version and calls into each native-code library (TLS crypto, SQLite, zstd).
If it prints all lines, the build works on that machine.

## Architecture checks

[`scripts/check-architecture.sh`](../scripts/check-architecture.sh) enforces the rules from ADR-0003
that the compiler can't:

- **`seeker-core` stays pure.** No dependency on async runtimes, networking, TLS, SQLite, GPU or
  protocol crates, and no `std::fs`, `std::net`, `std::process`, `std::thread`, `std::env`,
  `SystemTime::now` or `Instant::now`. Code that needs the time takes it as an argument.
- **`coordinator` and `worker` never import each other.**

CI runs it on every pull request.

## Protocol files

- The `.proto` files live in
  [`crates/seeker-protocol/proto/`](../crates/seeker-protocol/proto/).
- They're compiled at build time by `protox`, a protobuf compiler written in Rust.
- To add a file, list it in `PROTOS` in
  [`crates/seeker-protocol/build.rs`](../crates/seeker-protocol/build.rs).

## TLS crypto library

rustls uses **aws-lc-rs**, not ring:

- rustls has deprecated its ring provider because it has no post-quantum key exchange.
- aws-lc-rs gives post-quantum key exchange by default (`prefer-post-quantum`).
- It also leaves a FIPS-validated build available for later.

Swapping it again only touches the TLS module (ADR-0016).

## Builds for each OS

| Target | How | Checked in CI |
|---|---|---|
| Linux x86_64 | `cargo build` | Yes |
| Windows x86_64 (`x86_64-pc-windows-msvc`) | Cross-build from WSL with `cargo-xwin` (below), or build on Windows | Yes, native Windows build |
| macOS Intel (`x86_64-apple-darwin`) | Build on the Mac. Cross-building from Linux isn't supported (Apple SDK licensing). | Yes, `macos-15-intel` runner |

CI builds, tests and runs the binary on all three: [`.github/workflows/ci.yml`](../.github/workflows/ci.yml).

### Windows cross-build from WSL

> **Not yet verified locally.** CI checks Windows with a native build in the meantime.

`cargo-xwin` downloads the Microsoft C runtime and Windows SDK on first use, which means accepting
Microsoft's license. The C code (SQLite, zstd, aws-lc) needs clang and lld.

```bash
sudo apt install clang lld llvm
```

```bash
cargo install --locked cargo-xwin
```

```bash
rustup target add x86_64-pc-windows-msvc
```

```bash
cargo xwin build --release --target x86_64-pc-windows-msvc
```

WSL can run Windows programs directly, so you can check the result from WSL:

```bash
target/x86_64-pc-windows-msvc/release/seeker.exe
```
