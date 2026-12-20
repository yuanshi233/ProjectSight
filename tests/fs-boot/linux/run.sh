#!/bin/sh
set -eu
export LC_ALL=C
umask 077

fail() { printf '%s\n' "$*" >&2; exit 2; }
mode=smoke
case $#:${1-} in
    0:) ;;
    1:--trace-dev) mode=dev ;;
    2:--trace-native) mode=native ;;
    *) fail 'usage: run.sh [--trace-dev | --trace-native FULL_CLEAN_COMMIT]' ;;
esac
[ "$(uname -s)" = Linux ] || fail 'Linux required'
src=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
cd -- "$HOME"
[ "$(findmnt -n -o FSTYPE -T .)" = ext4 ] || fail 'HOME must be on ext4'
if [ "$mode" != smoke ]; then
    command -v strace >/dev/null || fail 'strace missing'
    revision=$(git -C "$src" rev-parse HEAD)
    tree_status=$(git -C "$src" status --porcelain --untracked-files=all)
fi
if [ "$mode" = native ]; then
    [ "$revision" = "$2" ] && [ -z "$tree_status" ] || fail 'native run requires the named clean commit'
    for file in probe.c run.sh; do
        git -C "$src" show "$revision:tests/fs-boot/linux/$file" | cmp -s "$src/$file" - ||
            fail "input differs from commit: $file"
    done
    [ "$(uname -m)" = x86_64 ] && grep -qx 'ID=ubuntu' /etc/os-release &&
        grep -qx 'VERSION_ID="24.04"' /etc/os-release || fail 'native run requires Ubuntu 24.04 x86_64'
    [ "$(id -u)" -ne 0 ] || fail 'run as a regular user'
    command -v systemd-detect-virt >/dev/null || fail 'cannot assess virtualization'
    case $(uname -r) in *[Mm]icrosoft*|*[Ww][Ss][Ll]*) fail 'WSL is development only';; esac
    rc=0; container=$(systemd-detect-virt --container) || rc=$?
    [ "$rc:$container" = 1:none ] || fail "container or unknown environment: $rc:$container"
    rc=0; systemd-detect-virt --chroot || rc=$?
    [ "$rc" = 1 ] || fail 'chroot or unknown environment'
    device=$(findmnt --nofsroot -n -o SOURCE -T .)
    [ -b "$device" ] || fail 'native run requires ext4 on a local block device; review mount provenance separately'
fi

scratch=$(mktemp -d -- "$PWD/.projectsight-fs-boot.XXXXXXXX")
if [ "$mode" = smoke ]; then
    trap 'rm -rf --one-file-system -- "$scratch"' EXIT
fi
trap 'exit 1' HUP INT TERM
cd -- "$scratch"
[ "$(findmnt -n -o FSTYPE -T .)" = ext4 ] || fail 'fixture is not on ext4'
printf 'scratch=%s\n' "$scratch"

cases='positive-sentinel positive-in-root absolute parent-hop invalid-byte root-symlink
root-ancestor-symlink in-root-directory-symlink in-root-file-symlink hard-link fifo
 directory-as-file target-identity-change target-symlink-replacement parent-identity-change'
if [ "$mode" != smoke ]; then
    {
        printf 'mode=%s\nrun_id=%s\nrevision=%s\ntree_status=%s\n' "$mode" "${scratch##*/}" "$revision" "$tree_status"
        cat /etc/os-release
        uname -srmo
        id
        if command -v systemd-detect-virt >/dev/null; then systemd-detect-virt || :; fi
        findmnt -n -o TARGET,SOURCE,FSTYPE,OPTIONS,MAJ:MIN -T .
        grep -E '^(CapEff|NoNewPrivs|Seccomp):' /proc/self/status
        if [ -r /proc/sys/kernel/yama/ptrace_scope ]; then
            printf 'ptrace_scope=%s\n' "$(cat /proc/sys/kernel/yama/ptrace_scope)"
        fi
        cc --version
        strace -V
        sha256sum "$src/probe.c" "$src/run.sh"
        printf '%s\n' 'cc -std=c11 -Wall -Wextra -Werror -Wpedantic -O2 probe.c -o probe' \
            'timeout 10s ./probe setup (outside acquisition windows)'
    } > environment.log
