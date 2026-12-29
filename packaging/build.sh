#!/usr/bin/env bash
# Builds a package of the program: an AppImage for Linux, or a folder in a .zip for Windows.
# Why in a container: the Linux program runs on any system with the C library of the one it is built on, or a newer one;
# and the Windows one is cross-built, so both can be made and tried on one machine. The release workflow runs this too.
#   docker run --rm -v "$PWD:/src" -w /src ubuntu:22.04 packaging/build.sh VERSION linux
#   docker run --rm -v "$PWD:/src" -w /src ubuntu:24.04 packaging/build.sh VERSION windows
# Output: build-release/dist. build-release/SYSTEM keeps SDL, Rust and what was compiled, for the next time.
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1:?usage: packaging/build.sh VERSION linux|windows} system=${2:?usage: packaging/build.sh VERSION linux|windows}
version=${version#v}  # (a tag)
rust=1.100.1 sdl=3.4.22 appimage=20251108
appimage_sha=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
sdl_url=https://github.com/libsdl-org/SDL/releases/download/release-$sdl
root=$PWD work=$PWD/build-release/$system dist=$PWD/build-release/dist
mkdir -p "$work" "$dist"

export DEBIAN_FRONTEND=noninteractive
packages=(ca-certificates curl git cmake ninja-build pkg-config file xz-utils)
if [ "$system" = windows ]; then
    packages+=(gcc libc6-dev g++-mingw-w64-x86-64-posix zip)
else
    packages+=(g++ libx11-dev libxext-dev libxrandr-dev libxcursor-dev libxi-dev libxfixes-dev libxss-dev libxtst-dev
        libxkbcommon-dev libwayland-dev libdecor-0-dev libegl-dev libgl-dev libgbm-dev libdrm-dev libasound2-dev
        libpulse-dev libpipewire-0.3-dev libdbus-1-dev libudev-dev squashfs-tools)  # (SDL loads them as it runs)
fi
apt-get update -qq
apt-get install -qq -y --no-install-recommends "${packages[@]}" > /dev/null

export CARGO_HOME=$work/cargo RUSTUP_HOME=$work/rustup PATH=$work/cargo/bin:$PATH CMAKE_GENERATOR=Ninja
[ -x "$CARGO_HOME/bin/rustup" ] ||
    curl -fsSL https://sh.rustup.rs | sh -s -- -y -q --no-modify-path --profile minimal --default-toolchain "$rust" > /dev/null
rustup -q default "$rust"
# The owner outside is not the container's
git config --global --add safe.directory '*'

deps=$work/sdl-$sdl
if [ ! -d "$deps" ]; then
    rm -rf "$work/src"; mkdir -p "$work/src"
    if [ "$system" = windows ]; then
        curl -fsSL "$sdl_url/SDL3-devel-$sdl-mingw.tar.gz" | tar xz -C "$work/src"
        mv "$work/src/SDL3-$sdl/x86_64-w64-mingw32" "$deps"
    else
        curl -fsSL "$sdl_url/SDL3-$sdl.tar.gz" | tar xz -C "$work/src"
        cmake -S "$work/src/SDL3-$sdl" -B "$work/src/build" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$work/sdl" \
            -DCMAKE_INSTALL_LIBDIR=lib -DSDL_TESTS=OFF -DSDL_TEST_LIBRARY=OFF -DSDL_STATIC=OFF > "$work/sdl.log"
        ninja -C "$work/src/build" install >> "$work/sdl.log"
        mv "$work/sdl" "$deps"
    fi
    rm -rf "$work/src"
fi
export CMAKE_PREFIX_PATH=$deps CARGO_TARGET_DIR=$work/target LO12_VERSION=$version
target=x86_64-unknown-linux-gnu
if [ "$system" = windows ]; then
    target=x86_64-pc-windows-gnu
    rustup -q target add "$target"
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix
    export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc-posix CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++-posix
fi
RUSTFLAGS="-L native=$deps/lib -C target-cpu=x86-64-v3" LIBRARY_PATH=$deps/lib \
    cargo build --release --locked -p lo12-game --target "$target"
stamp=$(cargo run -q --release --locked -p lo12 -- stamp)
built=$CARGO_TARGET_DIR/$target/release

name=lo12-recomp-$version
folder=$work/$name; rm -rf "$folder"; mkdir -p "$folder"
cp LICENSE CHANGELOG.md packaging/THIRD_PARTY_NOTICES.txt "$folder"
# The launcher knows that the game is ready by the library of this version
sed "s#\"{data}/game/sys/main.dol\"#&, \"{data}/code/$stamp.code\"#" recomplauncher.json > "$folder/recomplauncher.json"
grep -q "$stamp" "$folder/recomplauncher.json"

mkdir "$folder/licences"
# (recomp-menu is a submodule of recomp-wii, in the copy of it that cargo has)
menu=$(cargo metadata --locked --format-version 1 | grep -o '"manifest_path":"[^"]*/git/checkouts/[^"]*/crates/menu/Cargo.toml"' | cut -d'"' -f4)
menu=${menu%/crates/menu/Cargo.toml}/third_party/recomp-menu
cp "$menu/LICENSE" "$folder/licences/recomp-menu.txt"
cp "$menu/fonts/LICENSE-Nunito.txt" "$folder/licences/Nunito.txt"
cp "$menu/third_party/imgui/LICENSE.txt" "$folder/licences/imgui.txt"
cp docs/licences/*.txt "$folder/licences"
cargo tree --locked -p lo12-game --target "$target" -e normal --prefix none -f '{p}|{l}' | sed 's/ (.*)|/|/; s/ (\*)$//' | sort -u |
    while IFS='|' read -r crate licence; do
        source=$(echo "$CARGO_HOME"/registry/src/*/"${crate/ v/-}")
        [ -d "$source" ] || continue  # (ours)
        printf '\n==== %s: %s\n' "$crate" "$licence"
        find "$source" -maxdepth 1 -type f \( -iname 'licen[cs]e*' -o -iname 'copying*' -o -iname 'notice*' \) -exec cat {} +
    done > "$folder/licences/rust.txt"
