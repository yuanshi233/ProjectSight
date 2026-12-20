#!/bin/sh
set -eu

if [ "$(uname -s)" != Linux ]; then
    echo 'This fixture probe requires Linux' >&2
    exit 2
fi
src=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
# Do not use /tmp (possibly tmpfs) or the checkout (possibly /mnt/d in WSL).
umask 077
[ "$(findmnt -n -o FSTYPE -T "$HOME")" = ext4 ] || {
    echo 'HOME must be on ext4 for this fixture run' >&2
    exit 2
}
scratch=$(mktemp -d -- "$HOME/.projectsight-fs-boot.XXXXXXXX")
trap 'rm -rf --one-file-system -- "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
cd -- "$scratch"
[ "$(findmnt -n -o FSTYPE -T .)" = ext4 ] || exit 2
printf 'scratch=%s\n' "$scratch"
uname -srmo
id
findmnt -n -o TARGET,SOURCE,FSTYPE,OPTIONS -T .
cc -std=c11 -Wall -Wextra -Werror -Wpedantic -O2 "$src/probe.c" -o probe
timeout 10s ./probe
