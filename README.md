# LiWD
## Linux in Windows Desktop

**Run Linux in Windows**

<p align="center">
  <img src="assets/screenshots/distro-picker.png" alt="Choose your Linux: Ubuntu, Debian, Linux Mint, Kali Linux, Fedora and Arch Linux" width="100%" />
</p>

LiWD is a Windows 11 desktop application that runs a full Linux desktop
inside a single application window. No dual boot, and no virtual machine
to install and configure: download LiWD, pick a distribution, and use a
real Linux desktop inside your Windows.

Nothing is bundled in the app: the distribution you choose is downloaded
during installation, and the downloaded file is deleted after installing,
so it does not take up disk space.

## Download

Microsoft Store: https://apps.microsoft.com/detail/9MTT9CRRLTGV

<a href="https://apps.microsoft.com/detail/9MTT9CRRLTGV?mode=direct">
  <img src="https://get.microsoft.com/images/en-us%20dark.svg" width="200" alt="Get it from Microsoft"/>
</a>

Install LiWD, pick your Linux, and follow the LiWD setup. See the
[Changelog](CHANGELOG.md) for what changed in each version.

## Distributions

| Distribution | Version | Desktop |
| --- | --- | --- |
| Ubuntu | 26.04 | GNOME |
| Debian | 13.8 | KDE Plasma 6 |
| Linux Mint | 27 | Cinnamon |
| Kali Linux | 2026.3 | Xfce |
| Fedora | 45 | Xfce |
| Arch Linux | Rolling | GNOME |

You can install more than one distribution and switch between them. Each
installed distribution has its own user and its own files.

| Ubuntu 26.04 | Debian 13.8 |
| --- | --- |
| ![Ubuntu desktop](assets/screenshots/ubuntu-desktop.png) | ![Debian desktop](assets/screenshots/debian-desktop.png) |

| Linux Mint 27 | Kali Linux 2026.3 |
| --- | --- |
| ![Linux Mint desktop](assets/screenshots/mint-desktop.png) | ![Kali Linux desktop](assets/screenshots/kali-desktop.png) |

| Fedora 45 | Arch Linux Rolling |
| --- | --- |
| ![Fedora desktop](assets/screenshots/fedora-desktop.png) | ![Arch Linux desktop](assets/screenshots/arch-desktop.png) |

## Why LiWD?

WSL 2 is powerful, but it is primarily a developer tool centered on the
terminal. LiWD aims to make Linux approachable for everyone on Windows:

- A real Linux desktop, with the standard desktop environment of each
  distribution, in a normal Windows window.
- A small app with no distribution bundled in it. The distribution is
  downloaded on demand and the downloaded file is deleted after
  installation.
- Six distributions to choose from, and you can install several side by
  side.
- Automatic detection and installation of WSL 2 when it is missing.
- A guided setup that creates your Linux username and password.
- English, Brazilian Portuguese, and Spanish, following your Windows
  language and keyboard layout.
- The Linux desktop starts when you open it in LiWD and stops when you
  close it.

## Screenshots

| Create your Linux user | Installing Linux |
| --- | --- |
| ![Create your Linux user](assets/screenshots/register.png) | ![Installing Ubuntu 26.04 with progress percentage](assets/screenshots/installing.png) |

| Ready to start | Uninstall a distribution |
| --- | --- |
| ![Ready to start](assets/screenshots/ready.png) | ![Uninstall confirmation](assets/screenshots/uninstall-modal.png) |

Installed distributions show a trash icon on their card. Clicking it asks
for confirmation and uninstalls only that distribution. Uninstall is also
available inside Configurations.

## How it works

```mermaid
flowchart LR
    subgraph window["LiWD window | Tauri 2 + React + TypeScript"]
        viewer["Microsoft RDP control (MsTscAx)"]
    end
    subgraph wsl["WSL 2 distributions, one per Linux"]
        ubuntu["Ubuntu: GDM Remote Login +<br/>GNOME Remote Desktop"]
        xrdp["Debian, Mint, Kali, Fedora:<br/>xrdp with per-distro login screen"]
        arch["Arch: GNOME headless session +<br/>GNOME Remote Desktop"]
    end
    viewer -->|"RDP"| ubuntu
    viewer -->|"RDP"| xrdp
    viewer -->|"RDP"| arch
```

- **Tauri 2 + React + TypeScript** provide the Windows application shell,
  the distribution picker, and the setup screens.
- **Rust** handles WSL detection, distribution download and import, user
  creation, and desktop start/stop.
- **WSL 2** runs each distribution with its standard desktop environment:
  Ubuntu with GNOME, Debian with KDE Plasma 6, Linux Mint with Cinnamon,
  Kali Linux with Xfce and its default tools, Fedora with Xfce, and Arch
  Linux with GNOME.
- **Ubuntu** signs in on the regular Ubuntu login screen, through **GDM
  Remote Login** and **GNOME Remote Desktop**. After sign-in, the full
  Ubuntu GNOME session opens, including Ubuntu's own Welcome app on first
  use.
- **Debian, Linux Mint, Kali Linux, and Fedora** are exposed over RDP
  through **xrdp**. LiWD shows a login screen that matches each
  distribution, with editable username and password, and signs you in
  directly, without the generic xrdp screen.
- **Arch Linux** runs a GNOME headless session exposed through GNOME
  Remote Desktop, with the same LiWD login screen.
- The desktop is shown with the **Microsoft RDP control (MsTscAx)**, the
  same engine as Windows Remote Desktop, embedded in the LiWD window.
  Logging out returns to the LiWD screens.

