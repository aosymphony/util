#!/bin/sh
# `aoex util prvd-snap` — snapshot-provider stand-in for snap-diff scenarios
# (compiled into aoex-util and run by /bin/sh; it was util/bin/ao-prvd-snap):
# snapshots by COPYING (cp -a: metadata kept), and `snapdiff` compares the
# pair GENUINELY — existence, content AND metadata (mode, owner, mtime,
# xattrs), as a PROVED provider must (user-ruled 2026-09-11) — so the
# capability regime is exercised without a real ZFS/btrfs/array. Point a
# snap setting at it as a command line (AOEX_SNAP_BIN='aoex util
# prvd-snap'); the snapshot store comes from AO_PRVD_SNAP_STORE (a directory; a
# `map` file records name → dir, append-ordered so line N is the Nth
# snapshot).
S="${AO_PRVD_SNAP_STORE:?aoex util prvd-snap: set AO_PRVD_SNAP_STORE}"
case "$1" in
create)
  prov="$2"; shift 2
  while [ $# -gt 0 ]; do case "$1" in --source) src="$2"; shift 2;; -o) out="$2"; shift 2;; *) shift;; esac; done
  n=$(date +%s%N)
  snap="$S/snap-$n"
  name="fake@$n"
  cp -a "$src" "$snap"
  printf '{"provider":"fake","snapshot_id":"%s","path":"%s"}' "$name" "$snap" > "$out"
  echo "$name $snap" >> "$S/map"
  ;;
supports-snapdiff)
  [ "$2" = "fake" ] && exit 0 || exit 1
  ;;
snapdiff)
  prov="$2"; shift 2
  while [ $# -gt 0 ]; do case "$1" in --prev) prevn="$2"; shift 2;; --curr) currn="$2"; shift 2;; *) shift;; esac; done
  prev=$(grep "^$prevn " "$S/map" | tail -1 | cut -d' ' -f2)
  curr=$(grep "^$currn " "$S/map" | tail -1 | cut -d' ' -f2)
  [ -d "$prev" ] && [ -d "$curr" ] || { echo "unknown snapshot name" >&2; exit 1; }
  ( cd "$prev" && find . -type f | sed 's|^\./||' ; cd "$curr" && find . -type f | sed 's|^\./||' ) | sort | uniq | while read -r p; do
    # the change type travels: <op><tab><path> — + added, M changed, - deleted
    if [ ! -f "$prev/$p" ]; then printf '+\t%s\n' "$p"
    elif [ ! -f "$curr/$p" ]; then printf -- '-\t%s\n' "$p"
    elif ! cmp -s "$prev/$p" "$curr/$p"; then printf 'M\t%s\n' "$p"
    elif [ "$(stat -c '%a %u %g %Y' "$prev/$p")" != "$(stat -c '%a %u %g %Y' "$curr/$p")" ]; then printf 'M\t%s\n' "$p"
    elif command -v getfattr >/dev/null 2>&1 && [ "$(getfattr -d --absolute-names "$prev/$p" 2>/dev/null | tail -n +2)" != "$(getfattr -d --absolute-names "$curr/$p" 2>/dev/null | tail -n +2)" ]; then printf 'M\t%s\n' "$p"
    fi
  done
  ;;
release)
  shift
  while [ $# -gt 0 ]; do case "$1" in --source) srcref="$2"; shift 2;; *) shift;; esac; done
  # `--source` is the freeze HANDLE frze wrote (the create's `-o` file: a JSON
  # with the snapshot's path) — or a snapshot name from the map. Releasing
  # what is already gone is fine (a release is idempotent): exit 0 either way.
  d=""
  if [ -f "$srcref" ]; then
    d=$(sed -n 's/.*"path":"\([^"]*\)".*/\1/p' "$srcref")
  fi
  [ -n "$d" ] || d=$(grep "^$srcref " "$S/map" 2>/dev/null | tail -1 | cut -d' ' -f2)
  [ -n "$d" ] && rm -rf "$d"
  exit 0
  ;;
esac
