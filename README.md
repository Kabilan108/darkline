# Darkline

A free, native PDF reader built in Rust on [Rune](https://github.com/anomalyco/rune): fast rendering, tabs, text selection and search, OCR for scans and images, page editing, markup, forms and signatures. Everything it does is also a command (`darkline`), for scripts and agents. No AI features.

## Build

Rust comes from `rust-toolchain.toml`; use rustup's `cargo`. On Linux, linking needs `libxkbcommon-dev` (and X11 needs `libxkbcommon-x11-0` at run time).

```sh
cargo build --release
scripts/fetch-corpus.sh   # optional: test PDFs into corpus/
```

With [Nix](https://nixos.org) (flakes), `nix build` makes the app and the CLI, `nix build .#cli` the CLI alone, and `nix develop` opens a shell with the toolchain.

## Run

```sh
target/release/reader-desktop file.pdf other.pdf   # the app; READER_GPU=0 draws with CPU tiles
target/release/darkline info file.pdf --json      # the CLI; darkline --help lists every command
target/release/darkline sign file.pdf --cert signer.p12 --password-stdin -o signed.pdf
target/release/darkline verify signed.pdf --json  # checks signer trust against local system roots
nix run . -- file.pdf                             # the app, built by Nix
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
