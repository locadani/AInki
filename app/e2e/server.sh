#!/bin/sh
# The server for the browser tests: the app just built, on a database made anew,
# with one admin, `owner` / `password123`.
set -eu
cd "$(dirname "$0")/../.."
PATH="$HOME/.cargo/bin:$PATH"

# Its own database: the development one, `anki`, is never touched.
database=anki_e2e

docker compose --progress quiet up -d --wait db
docker compose exec -T -e PGOPTIONS='-c client_min_messages=warning' db \
	psql -q -U anki -d anki -v ON_ERROR_STOP=1 \
	-c "drop database if exists $database with (force)" \
	-c "create database $database"

npm --prefix app run build
cargo build --quiet

export DATABASE_URL="postgres://anki:anki@localhost:5432/$database"
# Its question for the password is not an error, so it shows only on failure.
output=$(echo password123 | target/debug/anki create-admin owner 2>&1) || {
	echo "$output" >&2
	exit 1
}

exec env BIND=127.0.0.1:3501 COOKIE_SECURE=false APP_DIR=app/build AI_PROVIDER=fake \
	target/debug/anki
