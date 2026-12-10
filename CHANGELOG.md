# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Entries are generated from
Conventional Commit messages by release-plz; see docs/releasing.md.

## [Unreleased]

## [0.1.0] - 2026-12-10

### Added

- Per-key and global actuation for the Razer Huntsman V2 Analog, on Windows, macOS and Linux.
- Settings window, tray icon, start at login.
- Commands: `run`, `stop`, `install`, `uninstall`, `monitor`.
- Pauses while the keyboard's vendor software (Razer Synapse) is running.
- Settings are stored per keyboard.
- `probe` command for working out an unsupported keyboard's protocol.
- Linux: typing through uinput, start at login, a .deb package, and keyboard access without root.