## First-run experience

1. LiWD checks whether WSL 2 is available.
2. If WSL 2 is missing, LiWD installs and enables it for you. Windows may
   ask for administrator approval (UAC) and a reboot; LiWD resumes setup
   afterwards.
3. You pick a distribution and create a Linux username and password. The
   interface language follows your Windows language, and you can switch
   it with the flag buttons.
4. LiWD downloads the distribution, showing real progress in a single
   bar, imports it into WSL 2, creates your user, applies the selected
   language, and detects the keyboard layout selected in Windows to apply
   the equivalent layout in Linux. The downloaded file is deleted after
   installation.
5. The Linux login screen opens inside the LiWD window. Sign in with the
   username and password you created.

LiWD cannot bypass UAC, cannot avoid a reboot that Windows requires, and
cannot enable CPU virtualization that is disabled in BIOS/UEFI. In those
cases it explains exactly what is blocking setup.

## Language, keyboard, and files

LiWD is available in English, Brazilian Portuguese, and Spanish. The
language follows your Windows language, can be switched with the flag
buttons, and is also applied to the Linux distribution during setup.

There is no separate keyboard selection screen. During setup, LiWD
detects the keyboard layout selected in Windows and applies the
equivalent layout in Linux. If the layout is not recognized, LiWD falls
back to a layout for the selected interface language.

Your Linux files live in your home folder, `/home/<username>`, inside
each distribution. From Windows File Explorer, they are available under
`\\wsl.localhost\<distribution>\home\<username>`, for example
`\\wsl.localhost\LiWD-Ubuntu-26-04\home\<username>`. The distribution
filesystems are stored physically under `%LOCALAPPDATA%\LiWD\wsl\`; do
not edit, move, or delete those files manually.

Inside Linux, your Windows files are available under `/mnt/c`, for
example `/mnt/c/Users/<windows-user>`. Uninstalling a distribution
permanently deletes that Linux system and the files inside it, but it
does not delete Windows files accessed through `/mnt/c`, and it does not
touch your other installed distributions.

## Requirements

- Windows 11.
- CPU virtualization enabled in BIOS/UEFI (required by WSL 2).
- Free disk space for each distribution you install. LiWD checks the
  available space before downloading.
- Administrator approval and possibly a reboot during first-time WSL 2
  installation.

## Development

Development currently happens on Linux, with real WSL and installer
testing on Windows 11. The setup UI and automated tests run on Linux; WSL
actions themselves only work on Windows.

Prerequisites:

- Node.js and npm.
- Rust toolchain.
- Docker (to build the rootfs images).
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

Each distribution rootfs is built by a Docker script in `scripts/`, for
example:

```bash
./scripts/build-rootfs-ubuntu-docker.sh
```

Rootfs files are published as GitHub Release assets and downloaded by the
app on demand; they are not bundled into the installer. The release
workflow in `.github/workflows/release.yml` builds only the rootfs images
whose scripts changed, reuses the unchanged ones from the previous release,
generates the distribution catalog, and builds the Windows installer.

## Project structure

```text
liwd/
├── src/                    # React + TypeScript frontend
│   ├── App.tsx             # distro picker / setup / login / desktop screens
│   ├── catalog.json        # distribution catalog (generated at release)
│   ├── desktop.ts          # desktop start/stop calls
│   ├── i18n.ts             # English, Brazilian Portuguese, Spanish
│   └── wsl.ts              # typed calls into the Rust backend
├── src-tauri/              # Tauri 2 + Rust backend
│   └── src/
│       ├── wsl_detect.rs   # pure WSL state detection (unit-tested)
│       ├── wsl.rs          # WSL install / import / uninstall commands
│       ├── download.rs     # rootfs download with progress and SHA-256
│       ├── setup.rs        # username & password validation
│       ├── desktop.rs      # per-distro desktop start/stop
│       └── rdp_client.rs   # embedded Microsoft RDP control
├── scripts/
│   ├── build-rootfs-ubuntu-docker.sh
│   ├── build-rootfs-debian-docker.sh
│   ├── build-rootfs-mint-docker.sh
│   ├── build-rootfs-kali-docker.sh
│   ├── build-rootfs-fedora-docker.sh
│   ├── build-rootfs-arch-docker.sh
│   ├── generate-catalog.mjs
│   └── windows/install-wsl2.ps1
├── assets/
│   └── screenshots/        # README screenshots
├── README.md               # this file
├── CHANGELOG.md            # version history
├── PRIVACY.md              # privacy policy
├── LICENSE                 # MIT License
├── CONTRIBUTING.md         # contribution guidelines
└── IMPLEMENTATION_PLAN.md  # implementation plan (in Portuguese)
```

## Security and privacy

- Passwords are never passed as command-line arguments, logged, or stored
  by LiWD. They are fed to tools through stdin. Only the username is
  remembered, to prefill the login screen.
- Downloads are verified with SHA-256 before installation.
- The RDP connection stays inside the WSL virtual network between LiWD
  and its own distribution. The desktop is not exposed to your local
  network.
- Username and password rules are validated in Rust, not only in the UI.

## Known limitations

- Uninstalling LiWD does not delete the installed Linux distributions or
  the files inside them. To remove a distribution, use the trash button on
  its card in LiWD before uninstalling the app.
- Some applications may need their own language packages installed inside
  the distribution to match the selected language.

## Releases

All versions are on
[GitHub Releases](https://github.com/titenq/liwd/releases).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines.

## License

LiWD is open source under the [MIT License](LICENSE).
