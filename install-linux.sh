#!/bin/sh
# Build in this checkout, without changing system packages.
set -eu
cd "$(dirname "$0")"
for tool in git cargo rustc pkg-config; do
    command -v "$tool" >/dev/null || { echo "Outil requis · $tool" >&2; exit 1; }
done
pkg-config --exists gtk4 || { echo "Installer les en-têtes GTK4" >&2; exit 1; }
pkg-config --exists gtksourceview-5 || { echo "Installer les en-têtes GtkSourceView 5 (gtksourceview5-devel)" >&2; exit 1; }
revision=d09cd3552e54145194d6af3f4f6ef7293be5d0ce
if [ ! -e vendor/butano ]; then
    git clone --no-checkout https://github.com/GValiente/butano.git vendor/butano
    git -C vendor/butano checkout --detach "$revision"
fi
if [ "$(git -C vendor/butano rev-parse HEAD)" != "$revision" ]; then
    echo "Révision Butano attendue · $revision. Copie existante conservée." >&2
    exit 1
fi
if [ -z "${DEVKITARM:-}${WONDERFUL_TOOLCHAIN:-}" ]; then
    image=$(cat devkitarm.lock)
    podman image exists "$image" || podman pull "$image"
fi
cargo build --locked
./atelier-gba --doctor
echo "Atelier GBA prêt · ./atelier-gba"
