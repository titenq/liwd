#!/usr/bin/env bash
# LiWD - Ubuntu 26.04 GNOME rootfs on a Linux host with Docker.
#
# Builds an Ubuntu 26.04 + GNOME Shell (Wayland, headless) +
# GNOME Remote Desktop RDP rootfs
# in a clean container and exports it for later import into WSL 2 with:
#   wsl --import LiWD <destination> <tarball> --version 2
#
# Usage, from the root of the liwd project:
#   chmod +x scripts/build-rootfs-gnome26-docker.sh
#   ./scripts/build-rootfs-gnome26-docker.sh
#
# Default output: dist/liwd-ubuntu-26-04.tar.gz
# Do not commit that file. Keep it out of Git with dist/ in .gitignore.
#
# Development smoke test on Linux (not needed by the Windows app, which
# starts the desktop itself inside WSL):
#   docker run --rm -it -p 127.0.0.1:3389:3389 liwd-rootfs-gnome:dev su - liwduser -c /usr/local/bin/liwd-start-desktop
# Docker has no system bus/logind, and GNOME Shell crashes in
# LoginManagerSystemd without them, so for the Docker smoke test start
# a system bus and systemd-logind inside the container first:
#   docker run --rm -it --device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined --security-opt seccomp=unconfined -p 127.0.0.1:3389:3389 liwd-rootfs-gnome:dev bash -lc 'mkdir -p /run/dbus /run/systemd/seats /run/systemd/sessions /run/systemd/users && dbus-daemon --system --fork && /lib/systemd/systemd-logind & sleep 1; su - liwduser -c /usr/local/bin/liwd-start-desktop'
# The FUSE flags are for the RDP clipboard, which aborts the daemon
# when /dev/fuse is unavailable in Docker. The seccomp flag lets the
# Glycin image loaders run their bwrap sandbox, without which icons
# do not render in Docker.
# In WSL with systemd=true in /etc/wsl.conf the system bus and logind
# already exist, so this workaround is Docker-only.
# Then connect an RDP client to 127.0.0.1:3389 with user "liwduser"
# and the temporary development password: temporar

set -euo pipefail

OUT="${1:-dist/liwd-ubuntu-26-04.tar.gz}"
IMAGE="${LIWD_ROOTFS_IMAGE:-liwd-rootfs-gnome:dev}"
PLATFORM="${LIWD_PLATFORM:-linux/amd64}"
BASE_IMAGE="${LIWD_BASE_IMAGE:-ubuntu:26.04}"

if ! command -v docker >/dev/null 2>&1; then
  echo "Docker was not found in PATH." >&2
  exit 1
fi

if ! docker info >/dev/null 2>&1; then
  echo "Could not talk to the Docker daemon." >&2
  echo "Check that the service is running and that your user has permission." >&2
  echo "Usually: sudo systemctl start docker" >&2
  echo "For permission: sudo usermod -aG docker \"\$USER\", then log in again." >&2
  exit 1
fi

OUT_DIR="$(dirname "$OUT")"
mkdir -p "$OUT_DIR"

BUILD_CONTEXT="$(mktemp -d)"
CONTAINER_ID=""

cleanup() {
  if [ -n "$CONTAINER_ID" ]; then
    docker rm -f "$CONTAINER_ID" >/dev/null 2>&1 || true
  fi
  rm -rf "$BUILD_CONTEXT"
}
trap cleanup EXIT

# Files installed into the rootfs. Run this script from the project
# root so these paths resolve.
ROOTFS_FILES=(
  public/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf
  public/fonts/jetbrains-mono/JetBrainsMono-Medium.ttf
  public/fonts/jetbrains-mono/JetBrainsMono-SemiBold.ttf
  public/fonts/jetbrains-mono/JetBrainsMono-Bold.ttf
)
for file in "${ROOTFS_FILES[@]}"; do
  if [ ! -f "$file" ]; then
    echo "Missing required file: $file" >&2
    echo "Run this script from the root of the liwd project." >&2
    exit 1
  fi
done
mkdir -p "$BUILD_CONTEXT/fonts"
cp public/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf "$BUILD_CONTEXT/fonts/"
cp public/fonts/jetbrains-mono/JetBrainsMono-Medium.ttf "$BUILD_CONTEXT/fonts/"
cp public/fonts/jetbrains-mono/JetBrainsMono-SemiBold.ttf "$BUILD_CONTEXT/fonts/"
cp public/fonts/jetbrains-mono/JetBrainsMono-Bold.ttf "$BUILD_CONTEXT/fonts/"

