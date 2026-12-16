# Backups and restoring

Where the backups go and how often they run are **not chosen yet**: both wait
for hosting (it will be on GCP, nothing is set up). Until then the script can be
run by hand, and nothing runs it on a schedule.

## Making a backup

`ops/backup.sh` writes a dated custom-format dump (`anki-<UTC time>.dump`, from
`pg_dump -Fc`), checks that `pg_restore --list` can read it, copies it to
`BACKUP_REMOTE` and checks the copy. It exits non-zero on any failure, never
prints `DATABASE_URL`, and a file named `anki-*.dump` only exists once it is
complete. It does not delete old backups.

```sh
DATABASE_URL=postgres://user:password@host:5432/anki \
BACKUP_REMOTE=remote:anki-backups \
./ops/backup.sh
```

- `BACKUP_REMOTE` is an [rclone](https://rclone.org) destination. Without rclone
  installed it can instead be an existing local folder (used for testing).
- Needs `pg_dump` and `pg_restore` of PostgreSQL 18 or newer on the machine. If
  they are not installed, `PG_DUMP` and `PG_RESTORE` can name another command
  that reads and writes through stdin/stdout, for example with the development
  database in Docker:

  ```sh
  PG_DUMP="docker exec -i anki-db-1 pg_dump" \
  PG_RESTORE="docker exec -i anki-db-1 pg_restore" \
  ```

- The connection string is passed to `pg_dump` as an argument, so on a shared
  machine other users could see it in the process list while it runs.

Not chosen yet, to decide with hosting: the rclone remote, the schedule, how
many backups to keep, and who is told when the script fails.

## Restoring

Always restore into a new, empty database, look at it, and only then point the
server at it. Never restore over the database in use.

1. Get the dump file from the destination (`rclone copy remote:anki-backups/anki-<time>.dump .`).
2. Create an empty database:

   ```sh
   createdb --owner=anki anki_restored
   ```

3. Restore into it:

   ```sh
   pg_restore --dbname=postgres://user:password@host:5432/anki_restored \
     --no-owner --exit-on-error anki-<time>.dump
   ```

   With the Docker database:

   ```sh
   docker exec -i anki-db-1 psql -U anki -d postgres -c "create database anki_restored"
   docker exec -i anki-db-1 pg_restore -U anki --dbname=anki_restored \
     --no-owner --exit-on-error < anki-<time>.dump
   ```

4. Check it: compare the number of rows in each table with what you expect (the
   same `select count(*)` on the old and the restored database), or start the
   server on it and log in.
5. Stop the server, set `DATABASE_URL` to the restored database (or rename the
   databases), start the server. Migrations already applied are in the dump
   (`_sqlx_migrations`), so nothing is applied twice.

The dump holds password hashes and session and link hashes, so keep it as
private as the database. Uploaded audio is never stored, so there is nothing
else to back up. The settings in `.env` and `config/prices.toml` are not in the
database: keep them somewhere safe too.

How the backup was checked: a filled database was backed up with the script to a
local folder, restored into an empty database and the rows of every table
(17 tables) were counted on both sides: identical. This was done with the
Docker database; `rclone` itself has not been run.
