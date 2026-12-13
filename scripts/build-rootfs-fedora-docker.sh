#!/usr/bin/env bash
# LiWD - Fedora rootfs on a Linux host with Docker.
#
# Builds the Fedora Xfce desktop (official spin), exposed over RDP
# through xrdp, and exports it for import into WSL 2. The Workstation
# GNOME session cannot run in WSL: its greeter does not see the WSL
# virtual GPU and GNOME Remote Desktop crashes on stock Fedora Mesa.
#
# Usage, from the root of the liwd project:
#   chmod +x scripts/build-rootfs-fedora-docker.sh
#   ./scripts/build-rootfs-fedora-docker.sh
#
# Default output: dist/liwd-fedora-45.tar.gz
# Do not commit that file. Keep it out of Git with dist/ in .gitignore.

set -euo pipefail

OUT="${1:-dist/liwd-fedora-45.tar.gz}"
IMAGE="${LIWD_ROOTFS_IMAGE:-liwd-rootfs-fedora:dev}"
PLATFORM="${LIWD_PLATFORM:-linux/amd64}"
BASE_IMAGE="${LIWD_BASE_IMAGE:-fedora:45}"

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
ARG BASE_IMAGE=fedora:45
FROM ${BASE_IMAGE}

ENV LANG=en_US.UTF-8

# The Fedora Xfce desktop, exposed over RDP through xrdp. LiWD shows
# its own login screen and xrdp logs the user in directly (autorun).
RUN dnf install -y \
      @xfce-desktop-environment \
      xrdp \
      xorgxrdp \
      glibc-langpack-en \
      glibc-langpack-pt \
      glibc-langpack-es \
      iproute \
      iputils \
      less \
      nano \
      openssl \
      procps-ng \
      psmisc \
      sudo \
      systemd \
      xdg-user-dirs \
      xdg-utils \
 && dnf clean all \
 && rm -rf /var/cache/dnf

RUN useradd -m -s /bin/bash -G wheel liwduser \
 && usermod -L liwduser \
 && chown -R liwduser:liwduser /home/liwduser

RUN printf '%s\n' \
      '#!/bin/sh' \
      'unset WAYLAND_DISPLAY' \
      'export GDK_BACKEND=x11' \
      'systemctl --user unset-environment WAYLAND_DISPLAY 2>/dev/null' \
      'systemctl --user set-environment GDK_BACKEND=x11 2>/dev/null' \
      'exec startxfce4' \
      > /usr/libexec/xrdp/startwm.sh \
 && cp /usr/libexec/xrdp/startwm.sh /etc/xrdp/startwm.sh \
 && chmod +x /usr/libexec/xrdp/startwm.sh /etc/xrdp/startwm.sh \
 && sed -i 's/^autorun=.*/autorun=Xorg/' /etc/xrdp/xrdp.ini \
 && systemctl disable xrdp xrdp-sesman || true \
 && systemctl mask NetworkManager ModemManager firewalld || true

COPY fonts/ /usr/share/fonts/truetype/jetbrains-mono/
RUN chmod 644 /usr/share/fonts/truetype/jetbrains-mono/*.ttf \
 && fc-cache -f >/dev/null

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

RUN rm -rf /root/.cache/* /tmp/* /var/log/* /var/tmp/* \
 && : > /etc/machine-id \
 && rm -f /var/lib/dbus/machine-id /etc/hostname; rm -f /etc/resolv.conf || true \
 && mkdir -p /var/lib/dbus && ln -sf /etc/machine-id /var/lib/dbus/machine-id \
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