cat > "$BUILD_CONTEXT/Dockerfile" <<'DOCKERFILE'
ARG BASE_IMAGE=ubuntu:26.04
FROM ${BASE_IMAGE}

ENV DEBIAN_FRONTEND=noninteractive \
    LANG=en_US.UTF-8 \
    LANGUAGE=en_US:en \
    LC_ALL=en_US.UTF-8

# Bootstrap tools for the Mozilla repository setup below.
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      ca-certificates \
      curl \
      gnupg \
 && apt-get clean \
 && rm -rf /var/lib/apt/lists/*

# Firefox and Thunderbird from Mozilla's official APT repository.
# Ubuntu's firefox and thunderbird packages are Snap wrappers, and
# Snap is not used in this rootfs, so snapd is pinned out entirely.
RUN install -d -m 0755 /etc/apt/keyrings \
 && curl -fsSL https://packages.mozilla.org/apt/repo-signing-key.gpg \
      -o /etc/apt/keyrings/packages.mozilla.org.asc \
 && test "$(gpg --show-keys --with-fingerprint --with-colons /etc/apt/keyrings/packages.mozilla.org.asc | awk -F: '$1 == "fpr" { print $10; exit }')" = "35BAA0B33E9EB396F59CA838C0BA5CE6DC6315A3" \
 && printf '%s\n' \
      'Types: deb' \
      'URIs: https://packages.mozilla.org/apt' \
      'Suites: mozilla thunderbird-deb' \
      'Components: main' \
      'Signed-By: /etc/apt/keyrings/packages.mozilla.org.asc' \
      > /etc/apt/sources.list.d/mozilla.sources \
 && printf '%s\n' \
      'Package: *' \
      'Pin: origin packages.mozilla.org' \
      'Pin-Priority: 1000' \
      '' \
      'Package: snapd' \
      'Pin: release a=*' \
      'Pin-Priority: -1' \
      > /etc/apt/preferences.d/mozilla

# Desktop packages. Ubuntu builds GNOME Remote Desktop with RDP only,
# so the desktop is exposed over RDP, not VNC. The full ubuntu-desktop
# metapackage is installed with its recommendations, like a regular
# Ubuntu installation, except that snapd is pinned out above.
RUN rm -f /etc/dpkg/dpkg.cfg.d/excludes \
 && apt-get update \
 && apt-get install -y \
      dbus \
      fonts-dejavu \
      fonts-liberation \
      fonts-ubuntu \
      ubuntu-wallpapers \
      yaru-theme-gtk \
      yaru-theme-icon \
      iproute2 \
      iputils-ping \
      language-pack-en \
      language-pack-es \
      language-pack-pt \
      language-pack-gnome-en \
      language-pack-gnome-es \
      language-pack-gnome-pt \
      less \
      locales \
      nano \
      openssl \
      procps \
      psmisc \
      sudo \
      systemd \
      systemd-sysv \
      xdg-utils \
      gnome-control-center \
      gnome-remote-desktop \
      pipewire \
      wireplumber \
      xdg-user-dirs \
      xwayland \
      gnome-session \
      gnome-shell \
      gnome-shell-extension-appindicator \
      gnome-shell-extension-ubuntu-dock \
      gnome-terminal \
      gnome-text-editor \
      libgl1-mesa-dri \
      librsvg2-common \
      nautilus \
      python3-gi \
      ubuntu-desktop \
      ubuntu-session \
      firefox-l10n-es-es \
      firefox-l10n-pt-br \
      thunderbird-l10n-es-es \
      thunderbird-l10n-pt-br \
 && locale-gen en_US.UTF-8 pt_BR.UTF-8 es_ES.UTF-8 \
 && update-locale LANG=en_US.UTF-8 \
 && apt-get clean \
 && rm -rf /var/lib/apt/lists/*

# Temporary build user. The final user is created or adjusted by the LiWD
# installer after wsl --import, using the name and password chosen on the
# setup screen.
RUN useradd -m -s /bin/bash -G adm,cdrom,sudo,dip,plugdev liwduser \
 && usermod -L liwduser \
 && chown -R liwduser:liwduser /home/liwduser

# Start the headless Wayland GNOME session and expose it through the RDP
# backend of GNOME Remote Desktop on port 3389. The app passes the final
# username in LIWD_DESKTOP_USERNAME and the password on stdin; the
# development smoke test falls back to liwduser / temporar. NOTE: grdctl
# segfaults reading credentials from a plain pipe, so they are fed
# through a pseudo-terminal (script) instead of argv.
RUN printf '%s\n' \
      '#!/bin/sh' \
      'set -eu' \
      'export XDG_RUNTIME_DIR="/run/user/$(id -u)"' \
      'if ! mkdir -p "$XDG_RUNTIME_DIR" 2>/dev/null; then' \
      '  export XDG_RUNTIME_DIR="/tmp/liwd-runtime-$(id -u)"' \
      '  mkdir -p "$XDG_RUNTIME_DIR"' \
      'fi' \
      'chmod 700 "$XDG_RUNTIME_DIR"' \
      'mkdir -p "$HOME/Desktop" "$HOME/Documents" "$HOME/Downloads" "$HOME/Pictures" "$HOME/Music" "$HOME/Videos" "$HOME/Templates"' \
      'touch "$HOME/Templates/Empty File.txt"' \
      'xdg-user-dirs-update || true' \
      'export XDG_SESSION_TYPE=wayland' \
      'export XDG_CURRENT_DESKTOP=Ubuntu:GNOME' \
      'export GNOME_SHELL_SESSION_MODE=ubuntu' \
      'export LIBGL_ALWAYS_SOFTWARE=1' \
      'export GLYCIN_DISABLE_SANDBOX=i-know-the-risks' \
      'if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then' \
      '  exec dbus-run-session "$0" "$@"' \
      'fi' \
      'pipewire &' \
      'wireplumber &' \
      'GRD_DIR="$HOME/.local/share/gnome-remote-desktop"' \
      'mkdir -p "$GRD_DIR"' \
      'if [ ! -f "$GRD_DIR/tls.key" ]; then' \
      '  openssl req -new -newkey rsa:2048 -days 3650 -nodes -x509 -subj /CN=localhost -out "$GRD_DIR/tls.crt" -keyout "$GRD_DIR/tls.key"' \
      '  chmod 600 "$GRD_DIR/tls.key"' \
      'fi' \
      'grdctl --headless rdp set-tls-key "$GRD_DIR/tls.key"' \
      'grdctl --headless rdp set-tls-cert "$GRD_DIR/tls.crt"' \
      'DESKTOP_USERNAME="${LIWD_DESKTOP_USERNAME:-$(id -un)}"' \
      'if [ -t 0 ]; then DESKTOP_PASSWORD=temporar; else IFS= read -r DESKTOP_PASSWORD || DESKTOP_PASSWORD=temporar; fi' \
      'printf "%s\n%s\n" "$DESKTOP_USERNAME" "$DESKTOP_PASSWORD" | script -qec "grdctl --headless rdp set-credentials" /dev/null >/dev/null' \
      'unset DESKTOP_PASSWORD' \
      'grdctl --headless rdp set-port 3389' \
      'grdctl --headless rdp disable-view-only' \
      'gsettings set org.gnome.desktop.remote-desktop.rdp.headless enable true' \
      'gnome-shell --wayland --headless --virtual-monitor 1280x800 &' \
      '/usr/local/bin/liwd-promote-rdp-monitor &' \
      'exec /usr/libexec/gnome-remote-desktop-daemon --headless' \
      > /usr/local/bin/liwd-start-desktop \
 && chmod +x /usr/local/bin/liwd-start-desktop

# GNOME Shell starts with a virtual monitor (Meta-0) and GNOME Remote
# Desktop adds the remote monitor (Meta-1) beside it, so the client
# sees an empty second screen. Promote the remote monitor to sole
# primary whenever it appears.
RUN printf '%s\n' \
      '#!/usr/bin/python3' \
      'import time' \
      'from gi.repository import Gio, GLib' \
      'DEST = "org.gnome.Mutter.DisplayConfig"' \
      'PATH = "/org/gnome/Mutter/DisplayConfig"' \
      'while True:' \
      '    try:' \
      '        bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)' \
      '        res = bus.call_sync(DEST, PATH, DEST, "GetCurrentState", None, None, Gio.DBusCallFlags.NONE, 5000, None)' \
      '        serial, monitors, logical, _props = res.unpack()' \
      '        modes = {}' \
      '        for info, mode_list, _mprops in monitors:' \
      '            for mode in mode_list:' \
      '                if mode[6].get("is-current"):' \
      '                    modes[info[0]] = mode[0]' \
      '        names = [m[5][0][0] for m in logical if m[5]]' \
      '        if "Meta-1" in modes and names != ["Meta-1"]:' \
      '            layout = [(0, 0, 1.0, 0, True, [("Meta-1", modes["Meta-1"], {})])]' \
      '            variant = GLib.Variant("(uua(iiduba(ssa{sv}))a{sv})", (serial, 1, layout, {}))' \
      '            bus.call_sync(DEST, PATH, DEST, "ApplyMonitorsConfig", variant, None, Gio.DBusCallFlags.NONE, 5000, None)' \
      '    except Exception:' \
      '        pass' \
      '    time.sleep(3)' \
      > /usr/local/bin/liwd-promote-rdp-monitor \
 && chmod +x /usr/local/bin/liwd-promote-rdp-monitor

# Default GNOME appearance: Ubuntu wallpaper, Yaru theme and icons.
RUN printf '%s\n' \
      '[org.gnome.desktop.background]' \
      "picture-uri='file:///usr/share/backgrounds/warty-final-ubuntu.png'" \
      "picture-uri-dark='file:///usr/share/backgrounds/warty-final-ubuntu.png'" \
      '' \
      '[org.gnome.desktop.interface]' \
      "gtk-theme='Yaru'" \
      "icon-theme='Yaru'" \
      "font-name='Ubuntu 11'" \
      > /usr/share/glib-2.0/schemas/99_liwd.gschema.override \
 && glib-compile-schemas /usr/share/glib-2.0/schemas

COPY fonts/ /usr/share/fonts/truetype/jetbrains-mono/
RUN chmod 644 /usr/share/fonts/truetype/jetbrains-mono/*.ttf \
 && fc-cache -f >/dev/null

# WSL configuration for the imported distribution. The installer must update
# [user] default to the final user created in Phase 2.
RUN printf '%s\n' \
      '[boot]' \
      'systemd=true' \
      '' \
      '[automount]' \
      'enabled=true' \
      '' \
      '[network]' \
      'hostname=LiWD' \
      'generateResolvConf=true' \
      '' \
      '[interop]' \
      'enabled=true' \
      'appendWindowsPath=true' \
      '' \
      '[user]' \
      'default=liwduser' \
      > /etc/wsl.conf

# Final cleanup: caches, logs, and identifiers that must be unique in each
# installation.
RUN rm -rf \
      /root/.cache/* \
      /tmp/* \
      /var/cache/apt/archives/*.deb \
      /var/log/* \
      /var/tmp/* \
 && : > /etc/machine-id \
 && rm -f /var/lib/dbus/machine-id \
 && { rm -f /etc/hostname /etc/resolv.conf || true; } \
 && ln -s /etc/machine-id /var/lib/dbus/machine-id \
 && chmod 1777 /tmp

CMD ["/bin/bash"]
DOCKERFILE

echo "==> Building image $IMAGE from $BASE_IMAGE ($PLATFORM)..."
docker build \
  --platform "$PLATFORM" \
  --pull \
  --build-arg "BASE_IMAGE=$BASE_IMAGE" \
  -t "$IMAGE" \
  "$BUILD_CONTEXT"

echo "==> Exporting rootfs to $OUT..."
CONTAINER_ID="$(docker create --platform "$PLATFORM" "$IMAGE" true)"

TMP_OUT="${OUT}.tmp"
rm -f "$TMP_OUT"
docker export "$CONTAINER_ID" | gzip -9 > "$TMP_OUT"
mv "$TMP_OUT" "$OUT"

echo "==> Done: $OUT"
ls -lh "$OUT"
sha256sum "$OUT"
echo
echo "On Windows, after installing or enabling WSL 2, the manual test is:"
echo "  wsl --import LiWD %LOCALAPPDATA%\\LiWD\\wsl\\LiWD <tarball-path> --version 2"
