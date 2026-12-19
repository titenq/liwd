#!/usr/bin/env bash
# LiWD - Linux Mint rootfs on a Linux host with Docker.
#
# Builds the standard Linux Mint Cinnamon desktop,
# exposed over RDP through xrdp, and exports it for import into WSL 2.
#
# Usage, from the root of the liwd project:
#   chmod +x scripts/build-rootfs-mint-docker.sh
#   ./scripts/build-rootfs-mint-docker.sh
#
# Default output: dist/liwd-mint-27.tar.gz
# Do not commit that file. Keep it out of Git with dist/ in .gitignore.

set -euo pipefail

OUT="${1:-dist/liwd-mint-27.tar.gz}"
IMAGE="${LIWD_ROOTFS_IMAGE:-liwd-rootfs-mint:dev}"
PLATFORM="${LIWD_PLATFORM:-linux/amd64}"
BASE_IMAGE="${LIWD_BASE_IMAGE:-linuxmintd/mint27-amd64}"

if ! command -v docker >/dev/null 2>&1; then
  echo "Docker was not found in PATH." >&2
  exit 1
fi

if ! docker info >/dev/null 2>&1; then
  echo "Could not talk to the Docker daemon." >&2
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

cat > "$BUILD_CONTEXT/Dockerfile" <<'DOCKERFILE'
ARG BASE_IMAGE=linuxmintd/mint27-amd64
FROM ${BASE_IMAGE}

ENV DEBIAN_FRONTEND=noninteractive \
    LANG=en_US.UTF-8 \
    LANGUAGE=en_US:en \
    LC_ALL=en_US.UTF-8

# The standard Linux Mint Cinnamon desktop. xrdp exposes it over RDP.
RUN rm -f /etc/dpkg/dpkg.cfg.d/excludes \
 && apt-get update \
 && apt-get install -y \
      dbus \
      iproute2 \
      iputils-ping \
      mint-meta-cinnamon \
      mint-meta-core \
      mint-info-cinnamon \
      mint-artwork \
      mint-backgrounds-wallpapers \
      gnome-terminal \
      xed \
      xviewer \
      xreader \
      pix \
      xrdp \
      xorgxrdp \
      pipewire \
      wireplumber \
      xwayland \
      less \
      locales \
      nano \
      openssl \
      procps \
      psmisc \
      sudo \
      systemd \
      systemd-sysv \
      xdg-user-dirs \
      xdg-utils \
 && sed -i 's/^# *en_US.UTF-8 UTF-8/en_US.UTF-8 UTF-8/' /etc/locale.gen \
 && sed -i 's/^# *pt_BR.UTF-8 UTF-8/pt_BR.UTF-8 UTF-8/' /etc/locale.gen \
 && sed -i 's/^# *es_ES.UTF-8 UTF-8/es_ES.UTF-8 UTF-8/' /etc/locale.gen \
 && locale-gen \
 && printf 'LANG=en_US.UTF-8\n' > /etc/default/locale \
 && apt-get clean \
 && rm -rf /var/lib/apt/lists/*

# Temporary build user. The final user is created by the LiWD installer
# after wsl --import, using the name and password chosen on the setup
# screen.
RUN useradd -m -s /bin/bash -G adm,cdrom,sudo,dip,plugdev liwduser \
 && usermod -L liwduser \
 && chown -R liwduser:liwduser /home/liwduser

# The base image identifies itself as the Xfce edition. This rootfs
# ships Cinnamon, so fix the edition shown by the welcome screen.
RUN if [ -f /etc/linuxmint/info ]; then \
      sed -i \
        -e 's/^EDITION=.*/EDITION="Cinnamon"/' \
        -e 's/^DESKTOP=.*/DESKTOP=Cinnamon/' \
        -e 's/^GRUB_TITLE=.*/GRUB_TITLE=Linux Mint 27 Cinnamon/' \
        /etc/linuxmint/info; \
    fi

