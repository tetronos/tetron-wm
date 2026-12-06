#!/usr/bin/env bash
# install-vtium.sh — install the VTium console for tetron-wm.
#
# VTium is a KMS/DRM console (https://github.com/vtium/vtium) with truecolor,
# mouse, Kitty graphics and sixel: tetron-wm shows real pictures on it (the
# wallpaper, the image viewer, app pictures). It is the console of TetronOS since
# v0.15.9; kmscon (install-kmscon.sh) stays the fallback and the console where
# VTium is not packaged.
#
# This script INSTALLS VTium and configures it the TetronOS way. It does NOT
# touch your getty, VTs or autologin, so it is safe on a GUI machine. Making VTium
# the login console on a VT is a separate step: install-tetron-wm-suite.sh
# --console (it calls this script), or `vtium console enable --direct N`.
#
#   Debian 13+, Ubuntu 24.04+ (amd64): the vtium package of the tetronos apt
#                  repository when apt has it, else the vtium .deb of the latest
#                  TetronOS release (checked against its SHA256SUMS) through apt.
#   Arch Linux:    the AUR package vtium, through paru or yay.
#   Anything else: not supported here (exit 2): use install-kmscon.sh.
#
# What it configures (an existing /etc/vtium/vtium.conf that this script did not
# write is kept; TetronOS's own tetronos-console package is left alone):
#   /etc/vtium/vtium.conf  login through agetty (TERM xterm-vtium), your keyboard
#                          layout, DejaVu Sans Mono 14 at 72 DPI (the same grid as
#                          kmscon), allow-window-ops (tetron-wm's Settings >
#                          Display > Console text size), touchpad tap where this
#                          vtium build knows the key
#   /etc/vtium/batch.conf  activates DejaVu Sans Mono (vtium renders only listed fonts)
#   vtium-getty@ drop-in   when vtium fails on a VT, start kmscon there if it is
#                          installed, else vtium's own getty fallback
#
# Usage:  install-vtium.sh [-y] [--supported] [--check] [--no-config] [-h]
#   -y, --yes       do not prompt
#   --supported     say whether this system can get vtium here, change nothing
#                   (exit 0 yes, 2 no)
#   --check         verify an install, change nothing (exit 0 ok, 1 problems)
#   --no-config     install the package only; leave /etc/vtium alone
#   -h, --help      show this help
#
# Env overrides (tests): TETRON_OS_RELEASE_URL (default
# https://github.com/tetronos/tetron-os/releases/latest/download).
set -euo pipefail

RELEASE_URL="${TETRON_OS_RELEASE_URL:-https://github.com/tetronos/tetron-os/releases/latest/download}"
MIN_GLIBC="2.39"
DEJAVU=/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf
DEJAVU_BOLD=/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf
CONF=/etc/vtium/vtium.conf
BATCH=/etc/vtium/batch.conf
MARK='# managed by install-vtium.sh (tetron-wm)'
FALLBACK=/usr/local/libexec/tetron-wm/console-fallback
FALLBACK_DROPIN=/etc/systemd/system/vtium-getty@.service.d/tetron-wm-fallback.conf

ASSUME_YES=0; MODE=install; WANT_CONFIG=1

if [ -t 1 ]; then B=$'\033[1m'; Y=$'\033[33m'; R=$'\033[31m'; G=$'\033[32m'; N=$'\033[0m'; else B= Y= R= G= N=; fi
log()  { printf '%s==>%s %s\n'  "$G" "$N" "$*"; }
warn() { printf '%sWARN:%s %s\n' "$Y" "$N" "$*" >&2; }
die()  { printf '%sERROR:%s %s\n' "$R" "$N" "$*" >&2; exit 1; }
unsupported() { printf '%sNOT SUPPORTED:%s %s\n' "$Y" "$N" "$*" >&2; exit 2; }
have() { command -v "$1" >/dev/null 2>&1; }
usage() { sed -n '2,/^set -euo/p' "$0" | sed 's/^# \{0,1\}//; s/^#$//' | sed '$d'; exit "${1:-0}"; }