[ "$(grep -c '^====' "$folder/licences/rust.txt")" -gt 20 ]

if [ "$system" = windows ]; then
    cp "$built/lo12-game.exe" "$deps/bin/SDL3.dll" "$folder"
    x86_64-w64-mingw32-strip "$folder/lo12-game.exe"
    # What of the compiler's own the program asks for goes beside it, and nothing else may be missing
    for _ in 1 2; do
        for library in $(x86_64-w64-mingw32-objdump -p "$folder"/*.exe "$folder"/*.dll | sed -n 's/^\s*DLL Name: //p' | sort -u); do
            [ -e "$folder/$library" ] && continue
            found=$(x86_64-w64-mingw32-g++-posix -print-file-name="$library")
            [ -e "$found" ] || found=/usr/x86_64-w64-mingw32/lib/$library
            if [ -e "$found" ]; then cp "$found" "$folder"; elif [[ $library == lib* ]]; then echo "$library is missing" >&2; exit 1; fi
        done
    done
    x86_64-w64-mingw32-strip --strip-unneeded "$folder"/*.dll  # (libstdc++ alone has 24 MB of debugging symbols)
    cp /usr/share/doc/gcc-mingw-w64-base/copyright "$folder/licences/GCC.txt"
    cp /usr/share/doc/mingw-w64-common/copyright "$folder/licences/mingw-w64.txt"
    (cd "$work" && rm -f "$dist/$name-windows-x86_64.zip" && zip -qr9 "$dist/$name-windows-x86_64.zip" "$name")
else
    cp "$built/lo12-game" "$folder"
    strip "$folder/lo12-game"
    cp -L "$deps/lib/libSDL3.so.0" "$folder"
    ln -s lo12-game "$folder/AppRun"
    cp packaging/icon.svg "$folder/lo12-recomp.svg"
    cp packaging/lo12-recomp.desktop "$folder"
    if ldd "$folder/lo12-game" | grep 'not found'; then exit 1; fi
    # The runtime that opens the image, and the image after it: that is all an AppImage is
    curl -fsSL -o "$work/runtime" "https://github.com/AppImage/type2-runtime/releases/download/$appimage/runtime-x86_64"
    echo "$appimage_sha  $work/runtime" | sha256sum -c --quiet
    mksquashfs "$folder" "$work/image" -noappend -root-owned -comp zstd -quiet > /dev/null
    cat "$work/runtime" "$work/image" > "$dist/$name-linux-x86_64.AppImage"
    chmod +x "$dist/$name-linux-x86_64.AppImage"
fi
cd "$root"
chown -R --reference=. build-release
ls -l "$dist"
