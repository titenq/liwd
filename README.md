# LiWD 
## Linux in Windows Desktop

**Run Linux in Windows**

<p align="center">
  <img src="assets/branding/hero.png" alt="LiWD | Linux in Windows Desktop" width="100%" />
</p>

LiWD is a Windows 11 desktop application that runs a full Ubuntu desktop
inside a single application window. It uses WSL 2 under the hood, but the
goal is a simple, friendly experience: install LiWD, create your Linux user,
and open your Linux desktop, no dual boot, no visible virtual machine, and
no terminal required.

## Download

Download the latest Windows installer from
[GitHub Releases](../../releases/latest). Choose the `.exe` setup file,
run it, and follow the LiWD setup. The first release is `v0.1.0`.

## Screenshots

| Create your Linux user | Installing Linux |
| --- | --- |
| ![Create your Linux user](assets/screenshots/setup.webp) | ![Installing Linux](assets/screenshots/installing.webp) |

| Ready to start | Ubuntu Welcome |
| --- | --- |
| ![Ready to start](assets/screenshots/ready.webp) | ![Ubuntu Welcome](assets/screenshots/ubuntu-welcome.webp) |

## Why LiWD?

WSL 2 is powerful, but it is primarily a developer tool centered on the
terminal. LiWD aims to make Linux approachable for everyone on Windows:

- A real Ubuntu desktop (GNOME) in a normal Windows window.
- Automatic detection and installation of WSL 2 when it is missing.
- A guided first-run setup that creates your Linux username and password.
- Everything bundled in one installer, including the custom Linux rootfs.
- The Linux environment starts when you open LiWD and stops when you close
  it.

## How it works

```mermaid
flowchart LR
    subgraph window["LiWD window | Tauri 2 + React + TypeScript"]
        viewer["Microsoft RDP control (MsTscAx)"]
    end
    subgraph wsl["WSL 2 distribution LiWD"]
        grd["GNOME Remote Desktop<br/>system mode, RDP on port 3389"]
        gdm["GDM Remote Login"]
        gnome["Full Ubuntu GNOME session"]
        grd --- gdm --- gnome
    end
    viewer -->|"RDP"| grd
```

- **Tauri 2 + React + TypeScript** provide the Windows application shell and
  setup screens.
- **Rust** handles WSL detection, installation, rootfs import, user
  creation, and desktop start/stop.
- **WSL 2** runs a custom **Ubuntu 26.04** rootfs with the full
  `ubuntu-desktop` package set. Snap is not used: `snapd` is pinned out and
  Firefox/Thunderbird come as `.deb` packages from Mozilla's official
  repository.
- **GDM Remote Login** provides the regular Ubuntu login screen, and
  **GNOME Remote Desktop** in system mode exposes it over RDP on port 3389.
  After sign-in, the full Ubuntu GNOME session opens, including Ubuntu's
  own Welcome app on first use.
- The desktop is shown with the **Microsoft RDP control (MsTscAx)**, the
  same engine as Windows Remote Desktop, embedded in the LiWD window.
  Logging out of Ubuntu returns to the LiWD start screen.

## First-run experience

1. LiWD checks whether WSL 2 is available.
2. If WSL 2 is missing, LiWD offers to install it for you. Windows may ask
   for administrator approval (UAC) and a reboot; LiWD resumes setup
   afterwards.
3. You choose the interface language and create a Linux username and
   password.
4. LiWD imports its bundled Ubuntu rootfs as the `LiWD` WSL distribution,
   creates your user, applies the selected language to Ubuntu, and detects
   the keyboard layout selected in Windows to apply the equivalent layout
   in Ubuntu.
5. The Ubuntu login screen opens inside the LiWD window. Sign in with
   the Linux username and password you created.

LiWD cannot bypass UAC, cannot avoid a reboot that Windows requires, and
cannot enable CPU virtualization that is disabled in BIOS/UEFI. In those
cases it explains exactly what is blocking setup.

## Language, keyboard, and files

LiWD is available in English, Brazilian Portuguese, and Spanish. The
language selected during setup is also applied to Ubuntu. It can be changed
later in Ubuntu Settings.

