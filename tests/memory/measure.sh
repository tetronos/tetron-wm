#!/usr/bin/env bash
# Memory and idle guard: run tetron-wm on its own pty (tty.py) with a private
# HOME and runtime dir, then check per-process anonymous memory against budgets.txt, plus idle
# CPU and program starts. Linux only; needs python3 and strace.
#
#   tests/memory/measure.sh [BINARY]    (default target/release/tetron-wm)
#
# Env: SETTLE=20 IDLE=60 (seconds), MARGIN=25 (% over budget allowed, plus 512 kB),
# MAX_TICKS=60 (1% of one CPU over 60 s), MAX_EXEC=10 (programs started per idle minute).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin=$(realpath "${1:-$here/../../target/release/tetron-wm}")
SETTLE=${SETTLE:-20} IDLE=${IDLE:-60} MARGIN=${MARGIN:-25}
MAX_TICKS=${MAX_TICKS:-60} MAX_EXEC=${MAX_EXEC:-10}
for c in python3 strace; do command -v $c >/dev/null || { echo "measure: $c not found" >&2; exit 2; }; done
[ -x "$bin" ] || { echo "measure: no binary at $bin" >&2; exit 2; }
fail=0 D=

wm() { env -i PATH=/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin HOME="$D/h" XDG_RUNTIME_DIR="$D/r" SHELL=/bin/sh TERM=xterm-256color LANG=C.UTF-8 \
	TETRON_WM_SYSTEM_CONFIG="$D/system.toml" "$@"; }
# Processes of this run only: the ones carrying its runtime dir.
pids() {
	for p in /proc/[0-9]*; do
		[ "$(readlink "$p/exe" 2>/dev/null)" = "$bin" ] || continue
		tr '\0' '\n' <"$p/environ" 2>/dev/null | grep -qx "XDG_RUNTIME_DIR=$D/r" && echo "${p#/proc/}"
	done
	return 0
}
role() { case "$(tr '\0' ' ' <"/proc/$1/cmdline")" in *--daemon*) echo daemon ;; *--apphost*) echo apphost ;; *) echo client ;; esac; }
ticks() { local t=0 p; for p in $(pids); do t=$((t + $(awk '{print $14+$15+$16+$17}' "/proc/$p/stat"))); done; echo $t; }
stop() {
	[ -n "$D" ] || return 0
	wm "$bin" kill >/dev/null 2>&1 || true
	sleep 1
	for p in $(pids); do kill "$p" 2>/dev/null || true; done
	rm -rf "$D"
	D=
}
trap stop EXIT

check() { # NAME VALUE LIMIT UNIT
	if [ "$2" -gt "$3" ]; then echo "FAIL $1: $2 $4 (limit $3)"; fail=1; else echo "ok   $1: $2 $4 (limit $3)"; fi
}

run() { # SCENARIO [ENV=VALUE...]
	local name=$1 p r anon pss budget t0 t1 from to n
	shift
	D=$(mktemp -d)
	mkdir -p "$D/h" && mkdir -m 700 "$D/r"
	# No network access of its own, so runs are repeatable.
	echo 'catalog_auto_update = false' >"$D/system.toml"
	wm env "$@" python3 -I "$here/tty.py" strace -f --seccomp-bpf -ttt -e trace=execve -o "$D/exec" "$bin" &
	sleep 5
	if [ "$name" = scroll ]; then
		wm "$bin" launch sh -c 'seq -f "%.0f ............................................................" 30000; exec sleep 3600' >/dev/null
	fi
	sleep "$SETTLE"
	[ "$(pids | wc -l)" -ge 3 ] || { echo "FAIL $name: daemon, apphost and client are not all running" >&2; exit 1; }
	if [ "$name" = graphics ]; then
		# Guard the guard: without the pixel wallpaper this measures nothing new.
		ls "$D"/h/.cache/tetron-wm/wallpaper/* >/dev/null 2>&1 || { echo "FAIL graphics: no pixel wallpaper was drawn"; fail=1; }
	fi
	if [ "$name" != scroll ]; then
		from=$(date +%s) t0=$(ticks)
		sleep "$IDLE"
		to=$(date +%s) t1=$(ticks)
		n=$(awk -v a="$from" -v b="$to" '$2 >= a && $2 < b && /execve/ && / = 0$/' "$D/exec" | wc -l)
		check "$name idle cpu" $(((t1 - t0) * 60 / IDLE)) "$MAX_TICKS" ticks/min
		check "$name idle program starts" $((n * 60 / IDLE)) "$MAX_EXEC" /min
	fi
	for p in $(pids); do
		r=$(role "$p")
		anon=$(awk '/^Pss_Anon:/{print $2}' "/proc/$p/smaps_rollup")
		pss=$(awk '/^Pss:/{print $2}' "/proc/$p/smaps_rollup")
		budget=$(awk -v s="$name" -v r="$r" '$1 == s && $2 == r {print $3}' "$here/budgets.txt")
		[ -n "$budget" ] || { echo "FAIL $name $r: no budget in budgets.txt (anon $anon kB, pss $pss kB)"; fail=1; continue; }
		check "$name $r anon (pss $pss kB)" "$anon" $((budget * (100 + MARGIN) / 100 + 512)) kB
	done
	stop
}

run cells
run graphics TERM_PROGRAM=ghostty
run scroll
exit $fail
