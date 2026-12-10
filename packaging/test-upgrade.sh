#!/bin/sh
# Upgrade test (WMDEB-012): what users have now -> the given debs, in a clean
# container. Installs the published packages of the same names from the
# tetronos apt repo (those that exist there; no Recommends), then installs the
# given debs over them with apt, as an upgrade does, and checks:
# - apt and dpkg succeed (a file that moved between packages without Breaks and
#   Replaces stops dpkg with "trying to overwrite");
# - every file each given deb ships is owned by that package afterwards.
# Nothing here names a package's files, so any future move is covered.
# Usage: packaging/test-upgrade.sh [-i IMAGE] DEB...
set -eu
image="debian:trixie"
[ "${1:-}" = "-i" ] && { image="$2"; shift 2; }
[ $# -ge 1 ] || { echo "usage: $0 [-i image] deb..." >&2; exit 2; }
mounts=""; n=0
for d in "$@"; do
  n=$((n + 1)); abs="$(cd "$(dirname "$d")" && pwd)/$(basename "$d")"
  mounts="$mounts -v $abs:/debs/$n.deb:ro"
done
echo "== $image: upgrade to $*"
# shellcheck disable=SC2086
docker run --rm $mounts "$image" sh -c '
set -e
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq >/dev/null 2>&1
apt-get install -y -qq ca-certificates curl >/dev/null 2>&1
curl -fsSLo /usr/share/keyrings/tetronos-archive-keyring.gpg https://tetronos.github.io/apt/tetronos-archive-keyring.gpg
curl -fsSLo /etc/apt/sources.list.d/tetronos.sources https://tetronos.github.io/apt/tetronos.sources
apt-get update -qq >/dev/null 2>&1
old=""
for d in /debs/*.deb; do
  p="$(dpkg-deb -f "$d" Package)"
  apt-cache show "$p" >/dev/null 2>&1 && old="$old $p"
done
[ -n "$old" ] || { echo "FAIL: none of the packages is published, nothing to upgrade from"; exit 1; }
if ! apt-get install -y -qq --no-install-recommends $old >/tmp/old.log 2>&1; then
  tail -20 /tmp/old.log; echo "FAIL: installing the published$old"; exit 1
fi
for p in $old; do echo "  from $p $(dpkg-query -W -f "\${Version}" "$p")"; done
if ! apt-get install -y -qq --no-install-recommends /debs/*.deb >/tmp/new.log 2>&1; then
  tail -20 /tmp/new.log; echo "FAIL: upgrade"; exit 1
fi
fail=0
for d in /debs/*.deb; do
  p="$(dpkg-deb -f "$d" Package)"
  echo "  to   $p $(dpkg-query -W -f "\${Version}" "$p")"
  for f in $(dpkg-deb -c "$d" | awk "\$1 !~ /^d/ {sub(/^\\./, \"\", \$6); print \$6}"); do
    owner="$(dpkg -S "$f" 2>/dev/null | cut -d: -f1)"
    case ", $owner," in *", $p,"*) ;; *) echo "  FAIL $f owned by [$owner], not $p"; fail=1 ;; esac
  done
done
[ "$fail" = 0 ] || exit 1
echo "ALL PASS"
'