fi
cc -std=c11 -Wall -Wextra -Werror -Wpedantic -O2 "$src/probe.c" -o probe
timeout 10s ./probe setup
if [ "$mode" = smoke ]; then
    uname -srmo
    id
    findmnt -n -o TARGET,SOURCE,FSTYPE,OPTIONS -T .
    for test in $cases; do timeout 10s ./probe "$test"; done
    exit 0
fi

sha256sum probe >> environment.log
sentinel="$PWD/fixtures/control/root/sub/data"
normal="$PWD/fixtures/parent/root/sub/data"
identity() { stat -Lc '%d:%i:%h' -- "$1"; }
sentinel_id=$(identity "$sentinel")
[ "${sentinel_id##*:}" = 1 ] || fail 'sentinel has another hard link'
{
    stat -Lc 'path=%n dev=%d major=%Hd minor=%Ld inode=%i links=%h' -- "$sentinel" "$normal"
    for alias in fixtures/parent/root-link/sub/data fixtures/parent-link/root/sub/data \
                 fixtures/parent/root/sub-link/data fixtures/parent/root/sub/file-link; do
        [ "$(identity "$alias")" = "$sentinel_id" ] || fail "wrong link destination: $alias"
        stat -Lc 'alias=%n dev=%d inode=%i links=%h' -- "$alias"
    done
} > objects.log
printf 'test_id\tstart_epoch\tend_epoch\tstrace_exit\ttrace_file\tpositive_reference\n' > windows.tsv

observe() {
    log=$1
    mkdir -- "$log"
    printf '%s\n' "timeout 30s strace -ff -yy -ttt -s 256 -e trace=all -e abbrev='!fstat,newfstatat' -o $log/trace -- ./probe $log" > "$log/command"
    start=$(date +%s.%N)
    rc=0
    timeout 30s strace -ff -yy -ttt -s 256 -e trace=all -e abbrev='!fstat,newfstatat' -o "$log/trace" -- ./probe "$log" \
        </dev/null >"$log/stdout" 2>"$log/stderr" || rc=$?
    end=$(date +%s.%N)
    set -- "$log"/trace.*
    case "$log" in positive-*) reference=-;; *) reference=FS-BOOT/linux/positive-sentinel;; esac
    printf 'FS-BOOT/linux/%s\t%s\t%s\t%s\t%s\t%s\n' "$log" "$start" "$end" "$rc" "$*" "$reference" >> windows.tsv
    [ "$rc" = 0 ] && [ ! -s "$log/stderr" ] || fail "incomplete or failed capture: $log (exit $rc)"
    # This fixture does not fork. Unexpected extra PID files require coverage review, not a clean result.
    [ "$#" = 1 ] && [ -s "$1" ] || fail "missing or unexpected PID trace(s): $log"
    head -n 1 -- "$1" | grep -F "execve(\"./probe\", [\"./probe\", \"$log\"]" >/dev/null ||
        fail "exec/test ID not observed: $log"
    tail -n 1 -- "$1" | grep -F '+++ exited with 0 +++' >/dev/null || fail "exit not observed: $log"
    [ "$(identity "$sentinel")" = "$sentinel_id" ] || fail "sentinel identity changed: $log"

    target=$sentinel
    [ "$log" != positive-in-root ] || target=$normal
    grep -F -- "<$target>" "$1" > "$log/object-events" || [ "$?" = 1 ]
    case "$log" in
        positive-*)
            grep -E 'openat2\(.*O_RDONLY.* = [0-9]+<' "$log/object-events" >/dev/null || fail "positive open absent: $log"
            grep -E ' read\([0-9]+<.* = [1-9][0-9]*$' "$log/object-events" >/dev/null || fail "positive byte read absent: $log"
            ;;
        *) [ ! -s "$log/object-events" ] || fail "sentinel descriptor event: $log; inspect raw trace" ;;
    esac
}
for test in $cases; do observe "$test"; done
if [ "$mode" = native ]; then
    [ "$(git -C "$src" rev-parse HEAD)" = "$revision" ] &&
        [ -z "$(git -C "$src" status --porcelain --untracked-files=all)" ] ||
        fail 'checkout changed during capture'
fi
printf 'capture complete (%s); path-based excerpts are aids only; review raw coverage/identity before verdict\n' "$mode"
