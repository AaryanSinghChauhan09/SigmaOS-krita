# SigmaOS-krita

> Krita graphics editor integration for SigmaOS

Integration layer for Krita: resource discovery (brushes, gradients,
templates), launch/status helpers, and version reporting.

## Details

- **Kind:** binary + library (`SigmaOS-krita`)
- **Language:** Rust
- **Maturity:** implemented — see `COMPONENT.toml`
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Usage

```sh
sigmaos-krita <launch|status|version|resources>
sigmaos-krita --help
```

## See Also

- [SigmaOS-inkscape](https://github.com/AaryanSinghChauhan09/SigmaOS-inkscape)
- [SigmaOS-creative-tools-complete](https://github.com/AaryanSinghChauhan09/SigmaOS-creative-tools-complete)
