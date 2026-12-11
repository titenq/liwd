# Contributing to LiWD

Thank you for your interest in LiWD. This guide explains how the project is
organized, how to set up a development environment, and what to validate
before opening a pull request.

## Architecture and project layout

LiWD is a Windows 11 desktop application that runs a full Ubuntu desktop
inside a Tauri window. The frontend renders the setup screens and the
embedded desktop viewer. The Rust backend handles WSL detection and
installation, rootfs import, user creation, desktop start and stop, and the
local proxy that connects the viewer to GNOME Remote Desktop.

- `src`: React and TypeScript frontend, including the setup screens,
  internationalization, and the IronRDP desktop viewer.
- `src-tauri`: Tauri 2 and Rust backend. Pure decision logic lives in
  modules such as `wsl_detect.rs` and `setup.rs` so it can be unit tested
  without a real Windows or WSL installation.
- `scripts/build-rootfs-gnome26-docker.sh`: builds the custom Ubuntu 26.04
  rootfs with Docker on the Linux development machine.
- `scripts/windows/install-wsl2.ps1`: installs WSL 2 on Windows when it is
  missing.
- `assets/branding`: logo, hero, OpenGraph image, and favicon sources.
- `dist`: built rootfs output. The rootfs is large and is not committed.

The desktop stack is GNOME Shell running headless on Wayland, exposed by
GNOME Remote Desktop over RDP on port 3389. The embedded IronRDP viewer
speaks WebSocket, so the Rust backend runs a local RDCleanPath proxy that
binds to loopback on an ephemeral port and requires a per-session token.

## Development setup

Development currently happens on Linux, with real WSL and installer testing
on Windows 11. The setup UI and automated tests run on Linux. WSL actions
themselves only work on Windows.

You need:

- Node.js and npm.
- The Rust toolchain.
- Docker, to build the rootfs.
- Tauri 2 system dependencies for your platform. On Windows this includes
  Microsoft C++ Build Tools and WebView2.

Install the frontend dependencies from the project root:

```bash
npm install
```

Run the app in development mode:

```bash
npm run tauri dev
```

Build the custom Ubuntu rootfs on the Linux development machine:

```bash
./scripts/build-rootfs-gnome26-docker.sh
```

The output is `dist/liwd-rootfs-gnome.tar.gz`. The rootfs and
`scripts/windows/install-wsl2.ps1` ship as Tauri bundle resources, so keep
`bundle.resources` in `src-tauri/tauri.conf.json` in sync with the paths
the Rust code looks up.

## Validation before a pull request

Tests are mandatory. No phase or feature is complete without automated
tests where possible, a recorded manual test where real Windows or WSL is
required, and zero compiler warnings.

Run the frontend and backend suites from the project root:

```bash
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

Development happens on Linux while the target is Windows 11, so check
platform-specific Rust code carefully. Imports, helpers, constants, and
types used only on Windows must be gated with
`#[cfg(target_os = "windows")]` or
`#[cfg_attr(not(target_os = "windows"), allow(dead_code))]`, as appropriate.
Apply the same rule in reverse for Linux-only code. Tests passing with
warnings count as unfinished work.

Behavior that needs real Windows, WSL, UAC, a reboot, or the installer
must be tested manually on Windows 11 and recorded in the pull request.
That includes WSL detection and installation, rootfs import, user
creation, the live IronRDP connection, desktop start and stop, window-close
termination, uninstall, and the clean-install lifecycle. Results from a
local container are useful, but they are not proof of WSL behavior.

## Code and UI conventions

- Write all project code, comments, scripts, UI text, and documentation in
  English. The only exception is `IMPLEMENTATION_PLAN.md`, which stays in
  Portuguese.
- The product name is LiWD: capital `L`, lowercase `i`, capital `W`,
  capital `D`. Folder and package names may stay lowercase.
- Never use an em dash anywhere in the app. The window title is exactly
  `LiWD | Linux in Windows Desktop`.
- Use the operating system title bar. Do not create a custom title bar
  inside the app.
- The app window opens maximized and the layout must stay responsive.
- Confirm Password belongs only to registration. The sign-in screen asks
  for username and password, with the username prefilled from local
  storage.
- Uninstall stays inside Configurations, not on the main screen.
- Justify every new dependency before adding it. Prefer built-ins when
  they suffice.

## Security rules

- Never pass passwords as command-line arguments, log them, or store them.
  Feed them through stdin.
- Validate the Linux username and password in Rust even when the frontend
  already validated them.
- Keep the desktop bound to localhost. Never expose it on the local
  network by default.
- Do not commit the built rootfs, local credentials, or machine-specific
  configuration.

## Pull requests

Open a pull request against the `main` branch after the required validation
passes. Describe the user-visible change, summarize the implementation,
list the validation commands and their results, and link any related
issue. Keep each pull request focused so reviewers can understand and
verify it independently.

Commit messages are in English, one line only, with a conventional prefix
such as `feat:` or `fix:`, no scope in parentheses, and no body. For
example:

```text
feat: complete translations for the styled LiWD screens
```

## License

By contributing, you agree that your contributions will be licensed under
the terms in [LICENSE](LICENSE).
