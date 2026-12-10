#!/bin/sh
# Build locally; only APT installs files on the target host.
set -eu
cd -- "$(dirname -- "$0")/.."
project="$PWD"
package=netns-proxy-gui
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
arch=$(dpkg --print-architecture)
tun_version=v2.7.0

case "$arch" in
    amd64) digest=a612baa287a3b6de6221f74fd02b442a50888508227ecf51e1288a5ccbb77381; machine='Advanced Micro Devices X86-64' ;;
    arm64) digest=3931476c9cfa8fa236d23aeaf36767df0eb27cc11ecaab699faba57744450f49; machine=AArch64 ;;
    *) echo "unsupported build architecture: $arch" >&2; exit 1 ;;
esac

tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
trap 'exit 1' HUP INT TERM
asset="tun2socks-linux-$arch.zip"
url="https://github.com/xjasonlyu/tun2socks/releases/download/$tun_version/$asset"
archive=${TUN2SOCKS_ARCHIVE:-$tmp/$asset}
if [ -z "${TUN2SOCKS_ARCHIVE:-}" ]; then
    curl --fail --location --silent --show-error --retry 2 --connect-timeout 10 \
        --max-time 480 "$url" -o "$archive"
fi
printf '%s  %s\n' "$digest" "$archive" | sha256sum --check --status || {
    echo "SHA-256 mismatch or missing upstream archive: $archive" >&2; exit 1;
}
unzip -p "$archive" "tun2socks-linux-$arch" > "$tmp/tun2socks"

if [ "$#" -eq 0 ]; then
    cargo build --locked --release
    gui=target/release/netns-proxy-gui
elif [ "$#" -eq 1 ]; then
    gui=$1
else
    echo "Usage: $0 [path-to-prebuilt-gui-binary]" >&2; exit 1
fi
for binary in "$gui" "$tmp/tun2socks"; do
    LC_ALL=C readelf -h "$binary" | grep -Fq "$machine" || {
        echo "not an ELF binary for $arch: $binary" >&2; exit 1;
    }
done

root="$tmp/package"
lib="$root/usr/lib/$package"
doc="$root/usr/share/doc/$package"
install -Dm0755 "$gui" "$root/usr/bin/$package"
strip --strip-unneeded "$root/usr/bin/$package"
install -Dm0755 backend/netns-proxy "$lib/netns-proxy"
install -Dm0644 backend/dns-relay.py "$lib/dns-relay.py"
install -Dm0644 backend/probe-service.py "$lib/probe-service.py"
install -Dm0644 backend/capture.py "$lib/capture.py"
install -Dm0755 "$tmp/tun2socks" "$lib/tun2socks"
install -Dm0644 "packaging/$package.desktop" "$root/usr/share/applications/$package.desktop"
install -Dm0644 "packaging/$package.svg" "$root/usr/share/icons/hicolor/scalable/apps/$package.svg"
install -Dm0644 packaging/tun2socks.LICENSE "$doc/tun2socks.LICENSE"
printf 'Bundled: xjasonlyu/tun2socks %s (MIT)\nSource and release: %s\nSHA-256: %s\n' \
    "$tun_version" "$url" "$digest" > "$doc/tun2socks.version"

# Derive the minimum versions from the actual GUI ELF and the build host's packages.
mkdir -p "$tmp/shlibs/debian"
printf 'Source: %s\n\nPackage: %s\nArchitecture: any\nDescription: Network namespace proxy GUI\n' \
    "$package" "$package" > "$tmp/shlibs/debian/control"
shlibs=$(cd "$tmp/shlibs" && dpkg-shlibdeps -O -e"$root/usr/bin/$package")
shlibs=${shlibs#shlibs:Depends=}
[ -n "$shlibs" ] || { echo 'could not determine GUI shared library dependencies' >&2; exit 1; }

mkdir -p "$root/DEBIAN" "$project/dist"
size=$(du -sk "$root/usr" | awk '{print $1}')
cat > "$root/DEBIAN/control" <<EOF
Package: $package
Version: $version
Architecture: $arch
Section: net
Priority: optional
Maintainer: Netns Proxy GUI maintainers <netns-proxy-gui@localhost>
Installed-Size: $size
Depends: $shlibs, ca-certificates, python3, python3-gi, gir1.2-glib-2.0, iproute2, nftables, socat, curl, pkexec, polkitd, systemd, util-linux, procps, libfontconfig1, libvulkan1, libegl1, libwayland-client0
Recommends: mesa-vulkan-drivers, fonts-noto-cjk, xterm
Description: Manage application network namespaces through local SOCKS5 proxies
 Create isolated application routes using TUN, tun2socks, and a local
 SOCKS5 proxy. Supports choosing an installed desktop application per profile.
EOF
output="$project/dist/${package}_${version}_${arch}.deb"
dpkg-deb --root-owner-group -Zxz -z3 --build "$root" "$tmp/result.deb"
mv -f -- "$tmp/result.deb" "$output"
printf '%s\n' "$output"
