# AInki

A multi-user spaced repetition app written in Rust. You can add cards from anywhere with an internet connection, not only from a desktop.

> **Status:** the first release is deployed on Google Cloud Run: <https://ainki-289950708951.europe-west3.run.app/>. The real AI models and their prices are still open (see [Still open](#still-open)).

## Why I'm building this

I use Anki every day to learn vocabulary. To add cards from other tools, I first built a Java CLI on top of [AnkiConnect](https://foosoft.net/projects/anki-connect/), and it showed me where the current setup falls short:

- **It only works locally.** AnkiConnect is an add-on that runs inside the desktop app, so cards can only be created while Anki is open on that machine. I want an HTTP API I can reach from anywhere.
- **It's single-user.** The data belongs to one desktop profile.
- **Words need context.** A word is much easier to remember when you see it used in a sentence. I want cards that pair a word with example sentences and custom styling, eventually generated with AI, and Anki makes that hard to automate.

So I'm rebuilding it as a web app I control. The Java version is kept in [`java_legacy/`](java_legacy/) for reference.

## Why Rust

Rust's ownership model and type system make whole classes of bugs impossible, and it has a mature spaced repetition ecosystem, including [`fsrs-rs`](https://github.com/open-spaced-repetition/fsrs-rs), the Rust implementation of FSRS, the scheduling algorithm Anki itself uses today.

### How I'm using AI on this project

Claude writes the code.

## What it does

An invite-only web app where you make cards with AI, typed or spoken, and study them with FSRS, with AI spending measured and limited. The details are in the [scope](docs/superpowers/specs/2026-12-13-product-scope.md) and the [design](docs/superpowers/specs/2026-12-14-anki-online-design.md). The design wins where they differ.

- **Accounts.** Only invited people join: an admin creates an invitation link for a named person, who is welcomed by name and chooses a password. An open invitation can be extended or revoked, and a pending one given a new link. Log in and out, change your password, an admin can send a password reset link, suspend or reactivate a user.
- **Decks.** Decks with sub-decks, a learning and a starting language, study settings (new cards and reviews per day, and more under additional settings) and AI settings (including level). Deleting a deck deletes what is inside it; reviews and AI costs are kept.
- **Cards.** The built-in "Language" note type has Word, Translation and Explanation, and makes two cards, one in each direction. Write them by hand, search, edit and delete.
- **Cards with AI.** The add screen has a Word field (required, may be misspelled or misheard) and an optional Sentence field. Each can be typed or spoken: a mic fills only its own field, the recording is transcribed and thrown away. The model checks the word against the sentence, the cards are shown for you to check, edit, change by chat with the AI (going back to any earlier version) or save. If the deck already has a card with that word, it is shown first, to open or change, and the AI is asked only for "Make new card".
- **Study.** FSRS scheduling with Again, Hard, Good and Easy, new and review limits per day.
- **AI limits and costs.** Every AI call is checked against the user's limit first and recorded with its cost afterwards, also when the card is later discarded. The price of each model is in `config/prices.toml`. A daily limit is a twentieth of the monthly one. When the allowance is used up, credits the admin has given by hand pay for the rest.
- **Export.** A deck can be exported as an Anki file (`.apkg`).
- **Admin.** Under "Admin" on the account screen: invitations, users with their spending and limit, reset links, the standard prompt for AI cards, extra instructions for each learning language, and the feedback users send.
- **Languages.** The app is in English, Italian, German and Turkish.

## Architecture

```
src/
├── main.rs      # Starts the server
├── lib.rs       # Builds the router, used by the server and the tests
├── config.rs    # Settings from the environment
├── core/        # Rules and database access. Knows nothing about HTTP.
└── web/         # Axum handlers: parse requests, call core, map results to JSON
app/             # The web app (SvelteKit), built to static files that the server serves
migrations/      # SQL migrations, applied automatically on startup
config/          # The price list of the AI models
prompts/         # The standard prompt for AI cards
tests/           # API tests against a real PostgreSQL
```

The main design rule: **`core` never depends on Axum.** It returns a typed `core::Error`, and `web` decides which status and code each variant becomes.

## Tech stack

- [Axum](https://github.com/tokio-rs/axum): web framework
- [sqlx](https://github.com/launchbadge/sqlx) with PostgreSQL 18: database access and migrations
- [SvelteKit](https://svelte.dev/docs/kit) with TypeScript and Vitest: the web app

## Running locally

Requires a recent stable Rust toolchain (edition 2024), Node.js 26 and Docker.

```sh
cp .env.example .env    # once
npm --prefix app ci && npm --prefix app run build
docker compose up -d && cargo run
```

On startup, the app applies the migrations and listens on <http://localhost:3500>. The API is under `/api`.

### Environment variables

Read at startup from the environment; `cargo run` also reads `.env`. Copy `.env.example` and keep real keys in `.env` only (it is not committed).

| Variable | Default | |
|---|---|---|
| `DATABASE_URL` | none, required | PostgreSQL connection |
| `BIND` | `0.0.0.0:3500` | Address to listen on |
| `COOKIE_SECURE` | `true` | `false` for plain HTTP on your own machine. Leave it `true` behind HTTPS |
| `APP_DIR` | `app/build` | Built web app |
| `AI_PROVIDER` | `openai` | `fake` for made-up answers in tests. An unknown name stops the start |
| `OPENAI_API_KEY` | none | Without it AI calls get no answer and cost nothing |
| `AI_TEXT_MODEL` | none | The OpenAI model that writes cards. It must support structured output |
| `AI_SPEECH_MODEL` | none | The OpenAI model that writes down spoken words and sentences |
| `PRICES_FILE` | `config/prices.toml` | What each AI model costs. Every model in use needs a price, or the server does not start |

For backups, `ops/backup.sh` reads `DATABASE_URL`, `BACKUP_REMOTE`, `PG_DUMP` and `PG_RESTORE` (see [`ops/restore.md`](ops/restore.md)).

### Creating the first admin

```sh
cargo run -- create-admin <username>
```

It asks for the password on standard input. **It echoes the password it is given** (it is not hidden while you type, and a piped one may end up in your shell history), so use it on a machine you trust and change the password afterwards on the account screen. Other users join through an invitation link from the admin screens.

### Trying a prompt

`try_prompt` is the owner's local tool, not part of the server: it is not started with it, and nothing it does is recorded. Each word it tries is paid with your own key.

To try a prompt on a list of words with your own key (each word is paid, and nothing is recorded):

```sh
cargo run --bin try_prompt -- prompts/standard.txt words.txt --learning de --starting it
```

`words.txt` has a word or a sentence on each line; the word wanted from a sentence can follow after a tab. It needs the database running, for the language names.

## Tests

- Each test creates its own temporary database on it and drops it afterward.
- `cargo clippy -- -D warnings` and `cargo fmt --check` for the Rust style.
- `npm --prefix app test` runs the web app's unit tests; `npm --prefix app run check` runs svelte-check.
- `npm --prefix app run e2e` runs the browser tests, after `cd app && npx playwright install chromium` once. They build the app and run the server on port 3501, on a database of their own (`anki_e2e`), made anew each time.
- `ops/check-apkg.py` proves that an exported `.apkg` opens in Anki (instructions in the file).

## Backups

`ops/backup.sh` writes a dated `pg_dump -Fc` file and copies it to `BACKUP_REMOTE`; `ops/restore.md` says how to restore it. The production backup runs nightly, set up in Terraform (see [`infra/README.md`](infra/README.md)).

## Running it in production

Put it behind a reverse proxy that serves HTTPS (the browser allows the microphone only over HTTPS). The proxy **must not buffer request bodies to disk** for the audio upload (`/api/decks/{id}/ai/voice`, 2 MB at most): audio is never stored, and a proxy that writes it to disk would keep it. Set the proxy's buffering for that route to memory or off.

## Still open

- **Real AI models and prices.** `config/prices.toml` has only the fake models. The owner must choose a text and a speech model and enter each one's price, using the highest input rate where a model has more than one. For a speech model, `max_per_call` must cover the longest audio that fits in the 2 MB upload, which at a low bitrate is many minutes, not only the 60 seconds the app records.
- **The microphone on a real phone over HTTPS** has not been checked. Test it with real recordings, early.