There is no separate keyboard selection screen. During setup, LiWD detects
the keyboard layout selected in Windows and applies the equivalent layout
in Ubuntu. If the layout is not recognized, LiWD falls back to a layout for
the selected interface language. The keyboard layout can also be changed
later in Ubuntu Settings, and LiWD does not overwrite that change.

Your Linux files live in your Ubuntu home folder, `/home/<username>`. From
Windows File Explorer, they are available at
`\\wsl.localhost\LiWD\home\<username>`. The distribution filesystem is
stored physically in `%LOCALAPPDATA%\LiWD\wsl\LiWD\ext4.vhdx`; do not edit,
move, or delete that file manually.

Inside Ubuntu, your Windows files are available under `/mnt/c`, for example
`/mnt/c/Users/<windows-user>`. Uninstalling LiWD permanently deletes the
Linux system and the files inside it, but it does not delete Windows files
accessed through `/mnt/c`.

## Requirements

- Windows 11.
- CPU virtualization enabled in BIOS/UEFI (required by WSL 2).
- At least 8 GiB of free disk space for the Linux distribution.
- Administrator approval and possibly a reboot during first-time WSL 2
  installation.

## Development

Development currently happens on Linux, with real WSL and installer testing
on Windows 11. The setup UI and automated tests run on Linux; WSL actions
themselves only work on Windows.

Prerequisites:

- Node.js and npm.
- Rust toolchain.
- Docker (to build the rootfs).
- Tauri 2 system dependencies for your platform. On Windows this includes
  Microsoft C++ Build Tools and WebView2.

Common commands, from the project root:

```bash
npm install          # install frontend dependencies
npm run tauri dev    # run the app in development mode
npm test             # frontend tests (Vitest)
```

Backend tests:

```bash
cd src-tauri && cargo test
```

Build the custom Ubuntu rootfs (output: `dist/liwd-rootfs-gnome.tar.gz`):

```bash
./scripts/build-rootfs-gnome26-docker.sh
```

The rootfs and `scripts/windows/install-wsl2.ps1` are bundled into the
installer as Tauri resources (see `bundle.resources` in
`src-tauri/tauri.conf.json`).

## Project structure

```text
liwd/
├── src/                    # React + TypeScript frontend
│   ├── App.tsx             # welcome / setup / desktop screen
│   ├── desktop.ts          # desktop start/stop calls
│   ├── i18n.ts             # English, Brazilian Portuguese, Spanish
│   └── wsl.ts              # typed calls into the Rust backend
├── src-tauri/              # Tauri 2 + Rust backend
│   └── src/
│       ├── wsl_detect.rs   # pure WSL state detection (unit-tested)
│       ├── wsl.rs          # WSL install / import / repair commands
│       ├── setup.rs        # username & password validation
│       ├── desktop.rs      # GDM/RDP desktop start/stop
│       └── rdp_client.rs   # embedded Microsoft RDP control
├── scripts/
│   ├── build-rootfs-gnome26-docker.sh
│   └── windows/install-wsl2.ps1
├── dist/                   # built rootfs (liwd-rootfs-gnome.tar.gz)
├── CONTRIBUTING.md         # contribution guidelines
├── LICENSE                 # license terms
└── IMPLEMENTATION_PLAN.md  # implementation plan (in Portuguese)
```

## Security and privacy

- Passwords are never passed as command-line arguments, logged, or stored
  by LiWD. They are fed to tools such as `chpasswd` through stdin.
- Sign-in happens on the Ubuntu login screen, with the Linux account
  created during setup.
- The RDP connection stays inside the WSL virtual network between LiWD
  and its own distribution. The desktop is not exposed to your local
  network.
- Username and password rules are validated in Rust, not only in the UI.

## Known limitations

- A clean test on a machine without WSL 2 still has to be completed,
  including the UAC prompt, reboot, and setup resuming afterwards.
- Uninstalling from Windows Programs asks whether to delete the Linux
  system and the files inside it. Answering yes removes the LiWD WSL
  distribution and the app data. Uninstalling from inside LiWD removes
  the Linux system and its files.
- Some Ubuntu apps, such as LibreOffice, may need their own language
  packages installed inside Ubuntu to match the selected language.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines.

## License

See [LICENSE](LICENSE) for the license terms.
