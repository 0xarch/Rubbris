# Rubbris

Lutris rewritten in Rust.

## Features

Now supports:
- Launch games
- Manage games
- Install game with Wine
- Install game with Lutris script
- Import games from Lutris/Steam

Native games, Wine games, Console games are all supported. Support for Console games is through built-in plugins and you have to manually enable these plugins.

## Get Rubbris

We provide pre-built packages for Archlinux, Debian(13), Ubuntu(24.04,26.04,26.10) and Fedora.

### From Packages

Rubbris ship pre-built packages in [releases](https://github.com/0xarch/Rubbris/releases), you can also find mainline packages in GitHub Actions.

### Compile from Source

Clone this repository, and run `cargo build-arch` (or `-debian` `-ubuntu` `-fedora`) to automatically generate packages.

Run `cargo run --offline` for a previewing use.

## License

This project is licensed under GPL-3.0.