while [ $# -gt 0 ]; do
	case "$1" in
		-y|--yes) ASSUME_YES=1 ;;
		--supported) MODE=supported ;;
		--check) MODE=check ;;
		--no-config) WANT_CONFIG=0 ;;
		-h|--help) usage 0 ;;
		*) die "unknown option: $1 (see --help)" ;;
	esac
	shift
done

if [ "$(id -u)" -eq 0 ]; then SUDO=""; else SUDO="sudo"; fi
need_sudo() { [ -z "$SUDO" ] || have sudo || die "need root or sudo"; }

confirm() {  # $1 question, default yes
	[ "$ASSUME_YES" = 1 ] && return 0
	{ : </dev/tty; } 2>/dev/null || return 0
	printf '%s%s [Y/n] %s' "$B" "$1" "$N" >&2
	local a; read -r a </dev/tty || a=""
	case "${a:-y}" in y|Y|yes) return 0 ;; *) return 1 ;; esac
}

# ── Where vtium comes from ────────────────────────────────────────────────────
[ -r /etc/os-release ] || unsupported "cannot read /etc/os-release"
# shellcheck disable=SC1091
. /etc/os-release
ID="${ID:-}"; ID_LIKE="${ID_LIKE:-}"
is_in() { case " $2 " in *" $1 "*) return 0;; *) return 1;; esac; }

# deb | arch | "" (with the reason in WHY)
SOURCE=""; WHY=""
detect_source() {
	if have dpkg && have apt-get && { [ "$ID" = debian ] || [ "$ID" = ubuntu ] || is_in debian "$ID_LIKE" || is_in ubuntu "$ID_LIKE"; }; then
		local arch glibc; arch="$(dpkg --print-architecture)"
		glibc="$(dpkg-query -W -f='${Version}' libc6 2>/dev/null | sed -E 's/^[0-9]+://; s/-.*//')"
		if [ "$arch" != amd64 ]; then WHY="the vtium package is built for amd64 only (this is $arch)"; return; fi
		if [ -z "$glibc" ] || ! dpkg --compare-versions "$glibc" ge "$MIN_GLIBC"; then
			WHY="the vtium package needs glibc $MIN_GLIBC or newer (Debian 13, Ubuntu 24.04); this system has ${glibc:-none}"; return
		fi
		SOURCE=deb
	elif [ "$ID" = arch ] || is_in arch "$ID_LIKE"; then
		if have paru || have yay || have vtium; then SOURCE=arch
		else WHY="vtium is in the AUR: install paru or yay first (or build it: https://github.com/vtium/vtium/blob/main/docs/install.md)"; fi
	else
		WHY="no vtium package for ${PRETTY_NAME:-$ID} (Debian 13+, Ubuntu 24.04+ amd64 and Arch are supported)"
	fi
}

apt_candidate() { apt-cache policy vtium 2>/dev/null | sed -n 's/^ *Candidate: //p' | grep -v '(none)' || true; }

fetch() {
	if have curl; then curl -fsSL "$1"
	elif have wget; then wget -qO- "$1"
	else die "need curl or wget"; fi
}

