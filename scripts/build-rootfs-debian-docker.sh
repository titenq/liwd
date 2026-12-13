#!/usr/bin/env bash
# LiWD - Debian rootfs on a Linux host with Docker.
#
# Builds the standard Debian KDE Plasma desktop,
# exposed over RDP through xrdp, and exports it for import into WSL 2.
#
# Usage, from the root of the liwd project:
#   chmod +x scripts/build-rootfs-debian-docker.sh
#   ./scripts/build-rootfs-debian-docker.sh
#
# Default output: dist/liwd-debian-13-8.tar.gz
# Do not commit that file. Keep it out of Git with dist/ in .gitignore.

set -euo pipefail

OUT="${1:-dist/liwd-debian-13-8.tar.gz}"
IMAGE="${LIWD_ROOTFS_IMAGE:-liwd-rootfs-debian:dev}"
PLATFORM="${LIWD_PLATFORM:-linux/amd64}"
BASE_IMAGE="${LIWD_BASE_IMAGE:-debian:13.8}"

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
ARG BASE_IMAGE=debian:13.8
FROM ${BASE_IMAGE}

ENV DEBIAN_FRONTEND=noninteractive \
    LANG=en_US.UTF-8 \
    LANGUAGE=en_US:en \
    LC_ALL=en_US.UTF-8

# The standard Debian KDE Plasma desktop. xrdp exposes it over RDP.
RUN rm -f /etc/dpkg/dpkg.cfg.d/excludes \
 && apt-get update \
 && apt-get install -y \
      dbus \
      iproute2 \
      iputils-ping \
      task-kde-desktop \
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

# xrdp login screen in Debian colors, with the keyboard layout chosen
# at registration applied to the Plasma session. NetworkManager only
# asks for authentication in WSL, where it manages nothing.
RUN printf '%s\n' \
      '#!/bin/sh' \
      'unset WAYLAND_DISPLAY' \
      'export GDK_BACKEND=x11' \
      '. /etc/default/keyboard 2>/dev/null' \
      'setxkbmap -layout ${XKBLAYOUT:-us} 2>/dev/null || true' \
      'mkdir -p ~/.config' \
      'printf "[Layout]\\nDisplayNames=,\\nLayoutList=%s\\nUse=true\\nVariantList=,\\n" "${XKBLAYOUT:-us}" > ~/.config/kxkbrc' \
      'exec startplasma-x11' \
      > /etc/xrdp/startwm.sh \
 && chmod +x /etc/xrdp/startwm.sh \
 && adduser xrdp ssl-cert \
 && sed -i \
      -e 's/^ls_top_window_bg_color=.*/ls_top_window_bg_color=1c1c2e/' \
      -e 's/^ls_bg_color=.*/ls_bg_color=f2f2f2/' \
      -e 's/^blue=.*/blue=a80030/' \
      -e 's/^#ls_title=.*/ls_title=Debian/' \
      -e 's/^#hidelogwindow=.*/hidelogwindow=true/' \
      /etc/xrdp/xrdp.ini \
 && sed -i 's/^autorun=.*/autorun=Xorg/' /etc/xrdp/xrdp.ini \
 && systemctl disable xrdp xrdp-sesman || true \
 && systemctl mask NetworkManager ModemManager || true

COPY fonts/ /usr/share/fonts/truetype/jetbrains-mono/
RUN chmod 644 /usr/share/fonts/truetype/jetbrains-mono/*.ttf \
 && fc-cache -f >/dev/null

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
# each installation.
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
