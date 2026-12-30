#!/bin/sh
set -eu

target=x86_64-pc-windows-msvc
out=${1:?Specify an output directory}
mkdir -p "$out/licenses"
out=$(cd "$out" && pwd)
toolchain=$(cargo xwin env --target "$target" | sed -n 's/^export CMAKE_TOOLCHAIN_FILE_x86_64_pc_windows_msvc=\(.*\);$/\1/p')
test -f "$toolchain"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"

fetch() {
    file=${1##*/}
    curl -fsSL --retry 2 "$1" -o "$file"
    printf '%s  %s\n' "$2" "$file" | sha256sum -c -
    tar xf "$file"
}

fetch https://github.com/libarchive/libarchive/releases/download/v3.8.12/libarchive-3.8.12.tar.xz \
    eee4c0cd98fd69ca77fa1d8aaca8fc5ecbb93551f3f577ab4fa81cee86faa950
fetch https://github.com/tukaani-project/xz/releases/download/v5.8.5/xz-5.8.5.tar.xz \
    753b33d20371fc0765e202763ef7771000b255fcb0b73951cf8c2baa86be47d2
fetch https://github.com/madler/zlib/releases/download/v1.3.2/zlib-1.3.2.tar.xz \
    d7a0654783a4da529d1bb793b7ad9c3318020af77667bcae35f95d0e42a792f3
fetch https://sourceware.org/pub/bzip2/bzip2-1.0.8.tar.gz \
    ab5a03176ee106d3f0fa90e381da478ddae405918153cca248e682cd0c4a2269
fetch https://github.com/meta/zstd/releases/download/v1.6.0/zstd-1.6.0.tar.gz \
    2ba599ae2a257976278e7e71e998433a387bfd18aa7b78678229fd5d84f5e9b8

# Build the codecs into archive.dll so the ZIP needs no extra codec DLLs.
configure() {
    src=$1
    shift
    cmake -G Ninja -S "$src" -B "$src/build-win" -DCMAKE_TOOLCHAIN_FILE="$toolchain" \
        -DCMAKE_BUILD_TYPE=Release -DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded \
        -DCMAKE_INSTALL_PREFIX="$tmp/deps" -DCMAKE_FIND_ROOT_PATH="$tmp/deps" \
        -DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=ONLY -DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=ONLY \
        -DCMAKE_FIND_ROOT_PATH_MODE_PACKAGE=ONLY "$@"
}
codec() {
    configure "$@" -DBUILD_SHARED_LIBS=OFF
    cmake --build "$1/build-win" --target install
}
codec zlib-1.3.2 -DZLIB_BUILD_SHARED=OFF -DZLIB_BUILD_TESTING=OFF
codec xz-5.8.5 -DBUILD_TESTING=OFF -DXZ_TOOL_XZ=OFF -DXZ_TOOL_LZMAINFO=OFF \
    -DXZ_TOOL_LZMADEC=OFF -DXZ_TOOL_XZDEC=OFF -DXZ_DOC=OFF -DXZ_NLS=OFF
codec zstd-1.6.0/build/cmake -DZSTD_BUILD_SHARED=OFF -DZSTD_BUILD_PROGRAMS=OFF -DZSTD_BUILD_TESTS=OFF
cat > bzip2-1.0.8/CMakeLists.txt <<'CMAKE'
cmake_minimum_required(VERSION 3.17)
project(bzip2 C)
add_library(bz2 STATIC blocksort.c huffman.c crctable.c randtable.c compress.c decompress.c bzlib.c)
install(TARGETS bz2 ARCHIVE DESTINATION lib)
install(FILES bzlib.h DESTINATION include)
CMAKE
codec bzip2-1.0.8

configure libarchive-3.8.12 -DZLIB_LIBRARY="$tmp/deps/lib/zs.lib" -DMSVC_USE_STATIC_CRT=ON -DENABLE_TEST=OFF \
    -DENABLE_TAR=OFF -DENABLE_CPIO=OFF -DENABLE_UNZIP=OFF -DENABLE_CAT=OFF \
    -DENABLE_OPENSSL=OFF -DENABLE_WIN32_XMLLITE=OFF -DENABLE_LIBXML2=OFF -DENABLE_EXPAT=OFF -DENABLE_ICONV=OFF
build=libarchive-3.8.12/build-win
for codec in HAVE_ZLIB_H HAVE_LIBBZ2 HAVE_LIBLZMA HAVE_LIBZSTD; do
    grep -q "^#define $codec 1" "$build/config.h" || { echo "Missing $codec" >&2; exit 1; }
done
cmake --build "$build" --target archive
cp -f "$build/bin/archive.dll" "$out/"
cp -f libarchive-3.8.12/COPYING "$out/licenses/libarchive.txt"
# COPYING points to two extra UC Regents notices in these source files.
for source in archive_read_support_filter_compress archive_write_add_filter_compress; do
    sed '/^#include/,$d' "libarchive-3.8.12/libarchive/$source.c" > "$out/licenses/$source.txt"
    grep -q "Regents" "$out/licenses/$source.txt" || { echo "Missing notice in $source" >&2; exit 1; }
done
cp -f xz-5.8.5/COPYING.0BSD "$out/licenses/liblzma.txt"
cp -f zlib-1.3.2/LICENSE "$out/licenses/zlib.txt"
cp -f bzip2-1.0.8/LICENSE "$out/licenses/bzip2.txt"
cp -f zstd-1.6.0/LICENSE "$out/licenses/zstd.txt"