install_deb() {
	need_sudo
	$SUDO apt-get update -qq || true
	if [ -n "$(apt_candidate)" ]; then
		log "installing vtium $(apt_candidate) from apt"
		$SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y vtium fonts-dejavu-core
		return
	fi
	log "apt has no vtium: taking the .deb of the latest TetronOS release"
	local tmp sums name want got; tmp="$(mktemp -d)"
	sums="$(fetch "$RELEASE_URL/SHA256SUMS")" || die "could not download SHA256SUMS from $RELEASE_URL"
	name="$(printf '%s\n' "$sums" | awk '$2 ~ /^vtium_.*_amd64\.deb$/ {print $2; exit}')"
	[ -n "$name" ] || die "the TetronOS release lists no vtium .deb"
	want="$(printf '%s\n' "$sums" | awk -v n="$name" '$2 == n {print $1}')"
	fetch "$RELEASE_URL/$name" > "$tmp/$name" || die "could not download $name"
	got="$(sha256sum "$tmp/$name" | cut -d' ' -f1)"
	[ "$got" = "$want" ] || die "$name: SHA256 mismatch (got $got, want $want)"
	log "$name: SHA256 ok"
	chmod 0644 "$tmp/$name"; chmod 0755 "$tmp"
	$SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y "$tmp/$name" fonts-dejavu-core
	rm -rf "$tmp"
}

install_arch() {
	have vtium && { log "vtium is installed: $(command -v vtium)"; return; }
	local h; if have paru; then h=paru; else h=yay; fi
	log "installing vtium from the AUR with $h"
	$h -S --needed --noconfirm vtium ttf-dejavu
}

# ── Configuration ─────────────────────────────────────────────────────────────
# vtium@.service up to 0.1.0~alpha.12-1tetronos1 orders Before=display-manager.service with (WMINST-016)
# After=plymouth-quit-wait.service: enabled at boot next to a display manager, a boot with a
# splash screen hangs (the display manager waits for vtium, vtium for plymouth, plymouth for
# the display manager). Drop-ins can not remove an ordering, so the unit text decides.
unit_hangs_dm() { have systemctl && systemctl cat vtium@.service 2>/dev/null | grep -q '^Before=.*display-manager\.service'; }
dm_unit() {
	local id; id="$(systemctl show -p Id --value display-manager.service 2>/dev/null)" || true
	[ -n "$id" ] && [ "$id" != display-manager.service ] && echo "$id"; return 0
}
tetronos_console() { have dpkg-query && dpkg-query -W -f='${db:Status-Status}' tetronos-console 2>/dev/null | grep -qx installed; }

