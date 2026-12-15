#!/usr/bin/env bash
# Backs up the database: a dated `pg_dump -Fc` file, copied to BACKUP_REMOTE.
#
#   DATABASE_URL    the database to back up (never printed)
#   BACKUP_REMOTE   where to copy it: an rclone destination ("remote:folder"),
#                   or, when rclone is not installed, an existing local folder
#   PG_DUMP         optional, the pg_dump command (default: pg_dump)
#   PG_RESTORE      optional, the pg_restore command (default: pg_restore)
#
# PG_DUMP and PG_RESTORE may be a command with arguments, for a machine without
# the PostgreSQL tools, e.g. PG_DUMP="docker exec -i anki-db-1 pg_dump". They
# read and write through stdin and stdout, so the file stays on this machine.
#
# Exits non-zero on any failure. A file named like a good backup
# (anki-<UTC time>.dump) exists only after the dump is complete and readable.
# Old backups are not deleted: that waits for the real destination.
set -euo pipefail

fail() {
    echo "backup failed: $*" >&2
    exit 1
}

: "${DATABASE_URL:?DATABASE_URL is not set}"
: "${BACKUP_REMOTE:?BACKUP_REMOTE is not set}"
read -r -a pg_dump <<<"${PG_DUMP:-pg_dump}"
read -r -a pg_restore <<<"${PG_RESTORE:-pg_restore}"
command -v "${pg_dump[0]}" >/dev/null || fail "${pg_dump[0]} not found (set PG_DUMP)"
command -v "${pg_restore[0]}" >/dev/null || fail "${pg_restore[0]} not found (set PG_RESTORE)"

if command -v rclone >/dev/null; then
    use_rclone=1
elif [ -d "$BACKUP_REMOTE" ]; then
    use_rclone=0
else
    fail "rclone is not installed and BACKUP_REMOTE is not an existing folder"
fi

work=$(mktemp -d) || fail "cannot make a temporary folder"
trap 'rm -rf "$work"' EXIT

name="anki-$(date -u +%Y%m%dT%H%M%SZ).dump"

# 1. Dump into a file that does not look like a backup yet.
if ! "${pg_dump[@]}" --dbname="$DATABASE_URL" -Fc >"$work/dump.partial" 2>"$work/dump.err"; then
    why=$(head -n 5 "$work/dump.err")
    fail "pg_dump: ${why//"$DATABASE_URL"/<DATABASE_URL>}"
fi
[ -s "$work/dump.partial" ] || fail "the dump is empty"
"${pg_restore[@]}" --list <"$work/dump.partial" >/dev/null 2>&1 ||
    fail "the dump cannot be read back by pg_restore"
mv "$work/dump.partial" "$work/$name"

# 2. Copy it, then check the copy.
if [ "$use_rclone" = 1 ]; then
    rclone copyto "$work/$name" "${BACKUP_REMOTE%/}/$name" || fail "rclone copy"
    rclone check --one-way --include "$name" "$work" "$BACKUP_REMOTE" ||
        fail "the copy at the destination differs from the dump"
else
    target="${BACKUP_REMOTE%/}"
    if ! { cp "$work/$name" "$target/.$name.partial" && mv "$target/.$name.partial" "$target/$name"; }; then
        rm -f "$target/.$name.partial"
        fail "copy to $target"
    fi
    cmp -s "$work/$name" "$target/$name" || fail "the copy at $target differs from the dump"
fi

echo "backup ok: $name ($(wc -c <"$work/$name" | tr -d ' ') bytes)"
