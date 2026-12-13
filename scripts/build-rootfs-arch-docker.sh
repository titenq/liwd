#!/usr/bin/env bash
# LiWD - Arch rootfs on a Linux host with Docker.
#
# Builds the standard Arch GNOME desktop,
# exposed over RDP through GNOME Remote Desktop, and exports it for WSL 2.
#
# Usage, from the root of the liwd project:
#   chmod +x scripts/build-rootfs-arch-docker.sh
#   ./scripts/build-rootfs-arch-docker.sh
#
# Default output: dist/liwd-arch-rolling.tar.gz
# Do not commit that file. Keep it out of Git with dist/ in .gitignore.

set -euo pipefail

OUT="${1:-dist/liwd-arch-rolling.tar.gz}"
IMAGE="${LIWD_ROOTFS_IMAGE:-liwd-rootfs-arch:dev}"
PLATFORM="${LIWD_PLATFORM:-linux/amd64}"
BASE_IMAGE="${LIWD_BASE_IMAGE:-archlinux:latest}"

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
ARG BASE_IMAGE=archlinux:latest
FROM ${BASE_IMAGE}
ENV LANG=en_US.UTF-8
RUN pacman-key --init && pacman-key --populate archlinux \
 && pacman -Syu --noconfirm \
 && pacman -S --noconfirm --needed base sudo systemd dbus iproute2 iputils gnome gnome-remote-desktop xorg-xwayland pipewire wireplumber openssl xdg-user-dirs xdg-utils \
 && useradd -m -G wheel -s /bin/bash liwduser \
 && sed -i 's/^#en_US.UTF-8/en_US.UTF-8/;s/^#pt_BR.UTF-8/pt_BR.UTF-8/;s/^#es_ES.UTF-8/es_ES.UTF-8/' /etc/locale.gen \
 && locale-gen \
 && systemctl disable gdm gnome-remote-desktop || true \
 && systemctl mask systemd-firstboot NetworkManager ModemManager || true \
 && printf '[boot]\nsystemd=true\n[user]\ndefault=liwduser\n' > /etc/wsl.conf \
 && pacman -Scc --noconfirm || true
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
