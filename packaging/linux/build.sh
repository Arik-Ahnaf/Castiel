#!/usr/bin/env bash
# Builds the Arch package and the AppImage into `dist`. See PACKAGING.md.
#
#   packaging/linux/build.sh [arch|appimage]    (both without an argument)
set -euo pipefail

cd "$(dirname "$0")/../.."
root=$PWD
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p dist

if ! compgen -G 'assets/fonts/[Ll]ovelo*' > /dev/null; then
  echo 'Warning: Lovelo is not in assets/fonts, so it will not be built into the app.' >&2
fi

arch_package() {
  # Rust from rustup isn't a pacman package, so don't check the dependencies then.
  local check=()
  pacman -T cargo > /dev/null || check=(--nodeps)
  (
    cd packaging/linux
    BUILDDIR=$root/target/makepkg PKGDEST=$root/dist makepkg --force --cleanbuild "${check[@]}"
  )
}

# Downloads a file unless it is there already, and checks it.
download() {
  local url=$1 sum=$2 file=$3
  [[ -f $file ]] || curl -fL --retry 3 -o "$file" "$url"
  sha256sum --check --quiet <<< "$sum  $file"
}

appimage() {
  local work=$root/target/appimage
  local app=$work/AppDir
  local cargo_home=${CARGO_HOME:-$HOME/.cargo}
  mkdir -p "$work"

  # Programs don't run with an older glibc than they were built with, so use an older system.
  cargo fetch --locked --target x86_64-unknown-linux-gnu
  docker build -t castiel-appimage - <<'DOCKERFILE'
FROM ubuntu:22.04
RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev && rm -rf /var/lib/apt/lists/*
DOCKERFILE
  docker run --rm --network none --user "$(id -u):$(id -g)" \
    -v "$(rustc --print sysroot):/rust:ro" \
    -v "$cargo_home/registry:/cargo/registry" \
    -v "$root:/castiel:ro" \
    -v "$work:/work" \
    -w /castiel \
    -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/work/target \
    -e PATH=/rust/bin:/usr/bin:/bin \
    castiel-appimage cargo build --frozen --release

  rm -rf "$app"
  install -Dm755 "$work/target/release/castiel" -t "$app/usr/bin"
  install -Dm644 packaging/linux/castiel.desktop -t "$app/usr/share/applications"
  install -Dm644 assets/icons/logo.svg "$app/usr/share/icons/hicolor/scalable/apps/castiel.svg"
  install -Dm644 assets/icons/logo.png "$app/usr/share/icons/hicolor/256x256/apps/castiel.png"
  install -Dm644 LICENSE -t "$app/usr/share/licenses/castiel"
  install -Dm644 assets/fonts/open/OFL.txt "$app/usr/share/licenses/castiel/FONT-LICENSES.txt"
  ln -s usr/bin/castiel "$app/AppRun"
  ln -s usr/share/applications/castiel.desktop "$app/castiel.desktop"
  ln -s usr/share/icons/hicolor/256x256/apps/castiel.png "$app/castiel.png"

  local releases=https://github.com/AppImage
  download "$releases/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage" \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 "$work/appimagetool"
  download "$releases/type2-runtime/releases/download/20251108/runtime-x86_64" \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d "$work/runtime"
  chmod +x "$work/appimagetool"
  ARCH=x86_64 "$work/appimagetool" --appimage-extract-and-run --no-appstream \
    --runtime-file "$work/runtime" "$app" "dist/castiel-$version-x86_64.AppImage"
}

case ${1:-all} in
  arch) arch_package ;;
  appimage) appimage ;;
  all) arch_package && appimage ;;
  *) echo "Usage: $0 [arch|appimage]" >&2; exit 2 ;;
esac
