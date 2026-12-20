#!/usr/bin/env bash
# Assemble the amd64 CLI and GUI in a single package after both release builds.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(target/release/netdoctor --version | awk '{print $2}')
output=${1:-"NetDoctor-$version-linux-amd64.deb"}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
pkg="$tmp/package"
dpkg-deb -R "desktop/src-tauri/target/release/bundle/deb/NetDoctor_${version}_amd64.deb" "$pkg"
test -x "$pkg/usr/bin/netdoctor-desktop"
install -m 0755 target/release/netdoctor "$pkg/usr/bin/netdoctor"
install -Dm 0644 LICENSE "$pkg/usr/share/doc/net-doctor/copyright"
size=$(du -sk "$pkg/usr" | cut -f1)
cat >"$pkg/DEBIAN/control" <<EOF
Package: net-doctor
Version: $version
Architecture: amd64
Installed-Size: $size
Maintainer: NetDoctor contributors
Section: net
Priority: optional
Depends: libc6 (>= 2.39), libwebkit2gtk-4.1-0, libgtk-3-0t64 | libgtk-3-0, curl, iproute2, iputils-ping, procps, libc-bin
Recommends: bind9-dnsutils
Suggests: nftables, network-manager, systemd-resolved
Description: Network diagnostics for the desktop and terminal
 Check DNS, routes, TCP, HTTPS, connection quality and more.
 Includes a graphical app, terminal dashboard and command-line reports.
EOF
(cd "$pkg" && find usr -type f -print0 | sort -z | xargs -0 md5sum > DEBIAN/md5sums)
dpkg-deb --root-owner-group --build "$pkg" "$output"