# The Docker base image keeps the Ubuntu identity files. Write the
# Linux Mint 27 identity the real installation ships, keeping the
# Ubuntu base codename for third-party repositories.
RUN printf '%s\n' \
      'DISTRIB_ID=LinuxMint' \
      'DISTRIB_RELEASE=27' \
      'DISTRIB_CODENAME=adrien' \
      'DISTRIB_DESCRIPTION="Linux Mint 27"' \
      > /etc/lsb-release \
 && printf '%s\n' \
      'NAME="Linux Mint"' \
      'VERSION="27 (Adrien)"' \
      'ID=linuxmint' \
      'ID_LIKE="ubuntu debian"' \
      'PRETTY_NAME="Linux Mint 27"' \
      'VERSION_ID="27"' \
      'HOME_URL="https://www.linuxmint.com/"' \
      'SUPPORT_URL="https://forums.linuxmint.com/"' \
      'BUG_REPORT_URL="https://github.com/linuxmint/linuxmint/issues"' \
      'VERSION_CODENAME=adrien' \
      'UBUNTU_CODENAME=resolute' \
      'LOGO=ubuntu-logo' \
      > /etc/os-release \
 && mkdir -p /etc/upstream-release \
 && printf '%s\n' \
      'DISTRIB_ID=Ubuntu' \
      'DISTRIB_RELEASE=26.04' \
      'DISTRIB_CODENAME=resolute' \
      'DISTRIB_DESCRIPTION="Ubuntu 26.04.1 LTS"' \
      > /etc/upstream-release/lsb-release

# Ctrl+Alt+T opens the terminal, as in a real Linux Mint installation.
RUN mkdir -p /etc/dconf/db/local.d /etc/dconf/profile \
 && printf '%s\n' \
      'user-db:user' \
      'system-db:local' \
      > /etc/dconf/profile/user \
 && printf '%s\n' \
      '[org/cinnamon/desktop/keybindings/media-keys]' \
      "terminal=['<Primary><Alt>t']" \
      > /etc/dconf/db/local.d/00-liwd \
 && dconf update

# xrdp login screen in Linux Mint colors, with the keyboard layout
# chosen at registration applied to the Cinnamon session. NetworkManager only
# asks for authentication in WSL, where it manages nothing.
RUN printf '%s\n' \
      '#!/bin/sh' \
      'unset WAYLAND_DISPLAY' \
      'export GDK_BACKEND=x11' \
      '. /etc/default/keyboard 2>/dev/null' \
      'setxkbmap -layout ${XKBLAYOUT:-us} 2>/dev/null || true' \
      'exec cinnamon-session' \
      > /etc/xrdp/startwm.sh \
 && chmod +x /etc/xrdp/startwm.sh \
 && adduser xrdp ssl-cert \
 && sed -i \
      -e 's/^ls_top_window_bg_color=.*/ls_top_window_bg_color=1f2a24/' \
      -e 's/^ls_bg_color=.*/ls_bg_color=f2f2f2/' \
      -e 's/^blue=.*/blue=92b372/' \
      -e 's/^#ls_title=.*/ls_title=Linux Mint/' \
      -e 's/^#hidelogwindow=.*/hidelogwindow=true/' \
      /etc/xrdp/xrdp.ini \
 && sed -i 's/^autorun=.*/autorun=Xorg/' /etc/xrdp/xrdp.ini \
 && systemctl disable xrdp xrdp-sesman || true \
 && systemctl mask NetworkManager ModemManager || true

# WSL configuration for the imported distribution. The installer updates
# [user] default to the final user.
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

# Final cleanup: caches, logs, and identifiers that must be unique in
# each installation. The base image user (ubuntu) is not part of a
# Linux Mint installation, so its account and home folder go too.
RUN userdel -r ubuntu 2>/dev/null || true \
 && rm -rf /home/ubuntu \
 && rm -rf \
      /root/.cache/* \
      /tmp/* \
      /var/cache/apt/archives/*.deb \
      /var/log/* \
      /var/tmp/* \
 && install -o xrdp -g xrdp -m 644 /dev/null /var/log/xrdp.log \
 && install -o xrdp -g xrdp -m 644 /dev/null /var/log/xrdp-sesman.log \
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

echo "==> Exporting rootfs in parts under the GitHub 2 GB asset limit..."
CONTAINER_ID="$(docker create --platform "$PLATFORM" "$IMAGE" true)"
rm -f "${OUT}.part"* "${OUT}.sha256"
docker export "$CONTAINER_ID" \
  | gzip -9 \
  | tee >(sha256sum | sed "s|-|$OUT|" > "${OUT}.sha256") \
  | split -b 1900M -d -a 2 - "${OUT}.part"
docker rm "$CONTAINER_ID" > /dev/null

echo "==> Done: $OUT"
ls -lh "${OUT}.part"*
cat "${OUT}.sha256"
sha256sum "${OUT}.part"*
