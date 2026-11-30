#!/bin/sh
# install-vtium.sh in containers: --supported per distribution (no network), and
# a real install on Debian 13 and Ubuntu 24.04 from a local "TetronOS release"
# (the vtium .deb and SHA256SUMS served through a curl stand-in; apt fetches the
# vtium package's dependencies, so this part needs network), then --check, the
# config it writes, a re-run that keeps the file, a refused bad checksum, and the
# suite's plan choosing vtium.
# Usage: tests/install-sh/install_vtium.test.sh VTIUM_DEB
#   VTIUM_DEB  the vtium .deb (tetron-os packaging/out/vtium_*_amd64.deb or the
#              TetronOS release asset). Needs docker.
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
command -v docker >/dev/null 2>&1 || { echo "SKIP: no docker"; exit 0; }
DEB="$(cd "$(dirname "${1:?usage: install_vtium.test.sh VTIUM_DEB}")" && pwd)/$(basename "$1")"
fail=0
run() { # run IMAGE NETWORK SCRIPT
  docker run --rm --network "$2" -v "$ROOT:/src:ro" -v "$DEB:/deb/vtium.deb:ro" -i "$1" bash -s <<IN || fail=1
set -eu
ok() { if eval "\$2"; then echo "PASS $1: \$1"; else echo "FAIL $1: \$1"; echo "\$out" | tail -15 | sed 's/^/    /'; echo x >> /tmp/fail; fi; }
$3
[ ! -s /tmp/fail ]
IN
}
SUPPORTED='out="$(bash /src/install-vtium.sh --supported 2>&1)"; rc=$?'

run debian:trixie none "set +e; $SUPPORTED; set -e
ok 'supported (Debian 13, glibc 2.41)' '[ \$rc = 0 ] && echo \"\$out\" | grep -q \"^yes (deb)\"'"
run ubuntu:24.04 none "set +e; $SUPPORTED; set -e
ok 'supported (Ubuntu 24.04, glibc 2.39)' '[ \$rc = 0 ]'"
run debian:bookworm none "set +e; $SUPPORTED; set -e
ok 'not supported (Debian 12, glibc 2.36): exit 2 and why' '[ \$rc = 2 ] && echo \"\$out\" | grep -q \"glibc 2.39\"'
set +e; out=\"\$(bash /src/install-vtium.sh -y 2>&1)\"; rc=\$?; set -e
ok 'install refuses with exit 2 and points to kmscon' '[ \$rc = 2 ] && echo \"\$out\" | grep -q install-kmscon.sh'"
run fedora:latest none "set +e; $SUPPORTED; set -e
ok 'not supported (Fedora): exit 2' '[ \$rc = 2 ]'"

# A real install: the "release" is a folder with the .deb and its SHA256SUMS.
INSTALL='
apt-get update -qq >/dev/null && apt-get install -y -qq curl ca-certificates ncurses-bin >/dev/null
mkdir -p /rel && cp /deb/vtium.deb /rel/vtium_0.1.0.alpha.12-1tetronos1_amd64.deb
(cd /rel && sha256sum vtium_*.deb > SHA256SUMS)
real="$(command -v curl)"
cat > /usr/local/bin/curl <<C
#!/bin/sh
for a; do url="\$a"; done
case "\$url" in file://*) cat "\${url#file://}" ;; *) exec $real "\$@" ;; esac
C
chmod +x /usr/local/bin/curl
export TETRON_OS_RELEASE_URL=file:///rel
set +e; out="$(bash /src/install-vtium.sh -y 2>&1)"; rc=$?; set -e
ok "install from the release .deb, SHA256 checked" "[ \$rc = 0 ] && echo \"\$out\" | grep -q \"SHA256 ok\" && command -v vtium >/dev/null"
ok "vtium.conf written, accepted by vtium check-config" "head -1 /etc/vtium/vtium.conf | grep -q \"managed by install-vtium.sh\" && vtium check-config --no-devices /etc/vtium/vtium.conf >/dev/null 2>&1"
ok "vtium.conf: DejaVu 14 at 72 DPI, allow-window-ops, agetty login" "grep -qx font-size=14 /etc/vtium/vtium.conf && grep -qx display-dpi=72 /etc/vtium/vtium.conf && grep -qx allow-window-ops /etc/vtium/vtium.conf && grep -q \"^login=/sbin/agetty\" /etc/vtium/vtium.conf"
ok "the TetronOS vtium build keeps touchpad-tap" "grep -qx touchpad-tap /etc/vtium/vtium.conf"
ok "batch.conf activates DejaVu Sans Mono and keeps vtium fonts" "grep -qx /usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf /etc/vtium/batch.conf && grep -q /usr/share/vtium/ /etc/vtium/batch.conf"
set +e; out="$(bash /src/install-vtium.sh --check 2>&1)"; rc=$?; set -e
ok "--check passes" "[ \$rc = 0 ] && echo \"\$out\" | grep -q \"terminfo xterm-vtium\""
n="$(grep -c DejaVuSansMono.ttf /etc/vtium/batch.conf)"
bash /src/install-vtium.sh -y >/dev/null 2>&1
ok "a re-run adds nothing twice" "[ \$(grep -c DejaVuSansMono.ttf /etc/vtium/batch.conf) = $n ]"
sed -i 1d /etc/vtium/vtium.conf; echo "# mine" >> /etc/vtium/vtium.conf
set +e; out="$(bash /src/install-vtium.sh -y 2>&1)"; set -e
ok "a vtium.conf the admin owns is kept" "grep -qx \"# mine\" /etc/vtium/vtium.conf && echo \"\$out\" | grep -q \"was not written by this script\""
sed -i "/allow-window-ops/d" /etc/vtium/vtium.conf
set +e; out="$(bash /src/install-vtium.sh --check 2>&1)"; rc=$?; set -e
ok "--check reports allow-window-ops off" "[ \$rc = 1 ] && echo \"\$out\" | grep -q \"allow-window-ops is off\""
dpkg --purge --force-all vtium >/dev/null 2>&1 || true   # its prerm needs a running systemd
(cd /rel && echo "0000000000000000000000000000000000000000000000000000000000000000  vtium_0.1.0.alpha.12-1tetronos1_amd64.deb" > SHA256SUMS)
set +e; out="$(bash /src/install-vtium.sh -y 2>&1)"; rc=$?; set -e
ok "a bad checksum is refused, nothing installed" "[ \$rc != 0 ] && echo \"\$out\" | grep -q \"SHA256 mismatch\" && [ ! -e /usr/bin/vtium ] && ! dpkg -s vtium >/dev/null 2>\&1"
out="$(bash /src/install-tetron-wm-suite.sh -y --dry-run --no-themes --no-config --no-wm --size minimal --profile console 2>&1 | grep plan)"
ok "suite: console profile picks vtium here" "echo \"\$out\" | grep -q \"console_program=vtium kmscon=y console=y\""
out="$(bash /src/install-tetron-wm-suite.sh -y --dry-run --no-themes --no-config --no-wm --size minimal --profile console --kmscon 2>&1 | grep plan)"
ok "suite: --kmscon keeps kmscon" "echo \"\$out\" | grep -q \"console_program=kmscon\""
'
run debian:trixie bridge "$INSTALL"
run ubuntu:24.04 bridge "$INSTALL"
[ "$fail" = 0 ] && echo "ALL PASS" || { echo "SOME FAILED"; exit 1; }
