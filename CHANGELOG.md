# Changelog

All notable changes to LiWD are documented in this file.

## Versions

- [v0.3.0 - 2026-12-20](#v030---2026-12-20)
- [v0.2.0 - 2026-12-13](#v020---2026-12-13)
- [v0.1.0 - 2026-12-11](#v010---2026-12-11)

## v0.3.0 - 2026-12-20

### Added

- Linux Mint 27 with the Cinnamon desktop, including the official Linux
  Mint 27 wallpaper, the Mint terminal, the Xed text editor, and the
  other standard Mint applications.
- Existing Linux Mint 22.3 installations are recognized on the Mint
  card, with two clear actions: continue with Linux Mint 22.3, or update
  to Linux Mint 27.
- Replacing Linux Mint 22.3 with Linux Mint 27 shows a clear warning
  first, because replacing is a clean installation that permanently
  deletes Linux Mint 22.3, the files inside it, and the programs
  installed inside it. The warning lets you open your Mint files in
  Windows Explorer first, so you can save anything important. The new
  version is downloaded and checked before the old one is removed, so a
  failed download leaves Linux Mint 22.3 untouched.
- LiWD now checks for a new version when it opens and shows a notice
  with a download link when one is available. If there is no internet
  connection, nothing is shown and LiWD works as usual.
- Open my files now opens your own home folder in Windows Explorer.

### Changed

- Linux Mint 27 replaces Linux Mint 22.3 for new installations.
- Updating LiWD always installs in place. The installer no longer asks
  to uninstall the previous version first, and updating never deletes
  your installed Linux systems.
- The release workflow builds only the rootfs images whose scripts
  changed and reuses the unchanged ones from the previous release.

### Fixed

- If the WSL 2 kernel is out of date, LiWD now explains how to update
  it instead of showing the raw WSL error.
- The LiWD window no longer stops responding while a distribution is
  being downloaded and installed.
- Download errors are now shown in English, Brazilian Portuguese, and
  Spanish.
- Uninstalling LiWD from Windows and choosing to delete the Linux
  systems now unregisters every LiWD distribution correctly. Deleting
  requires an explicit yes during a real uninstall; updates,
  reinstalls, and silent uninstalls keep your Linux systems.

## v0.2.0 - 2026-12-13

### Added

- Six distributions to choose from: Ubuntu 26.04 with GNOME, Debian 13.8
  with KDE Plasma 6, Linux Mint 22.3 with Cinnamon, Kali Linux 2026.3
  with Xfce, Fedora 45 with Xfce, and Arch Linux Rolling with GNOME.
- Each distribution is downloaded on demand during installation, verified
  with SHA-256, and the downloaded file is deleted after installing.
  Large distributions are downloaded in parts and joined automatically.
- More than one distribution can be installed side by side, each with
  its own user and its own files.
- A trash icon on each installed distribution card uninstalls only that
  distribution, after a confirmation.
- English, Brazilian Portuguese, and Spanish, following your Windows
  language and keyboard layout, with flag buttons to switch language.
- LiWD detects when WSL 2 is missing and installs and enables it for
  you, including the administrator approval prompt.
- The username is remembered and prefilled on the login screen. The
  password is never stored.

### Changed

- The installer shrank from about 1.46 GB to 4.4 MB. Nothing is bundled
  in it anymore: the distribution you choose is downloaded during
  installation.

## v0.1.0 - 2026-12-11

### Added

- First public release of LiWD, Linux in Windows Desktop.
- Ubuntu with the full GNOME desktop, running through WSL 2 inside the
  LiWD window on Windows 11.
- Guided setup to create your Linux username and password, with sign-in
  on the regular Ubuntu login screen.
- The Ubuntu image was bundled in the installer, about 1.46 GB.
