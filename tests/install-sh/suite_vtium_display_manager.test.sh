#!/bin/sh
# WMINST-016. The suite and a display manager: vtium enabled at boot next to a display manager,
# with a unit that orders Before=display-manager.service, hangs a boot with a splash
# screen. Checked in a Debian 13 container (no network) with a systemctl stand-in
# that answers from files: /stub/dm (the display manager unit, empty for none) and
# /stub/unit (the text of vtium@.service).
#   --repair removes the vtium boot links when the unit hangs, keeps them when the
#   unit is fixed or no display manager is enabled, and points a full screen helper
#   whose tetron-wm moved at the binary of now.
#   --console refuses vtium when the boot would hang, and the default VT is 2 next
#   to a display manager (it keeps VT 1), 1 without one.
#   install-vtium.sh --check reports the hang.
# Usage: tests/install-sh/suite_vtium_display_manager.test.sh. Needs docker.
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
command -v docker >/dev/null 2>&1 || { echo "SKIP: no docker"; exit 0; }
docker run --rm --network none -v "$ROOT:/src:ro" -i debian:trixie bash -s <<'IN'
set -eu
export "USER=root"
fails=0
ok() { if eval "$2"; then echo "PASS: $1"; else echo "FAIL: $1"; echo "$out" | tail -12 | sed 's/^/    /'; fails=$((fails+1)); fi; }
mkdir -p /stub
cat > /usr/local/bin/systemctl <<'S'
#!/bin/sh
case "$*" in
  "show -p Id --value display-manager.service") d="$(cat /stub/dm)"; echo "${d:-display-manager.service}" ;;
  "cat vtium@.service") cat /stub/unit ;;
  is-enabled*) exit 1 ;;
  *) exit 0 ;;
esac
S
chmod +x /usr/local/bin/systemctl
printf '#!/bin/sh\necho vtium 0.1.0\n' > /usr/local/bin/vtium; chmod +x /usr/local/bin/vtium
HANG='[Unit]
After=plymouth-quit-wait.service
Before=getty.target
Before=display-manager.service'
FIXED='[Unit]
After=plymouth-quit-wait.service
Before=getty.target'
W=/etc/systemd/system
links() {
  mkdir -p $W/getty.target.wants
  ln -sf /usr/lib/systemd/system/vtium@.service $W/getty.target.wants/vtium@tty1.service
  ln -sf /usr/lib/systemd/system/vtium@.service $W/autovt@tty1.service
}
repair() { out="$(bash /src/install-tetron-wm-suite.sh --repair 2>&1)"; }

echo lightdm.service > /stub/dm; echo "$HANG" > /stub/unit; links; repair
ok "--repair: hang-prone unit + lightdm: boot links removed" "[ ! -e $W/getty.target.wants/vtium@tty1.service ] && [ ! -e $W/autovt@tty1.service ] && echo \"\$out\" | grep -q 'no longer starts at boot'"

echo lightdm.service > /stub/dm; echo "$FIXED" > /stub/unit; links; repair
ok "--repair: fixed unit + lightdm: links kept" "[ -L $W/getty.target.wants/vtium@tty1.service ] && [ -L $W/autovt@tty1.service ] && echo \"\$out\" | grep -q 'nothing to repair'"

: > /stub/dm; echo "$HANG" > /stub/unit; links; repair
ok "--repair: no display manager: links kept" "[ -L $W/getty.target.wants/vtium@tty1.service ] && echo \"\$out\" | grep -q 'nothing to repair'"

printf '#!/bin/sh\n' > /usr/local/bin/tetron-wm; chmod +x /usr/local/bin/tetron-wm
printf '# managed by install-tetron-wm-suite.sh\n[Service]\nExecStart=/usr/bin/tetron-wm fullscreen-waiter --vt 9\n' > $W/tetron-wm-fullscreen.service
: > /stub/dm; repair
ok "--repair: full screen helper follows tetron-wm to /usr/local/bin" "grep -qx 'ExecStart=/usr/local/bin/tetron-wm fullscreen-waiter --vt 9' $W/tetron-wm-fullscreen.service"
repair
ok "--repair: a helper whose binary exists is left alone" "echo \"\$out\" | grep -q 'nothing to repair'"
rm -f $W/tetron-wm-fullscreen.service

# The console step alone: no tetron-wm, apps, themes or console program install.
console() { out="$(bash /src/install-tetron-wm-suite.sh -y --size minimal --no-wm --no-config --no-themes --no-services --console-program vtium --no-kmscon --console --no-autostart --no-fullscreen "$@" 2>&1)" || true; }
rm -rf $W/getty.target.wants $W/autovt@tty*.service
echo lightdm.service > /stub/dm; echo "$HANG" > /stub/unit; console
ok "--console: hang-prone unit + lightdm: vtium refused, not enabled" "echo \"\$out\" | grep -q 'Not making vtium the login console' && echo \"\$out\" | grep -q 'finished with problems: console'"
echo lightdm.service > /stub/dm; echo "$FIXED" > /stub/unit; console
ok "--console: fixed unit + lightdm: vtium set up on tty2" "echo \"\$out\" | grep -q 'tty2 is set' && ! echo \"\$out\" | grep -q 'Not making vtium'"
echo lightdm.service > /stub/dm; console --dry-run
ok "default VT 2 next to a display manager" "echo \"\$out\" | grep -q ' vt=2 '"
: > /stub/dm; console --dry-run
ok "default VT 1 without one" "echo \"\$out\" | grep -q ' vt=1 '"

echo lightdm.service > /stub/dm; echo "$HANG" > /stub/unit; links
out="$(bash /src/install-vtium.sh --check 2>&1)" || true
ok "install-vtium.sh --check: reports the boot hang and --repair" "echo \"\$out\" | grep -q 'FAIL  boot hang: vtium@tty1.service' && echo \"\$out\" | grep -q -- '--repair'"

[ "$fails" = 0 ]
IN
