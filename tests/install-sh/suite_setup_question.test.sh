#!/bin/sh
# WMINST-018. The suite's first question: its wording, its default over SSH, at a text
# console and on a desktop, and the profile names. Checked in a Debian 13 container (no
# network) at a pseudo-terminal from script(1), with --dry-run.
# Usage: tests/install-sh/suite_setup_question.test.sh. Needs docker.
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
command -v docker >/dev/null 2>&1 || { echo "SKIP: no docker"; exit 0; }
docker run --rm --network none -v "$ROOT:/src:ro" -i debian:trixie bash -s <<'IN'
set -eu
export "USER=root" SHELL=/bin/bash
unset SSH_CONNECTION DISPLAY WAYLAND_DISPLAY XDG_SESSION_TYPE
fails=0
ok() { if eval "$2"; then echo "PASS: $1"; else echo "FAIL: $1"; echo "$out" | tail -25 | sed 's/^/    /'; fails=$((fails+1)); fi; }
printf '#!/bin/sh\n[ "$1" = get-default ] && echo multi-user.target\nexit 0\n' > /usr/local/bin/systemctl
printf '#!/bin/sh\necho vtium 0.1.0\n' > /usr/local/bin/vtium
chmod +x /usr/local/bin/systemctl /usr/local/bin/vtium
CMD="bash /src/install-tetron-wm-suite.sh --dry-run --size minimal --method binary --no-wm --no-config --no-themes --no-services"
# $1 = what is typed at the first question, then Enter for the rest; more = environment
ask() { local keys="$1"; shift; out="$( { printf '%s\n' "$keys"; sleep 1; printf '\n\n\n\n\n\n'; sleep 1; } | env "$@" timeout 60 script -qec "$CMD" /dev/null 2>&1 | tr -d '\r')" || true; }
plan() { echo "$out" | grep -q "kmscon=$1 console=$2 .*autologin=n autostart=$3"; }

ask "" SSH_CONNECTION="10.0.0.2 1 10.0.0.1 22"
ok "the question and its first choice name a desktop and SSH" "echo \"\$out\" | grep -q 'How will you use tetron-wm' && echo \"\$out\" | grep -q 'a window on a desktop, or over SSH'"
ok "over SSH: Enter is the terminal, no console" "echo \"\$out\" | grep -q 'Choice \[1\]' && plan n n n"
ask "" DISPLAY=:0
ok "on a desktop: Enter is the terminal, no console" "echo \"\$out\" | grep -q 'Choice \[1\]' && plan n n n"
ask "" LANG=C
ok "at a text console: Enter is the login console" "echo \"\$out\" | grep -q 'Choice \[3\]' && plan y y y"
ask 2 SSH_CONNECTION="10.0.0.2 1 10.0.0.1 22"
ok "2: the console without autostart" "plan y y n"

for p in terminal gui; do
  out="$($CMD -y --profile $p 2>&1)" || true
  ok "--profile $p: no console" "plan n n n"
done
out="$($CMD -y --profile nope 2>&1)" || true
ok "an unknown profile is refused with the names" "echo \"\$out\" | grep -q 'must be terminal, console, login or appliance'"

[ "$fails" = 0 ]
IN
