#!/bin/sh
# WMINST-017. The suite's console layout: the console on tty3, tty1 left to getty (the
# rescue login), vtium on F4 and F5 by per-instance links, the switch unit that shows
# tty3 at boot, autologin only on request and in the drop-in `tetron-wm console
# autologin` writes, the move of a console set up on another VT, and --uninstall.
# Checked in a Debian 13 container (no network) with a systemctl stand-in that logs
# every call to /stub/calls and answers is-enabled from /stub/enabled.
# Usage: tests/install-sh/suite_console_layout.test.sh. Needs docker.
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
command -v docker >/dev/null 2>&1 || { echo "SKIP: no docker"; exit 0; }
docker run --rm --network none -v "$ROOT:/src:ro" -i debian:trixie bash -s <<'IN'
set -eu
export "USER=root" SHELL=/bin/bash
fails=0
ok() { if eval "$2"; then echo "PASS: $1"; else echo "FAIL: $1"; echo "$out" | tail -15 | sed 's/^/    /'; echo "    calls:"; sed 's/^/      /' /stub/calls 2>/dev/null | tail -15; fails=$((fails+1)); fi; }
mkdir -p /stub
cat > /usr/local/bin/systemctl <<'S'
#!/bin/sh
echo "$*" >> /stub/calls
case "$*" in
  "show -p Id --value display-manager.service") echo display-manager.service ;;
  "cat vtium@.service") printf '[Unit]\nAfter=plymouth-quit-wait.service\n' ;;
  is-enabled*) grep -qx "${2%.service}" /stub/enabled 2>/dev/null ;;
  *) exit 0 ;;