xkb_layout() {
	local l=""
	[ -r /etc/default/keyboard ] && l="$(sed -n 's/^XKBLAYOUT="\{0,1\}\([^",]*\).*/\1/p' /etc/default/keyboard | head -1)"
	[ -z "$l" ] && [ -r /etc/vconsole.conf ] && l="$(sed -n 's/^XKBLAYOUT=\([^,]*\).*/\1/p' /etc/vconsole.conf | head -1)"
	echo "${l:-us}"
}

# The vtium.conf this script writes. $1 = with the touchpad-tap key (1/0).
conf_text() {
	cat <<EOF
$MARK
# Console for tetron-wm. vtium.conf(5) lists every key. Remove the first line to
# keep your own edits from being replaced by a later run of install-vtium.sh.
#
# Login through agetty, as on kmscon: /etc/issue shows, and autologin works the same.
login=/sbin/agetty --noclear - xterm-vtium
xkb-layout=$(xkb_layout)
# DejaVu Sans Mono at 14 points and 72 DPI: 14 pixels on every display, the grid
# kmscon draws. vtium renders only fonts listed in /etc/vtium/batch.conf.
font-name=$DEJAVU
font-size=14
display-dpi=72
# tetron-wm sets the console text size (Settings > Display) with CSI 8 t.
allow-window-ops
EOF
	[ "$1" = 1 ] && printf '%s\n' "# A touchpad tap is a click." "touchpad-tap"
	return 0
}

write_conf() {
	if [ -e "$CONF" ] && ! head -1 "$CONF" | grep -qxF "$MARK"; then
		warn "$CONF exists and was not written by this script: kept. Compare with: install-vtium.sh --check"
		return 0
	fi
	# vtium checks the mode too: the file must be readable by its drawing account.
	local tmp; tmp="$(mktemp)"; chmod 0644 "$tmp"
	conf_text 1 > "$tmp"
	if ! vtium check-config --no-devices "$tmp" >/dev/null 2>&1; then
		conf_text 0 > "$tmp"   # a vtium build without the touchpad-tap key
		vtium check-config --no-devices "$tmp" >/dev/null 2>&1 || { vtium check-config --no-devices "$tmp" >&2 || true; rm -f "$tmp"; die "vtium refuses the configuration above"; }
		log "this vtium has no touchpad-tap key: tap to click stays off"
	fi
	$SUDO install -D -m 0644 "$tmp" "$CONF"; rm -f "$tmp"
	log "wrote $CONF"
}

write_batch() {
	if [ ! -e "$BATCH" ]; then
		# vtium's fresh-install list, as it would activate it, plus DejaVu below.
		{ echo "# written by install-vtium.sh (tetron-wm): vtium's fresh-install list and DejaVu Sans Mono"
		  ls -d /usr/share/vtium/fonts/* /usr/share/vtium/palettes/* /usr/share/vtium/pointers.svg 2>/dev/null || true
		} | $SUDO install -D -m 0644 /dev/stdin "$BATCH"
	fi
	local f; for f in "$DEJAVU" "$DEJAVU_BOLD"; do
		[ -f "$f" ] && ! grep -qxF "$f" "$BATCH" && echo "$f" | $SUDO tee -a "$BATCH" >/dev/null
	done
	log "$BATCH activates DejaVu Sans Mono"
}

write_fallback() {
	have systemctl || return 0
	$SUDO install -d -m 0755 "$(dirname "$FALLBACK")" "$(dirname "$FALLBACK_DROPIN")"
	$SUDO tee "$FALLBACK" >/dev/null <<'EOF'
#!/bin/sh
# managed by install-vtium.sh (tetron-wm): vtium failed on VT $1 (vtium-getty@ runs this).
# Start kmscon there when it is installed (truecolor and mouse for tetron-wm), else
# vtium's own fallback, which starts a getty; when vtium itself can not run (a
# broken binary or library), start the getty directly.
vt=$1
[ -n "$vt" ] || exit 1
if command -v kmscon >/dev/null 2>&1 && systemctl cat "kmsconvt@$vt.service" >/dev/null 2>&1; then
	exec systemctl --no-block start "kmsconvt@$vt.service"
fi
vtium console fallback "$vt" && exit 0
echo "vtium console fallback failed: starting getty@$vt"
exec systemctl --no-block start "getty@$vt.service"
EOF
	$SUDO chmod 0755 "$FALLBACK"
	printf '%s\n[Service]\nExecStart=\nExecStart=%s %%i\n' "$MARK" "$FALLBACK" | $SUDO tee "$FALLBACK_DROPIN" >/dev/null
	$SUDO systemctl daemon-reload 2>/dev/null || true
	log "vtium's fallback starts kmscon when it is installed"
}

# ── Check ─────────────────────────────────────────────────────────────────────
do_check() {
	local bad=0
	ok()  { printf '%sok%s    %s\n' "$G" "$N" "$*"; }
	nok() { printf '%sFAIL%s  %s\n' "$R" "$N" "$*"; bad=1; }
	if have vtium; then ok "vtium: $(command -v vtium)"; else nok "vtium is not installed"; fi
	if [ -r "$CONF" ]; then
		if vtium check-config --no-devices "$CONF" >/dev/null 2>&1; then ok "$CONF passes vtium check-config"
		else nok "$CONF: vtium check-config refuses it (run: vtium check-config --no-devices $CONF)"; fi
		grep -qx 'allow-window-ops' "$CONF" && ok "allow-window-ops on (console text size)" || nok "allow-window-ops is off: Settings > Display > Console text size does nothing"
		grep -q '^font-name=.*DejaVuSansMono' "$CONF" && ok "font: DejaVu Sans Mono" || printf 'note  font: %s\n' "$(sed -n 's/^font-name=//p' "$CONF" | head -1)"
	else
		nok "$CONF is missing"
	fi
	if [ -r "$BATCH" ] && grep -qxF "$DEJAVU" "$BATCH"; then ok "DejaVu Sans Mono is active ($BATCH)"
	elif [ -r "$CONF" ] && grep -q "^font-name=$DEJAVU" "$CONF"; then nok "DejaVu Sans Mono is not in $BATCH: vtium will refuse the font"
	fi
	if have infocmp && infocmp xterm-vtium >/dev/null 2>&1; then ok "terminfo xterm-vtium"; else nok "no terminfo entry xterm-vtium"; fi
	if have systemctl; then
		# no running systemd (a container, a chroot): nothing to list
		local units; units="$( { systemctl list-units --plain --no-legend 'vtium@*' 2>/dev/null || true; } | awk '{print $1 " " $4}' | tr '\n' ' ')"
		printf 'note  running: %s\n' "${units:-no vtium@ units}"
		local dm boot="" l; dm="$(dm_unit)"
		for l in /etc/systemd/system/getty.target.wants/vtium@*.service; do [ -L "$l" ] && boot="$boot${l##*/} "; done
		if [ -n "$dm" ] && unit_hangs_dm; then
			if [ -n "$boot" ]; then nok "boot hang: $boot starts at boot next to the display manager $dm, and this vtium's unit orders Before=display-manager.service (fix: install-tetron-wm-suite.sh --repair)"
			else printf 'note  this vtium must not be enabled at boot next to the display manager %s (its unit orders Before=display-manager.service): update vtium\n' "$dm"; fi
		fi
	fi
	case "${TERM:-}" in *vtium*) ok "this session runs in vtium (TERM=$TERM)" ;; esac
	return "$bad"
}

# ── Main ──────────────────────────────────────────────────────────────────────
main() {
	if [ "$MODE" = check ]; then do_check; exit $?; fi
	detect_source
	if [ "$MODE" = supported ]; then
		if [ -n "$SOURCE" ] || have vtium; then echo "yes${SOURCE:+ ($SOURCE)}"; exit 0; fi
		echo "no: $WHY"; exit 2
	fi
	if tetronos_console; then
		log "TetronOS: tetronos-console provides and configures vtium; nothing to do"
		exit 0
	fi
	if have vtium; then
		log "vtium is installed: $(command -v vtium)"
		# A unit that orders Before=display-manager.service (up to 0.1.0~alpha.12-1tetronos1)
		# hangs a splash boot next to a display manager: take the fixed build from apt.
		if unit_hangs_dm && [ "$SOURCE" = deb ]; then
			need_sudo
			$SUDO apt-get update -qq || true
			if [ -n "$(apt_candidate)" ]; then
				log "updating vtium to $(apt_candidate): its unit waits on the display manager"
				$SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y --only-upgrade vtium || true
			fi
			unit_hangs_dm && warn "this vtium still orders Before=display-manager.service: do not enable it at boot next to a display manager"
		fi
	else
		[ -n "$SOURCE" ] || unsupported "$WHY. Use install-kmscon.sh for a truecolor + mouse console."
		confirm "Install the vtium console?" || { log "skipped"; exit 0; }
		case "$SOURCE" in deb) install_deb ;; arch) install_arch ;; esac
		have vtium || die "vtium is not on PATH after the install; see the messages above"
	fi
	if [ "$WANT_CONFIG" = 1 ]; then
		need_sudo
		write_batch
		write_conf
		write_fallback
	fi
	cat <<-EOF

	${B}vtium is installed.${N} This script changed no login or VT settings.
	Check it with:          ${B}install-vtium.sh --check${N}
	Try it on a free VT:    ${B}sudo systemctl start vtium@tty3${N}  (then Ctrl+Alt+F3)
	Make it the tetron console on tty3 with tetron-wm starting at login:
	                        ${B}install-tetron-wm-suite.sh --console --autostart${N}
	EOF
}

main "$@"