esac
S
chmod +x /usr/local/bin/systemctl
printf '#!/bin/sh\necho vtium 0.1.0\n' > /usr/local/bin/vtium; chmod +x /usr/local/bin/vtium
printf '#!/bin/sh\n' > /usr/local/bin/tetron-wm; chmod +x /usr/local/bin/tetron-wm
W=/etc/systemd/system
reset() { rm -rf /stub/calls /stub/enabled $W/* /root/.config/tetron-wm /root/.bash_profile; mkdir -p $W; }
suite() { out="$(bash /src/install-tetron-wm-suite.sh -y --size minimal --no-wm --no-config --no-themes --no-services --console-program vtium --no-kmscon "$@" 2>&1)" || true; }
called() { grep -qx -- "$1" /stub/calls; }
never() { ! grep -q -- "$1" /stub/calls; }

reset; suite --console --no-autostart
ok "fresh: vtium@tty3 enabled" "called 'enable vtium@tty3'"
ok "fresh: tty1 not touched (rescue getty)" "never 'tty1'"
ok "fresh: switch unit written, enabled, busctl, display manager condition" "grep -q 'SwitchTo u 3' $W/tetron-console-switch-to-tty3.service && grep -qx 'ConditionPathExists=!/etc/systemd/system/display-manager.service' $W/tetron-console-switch-to-tty3.service && called 'enable tetron-console-switch-to-tty3.service'"
ok "fresh: F4 and F5 link to vtium@.service" "[ \"\$(readlink $W/autovt@tty4.service)\" = /usr/lib/systemd/system/vtium@.service ] && [ \"\$(readlink $W/autovt@tty5.service)\" = /usr/lib/systemd/system/vtium@.service ]"
ok "fresh: no template autovt@.service link" "[ ! -e $W/autovt@.service ] && [ ! -L $W/autovt@.service ]"
ok "fresh: no autologin by default" "[ ! -e $W/vtium@tty3.service.d/autologin.conf ]"
ok "fresh: console started, never restarted" "called 'start vtium@tty3' && never 'restart'"
ok "fresh: state vt=3" "grep -qx vt=3 /root/.config/tetron-wm/suite-state"

reset; suite --console --autologin --no-autostart
ok "--autologin: the drop-in tetron-wm console autologin writes" "grep -qx 'ExecStart=/usr/local/bin/vtium --vt=%I --no-switchvt --login -- /sbin/agetty --autologin root --noclear - xterm-vtium' $W/vtium@tty3.service.d/autologin.conf && head -1 $W/vtium@tty3.service.d/autologin.conf | grep -qx '# written by tetron-wm console autologin'"

# A tetron-wm with the console command: the suite calls it.
printf '#!/bin/sh\nif [ "$1" = --help ]; then echo "  console autologin on NAME|off|status"; exit 0; fi\necho "tw $*" >> /stub/calls\n' > /usr/local/bin/tetron-wm
reset; suite --console --autologin --no-autostart
ok "--autologin: calls tetron-wm console autologin when it has it" "called 'tw console autologin on root --vt tty3'"
printf '#!/bin/sh\n' > /usr/local/bin/tetron-wm

# A re-run on a console set up on tty1 with autologin and autostart (suite 0.15.36).
old() {
  reset; mkdir -p /root/.config/tetron-wm $W/getty.target.wants $W/vtium@tty1.service.d
  printf 'vt=1\nautologin=y\nconsole_program=vtium\nautostart_profile=/root/.bash_profile\nautostart_vt=1\n' > /root/.config/tetron-wm/suite-state
  ln -s /usr/lib/systemd/system/vtium@.service $W/autovt@tty1.service
  printf '# managed by install-tetron-wm-suite.sh\n[Service]\nExecStart=\nExecStart=/usr/bin/vtium --vt=%%I --no-switchvt --login -- /sbin/agetty --autologin root --noclear - xterm-vtium\n' > $W/vtium@tty1.service.d/override.conf
  printf '# >>> tetron-wm autostart (managed by install-tetron-wm-suite.sh) >>>\nold block --vt=tty1\n# <<< tetron-wm autostart <<<\n' > /root/.bash_profile
  echo vtium@tty1 > /stub/enabled
}
old; suite
ok "re-run: moves to tty3 and says so" "echo \"\$out\" | grep -q 'moved from tty1 to tty3' && grep -qx vt=3 /root/.config/tetron-wm/suite-state"
ok "re-run: old console disabled, not stopped" "called 'disable vtium@tty1 kmsconvt@tty1' && never 'stop' && never 'restart' && never 'disable --now vtium'"
ok "re-run: autovt@tty1 and the old drop-in gone, getty@tty1 enabled" "[ ! -e $W/autovt@tty1.service ] && [ ! -e $W/vtium@tty1.service.d ] && called 'enable getty@tty1'"
ok "re-run: autologin carried to tty3" "grep -q -- '--autologin root' $W/vtium@tty3.service.d/autologin.conf"
ok "re-run: autostart block rewritten for any vtium VT" "grep -q 'kmscon|vtium\*) _tw=1' /root/.bash_profile && ! grep -q 'old block' /root/.bash_profile"
old; suite --no-console
ok "re-run with --no-console: nothing moves" "! echo \"\$out\" | grep -q 'moved from' && [ -L $W/autovt@tty1.service ] && grep -qx vt=1 /root/.config/tetron-wm/suite-state"
old; suite --vt 1 --dry-run
ok "re-run with --vt 1: stays" "echo \"\$out\" | grep -q ' vt=1 ' && ! echo \"\$out\" | grep -q 'moved from'"
old; suite --dry-run
ok "re-run --dry-run: plan shows the move" "echo \"\$out\" | grep -q 'vt=3 (moved from tty1)'"

# --uninstall after the layout.
reset; suite --console --autologin --no-autostart; echo vtium@tty3 > /stub/enabled
out="$(bash /src/install-tetron-wm-suite.sh --uninstall -y 2>&1)" || true
ok "--uninstall: switch unit, F4/F5 links, autologin and autovt@tty3 gone" "[ ! -e $W/tetron-console-switch-to-tty3.service ] && [ ! -e $W/autovt@tty4.service ] && [ ! -e $W/autovt@tty5.service ] && [ ! -e $W/vtium@tty3.service.d/autologin.conf ] && called 'disable vtium@tty3'"
ok "--uninstall: tty1 not touched" "never 'getty@tty1'"

# Flags.
reset; suite --appliance --dry-run
ok "--appliance: console and autostart on tty3, no autologin" "echo \"\$out\" | grep -q 'console=y vt=3 autologin=n autostart=y'"
reset; suite --all --dry-run
ok "--all: no autologin" "echo \"\$out\" | grep -q 'autologin=n'"
reset; suite --tty1
ok "--tty1 is gone" "echo \"\$out\" | grep -q 'unknown option: --tty1'"
reset; suite --console --dry-run
ok "full screen helper not installed unless asked" "echo \"\$out\" | grep -q 'fullscreen=n'"

[ "$fails" = 0 ]
IN
