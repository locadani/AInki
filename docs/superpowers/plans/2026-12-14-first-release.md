# First Release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An invite-only flashcard web app where users make cards with AI (typed or spoken) and study them with FSRS, with AI spending measured and limited.

**Architecture:** A Rust/Axum server with a JSON API over PostgreSQL, also serving a SvelteKit app built to static files. `core` holds rules and database access and knows nothing about HTTP; the scheduler and day calculations are pure; every AI call goes through one metered path.

**Tech Stack:** Rust (edition 2024, ≥1.94), axum 0.8, sqlx 0.9 (postgres; sqlite only for export), fsrs 7, chrono + chrono-tz, argon2 0.5, reqwest 0.13, tower-http 0.7, zip; PostgreSQL 17; Svelte 5, SvelteKit with adapter-static, TypeScript, Vitest, Playwright, qrcode.

**Spec:** `docs/superpowers/specs/2026-12-14-anki-online-design.md` (approved; wins over the scope document) and `docs/superpowers/specs/2026-12-13-product-scope.md` (features, screen decisions, error messages). Screens: <https://claude.ai/artifact/4w9Urh3R6sPoNhQpgsGa1i>, copied locally in Task 1.

## Global Constraints

- Anti-goals, any of which fails the release: an AI call that is not recorded and checked against the limits; one user reading or changing another's data; an error that loses what was typed or shows technical text; screens with elements or features nobody asked for.
- `core` never depends on Axum. The scheduler has no database access.
- Every `core` function touching user data takes `user_id` and filters by it.
- Ids are UUIDs. Times are UTC (`timestamptz`). Money is `i64` millionths of a dollar ("micros"), shown in US dollars rounded to cents.
- The daily AI limit counts the calendar day, from midnight in the user's time zone (the phone's); the monthly one counts the calendar month in UTC. The day start hour affects studying only.
- Daily limit = 5% of the monthly limit. Default monthly limit starts at 1.00 dollar (1_000_000 micros).
- One OpenAI key, read from the server's environment, never sent to the browser. Text and speech providers are replaceable.
- Error messages are exactly those in the scope document's table, plus "Use at least 8 characters.".
- App texts live in one file per language (en, it, de, tr); no user-visible string is written in a component.
- Icons are Lucide, copied one by one into one component. No icon library.
- Screen layout, texts and colours follow the mockups. Colours: page `#f3f5f8`, ink `#14213d`, muted `#56627a`, accent `#3b36c9`, danger `#b42318`, border `#c9d0dc`, row border `#e3e7ee`, focus ring `#f0a92e`, mic/Make `#ffc247`, counts new `#1d57c2` / learn `#b42318` / due `#17703b`, success notice `#dff3e6` on `#12582f`. Font Atkinson Hyperlegible Next (self-hosted). Buttons and fields 52px high, radius 12px. One centred column, max 480px wide.
- Database changes are sqlx migrations. Card types and languages are rows, not code.
- Queries use runtime `sqlx::query*` functions (no compile-time macros), so builds need no database.

## Review Focus

1. The phone locks or the tab closes during an AI call: the cost is still recorded (Task 14).
2. A button is tapped twice (Make, Save, a rating): one charge at a time, one note, one review (Tasks 8, 11, 14).
3. The only card left comes back in 1 minute: it is shown, not "Done for today" (Task 11).
4. The session ends or the connection drops while a card is being checked: the text is still there after logging in again (Task 17).
5. A recording from an iPhone (`audio/mp4`) or a very long one: the first works, the second is stopped before it costs money (Tasks 16, 18).

## Choices made in this plan (check these)

These go beyond the spec. Change any before the task that uses it.

| Choice | Task |
|---|---|
| Our own sessions table and cookie (drops `tower-sessions`); sessions last 90 days after last use | 3 |
| Usernames are case-insensitive, at most 40 characters | 3 |
| Reset links expire after 7 days (the mockup has no field for it) | 19 |
| `users.last_seen_at` added (the mockup's "Used today" and "Last used" order need it) | 2 |
| Out-of-range study settings are pulled into range, no message | 6 |
| Scheduling uses FSRS-6 parameters, as Anki does, not fsrs 7's newer default | 10 |
| As in Anki: learning cards due within 20 minutes are shown if nothing else is left; new cards also stop when the review limit is used up; no interval "fuzz" | 10, 11 |
| New texts "Monthly AI limit reached" / "AI cards are available again next month. You can still study and write cards yourself." | 17 |
| AI calls of one user run one at a time | 14 |
| A call the provider refuses costs 0; a call cut off with no answer is recorded at the most it could have cost | 14 |
| Admin cost ranges are UTC dates, like the month; a user's "today" is their own calendar day | 19 |
| Typed input at most 500 characters, recording at most 60 seconds, answer length capped | 16, 18 |
| Admins cannot suspend themselves | 19 |
| The app is titled "Flashcards" until it has a name; no home-screen manifest (unconfirmed in the scope) | 4 |

## What the owner has to provide

| When | Needed |
|---|---|
| Task 1 | Nothing new: Rust is installed (`~/.cargo/bin`, 1.100.1) and Colima may be started for PostgreSQL |
| Before the mockups are committed | Check the files in `docs/mockups/` |
| Task 13 | OpenAI key, and about 10 real recordings |
| Task 15 | Which text and speech models, their current prices, placeholder names and prompt wording |
| Before other users | Hosting with HTTPS and an off-server backup destination (not planned here) |

## Owner's to-do (does not block coding)

- [ ] Check the files in `docs/mockups/` after Task 1; they are committed only after this.
- [ ] While the code is being written, if there is time: test whether OpenAI bills a cut-off call. In a separate OpenAI project, send one request, cut it off after about 1 second, and look at that project's usage a few minutes later.
- [ ] Discuss hosting and backups (later).

## File structure

```
src/
  main.rs            start the server or a subcommand
  lib.rs             build_router(AppState), used by main and tests
  config.rs          environment variables
  bin/try_prompt.rs  owner's prompt test command
  core/              mod.rs error.rs db.rs time.rs password.rs sessions.rs users.rs
                     links.rs decks.rs languages.rs notes.rs study.rs limits.rs
                     prompts.rs cards_ai.rs admin.rs feedback.rs export.rs
  core/scheduler/    mod.rs (pure)
  core/ai/           mod.rs (traits, metered calls) openai.rs fake.rs prices.rs
  web/               mod.rs error.rs session.rs auth.rs account.rs decks.rs notes.rs
                     study.rs ai.rs admin.rs export.rs
migrations/          0001_accounts.sql 0002_decks.sql 0003_cards.sql 0004_ai_and_admin.sql 0005_languages.sql
tests/               common/mod.rs auth.rs schema.rs decks.rs notes.rs study.rs ai.rs
                     admin.rs export.rs isolation.rs
prompts/standard.txt
config/prices.toml
app/                 SvelteKit project
  src/lib/           api.ts i18n/ components/ format.ts draft.ts
  src/routes/        one folder per screen
  e2e/               Playwright tests
ops/                 backup.sh restore.md
compose.yaml
```

---

# Milestone 1: accounts, working end to end

### Task 1: Tooling and an empty server on PostgreSQL

**Files:**
- Create: `compose.yaml`, `.env.example`, `src/lib.rs`, `src/config.rs`, `src/core/error.rs`, `src/web/error.rs`, `tests/common/mod.rs`, `tests/health.rs`
- Modify: `Cargo.toml`, `src/main.rs`, `src/core/{mod,db}.rs`, `src/web/mod.rs`, `.gitignore`, `README.md`
- Delete: `src/core/{auth,deck,deck_utils,user}.rs`, `src/web/{auth,decks}.rs`, `templates/`, `migrations/0001_create_users.sql`, `migrations/0002_create_decks.sql`

**Interfaces:**
- Produces: `config::Config::from_env() -> Config { database_url, bind, cookie_secure: bool, app_dir: PathBuf }` (env `DATABASE_URL`, `BIND` default `0.0.0.0:3500`, `COOKIE_SECURE` default true, `APP_DIR` default `app/build`)
- Produces: `lib::AppState { pool: PgPool, config: Arc<Config> }`, `lib::build_router(state) -> Router`
- Produces: `core::Error` (variants below) and `core::Result<T>`; `web::error::ApiError` implementing `From<core::Error>` and `IntoResponse` as `{"error": code, ...extra}`

| `core::Error` | status | code |
|---|---|---|
| `WrongLogin` | 401 | `wrong_login` |
| `NotLoggedIn` | 401 | `not_logged_in` |
| `Suspended` | 403 | `suspended` |
| `NotFound` | 404 | `not_found` |
| `UsernameTaken`, `DeckNameTaken`, `Stale` | 409 | `username_taken`, `deck_name_taken`, `stale` |
| `EmptyFields`, `PasswordTooShort`, `WrongCurrentPassword`, `BadPromptFile`, `NothingHeard` | 400 | `empty_fields`, `password_too_short`, `wrong_current_password`, `bad_prompt_file`, `nothing_heard` |
| `DeadLink` | 410 | `dead_link` |
| `WordProblem { heard: String }` | 422 | `word_problem` |
| `AiLimit(LimitStatus)` (added in Task 14) | 429 | `ai_limit` |
| `AiSilent` | 502 | `ai_silent` |
| `Db(sqlx::Error)`, `Internal(String)` | 500 | `failed` |

- [ ] **Step 1:** Commit the two spec files and this plan on the current branch (`git add docs/superpowers` only, not `.DS_Store`), then branch `git switch -c feat/first-release`.
- [ ] **Step 2:** `export PATH="$HOME/.cargo/bin:$PATH"` if `cargo` is not found; `colima start`. `compose.yaml` runs `postgres:17` on port 5432; `.env.example` has `DATABASE_URL=postgres://anki:anki@localhost:5432/anki`, `COOKIE_SECURE=false`. Verify: `rustc --version` ≥ 1.94 and `docker compose up -d` leaves the database healthy.
- [ ] **Step 3:** Save the mockups: list the artifact's files and save every `project/*` file to `docs/mockups/`. Leave that folder untracked until the owner has checked it, then commit it; never `git add -A` or `git add docs` before that. Add `.env`, `app/node_modules`, `app/build` to `.gitignore`. If the artifact cannot be reached, stop and ask.
- [ ] **Step 4:** Write the failing tests

```rust
#[sqlx::test]
async fn health_answers(pool: PgPool) {
    let (status, _) = common::Client::new(pool).get("/api/health").await;
    assert_eq!(status, 200);
}
#[test]
fn database_errors_show_no_technical_text() {
    let body = body_of(ApiError::from(core::Error::Db(sqlx::Error::PoolTimedOut)));
    assert_eq!(body, json!({"error": "failed"}));
}
```

`common::Client` wraps `build_router` and calls it with `tower::ServiceExt::oneshot`, keeping cookies: `get/post/put/patch/delete(path, json) -> (StatusCode, Value)`.
- [ ] **Step 5:** Run `cargo test`. Expected: FAIL to compile.
- [ ] **Step 6:** Implement; remove the `askama` and `tower-sessions` dependencies. `Db` and `Internal` are logged with `tracing::error!` when turned into a response. `db::connect(url)` runs `sqlx::migrate!()`. All API routes live under `/api`.
- [ ] **Step 7:** Run `cargo test`. Expected: PASS.
- [ ] **Step 8:** Update the README: Claude writes the code (remove "written by hand" and "Why Rust"'s learning claim), PostgreSQL, `docker compose up -d && cargo run`. Commit `feat: replace SQLite prototype with PostgreSQL API skeleton`.

### Task 2: Database schema

**Files:** Create `migrations/0001_accounts.sql` … `0005_languages.sql`, `tests/schema.rs`

**Interfaces:** Produces these tables. All ids `uuid primary key default gen_random_uuid()` unless shown; `created_at timestamptz not null default now()` where listed.

```sql
users(id, username text not null, password_hash text not null, is_admin bool not null default false,
      suspended bool not null default false, monthly_limit_micros bigint, app_language text not null default 'en',
      day_start_hour smallint not null default 4, time_zone text not null default 'UTC',
      last_seen_at timestamptz, created_at)            -- unique (lower(username))
links(token_hash bytea primary key, kind text check (kind in ('invite','reset')),
      user_id uuid references users, expires_at timestamptz not null, used_at timestamptz)
sessions(token_hash bytea primary key, user_id uuid not null references users on delete cascade,
      expires_at timestamptz not null)
languages(code text primary key, english_name text not null)
decks(id, user_id uuid not null references users, parent_id uuid references decks, name text not null,
      deleted_at timestamptz, created_at)
  -- unique index (user_id, parent_id, lower(name)) NULLS NOT DISTINCT where deleted_at is null
deck_settings(deck_id uuid primary key references decks, new_per_day int not null default 20,
      reviews_per_day int not null default 200, retention_percent int not null default 90,
      learning_steps int[] not null default '{1,10}', relearning_step int not null default 10,
      max_interval_years int not null default 100, level text not null default 'B1',
      focus text not null default '', detail text not null default 'normal', ai_note text not null default '')
deck_languages(deck_id uuid primary key references decks,
      learning_code text not null references languages, starting_code text not null references languages)
note_types(id, name text not null unique, field_names text[] not null)
card_layouts(id, note_type_id uuid not null references note_types, position int not null,
      front_fields text[] not null, back_fields text[] not null)
notes(id, deck_id uuid not null references decks, note_type_id uuid not null references note_types,
      fields jsonb not null, deleted_at timestamptz, created_at)
cards(id, note_id uuid not null references notes, layout_id uuid not null references card_layouts,
      state text not null default 'new' check (state in ('new','learning','review','relearning')),
      step int not null default 0, due_at timestamptz, stability real, difficulty real,
      last_review_at timestamptz, deleted_at timestamptz)        -- unique (note_id, layout_id)
reviews(id, card_id uuid not null references cards, reviewed_at timestamptz not null,
      rating smallint check (rating between 1 and 4), state_before text not null)
ai_costs(id, user_id uuid not null references users, at timestamptz not null default now(),
      kind text check (kind in ('transcription','new_card','regeneration')), provider text not null,
      model text not null, deck_id uuid references decks, subject text not null default '',
      cost_micros bigint not null default 0)                     -- index (user_id, at)
prompts(id, uploaded_at timestamptz not null default now(), body text not null)
feedback(id, user_id uuid not null references users, at timestamptz not null default now(), message text not null)
app_settings(id bool primary key default true check (id), default_monthly_limit_micros bigint not null)
```

Seeds: `app_settings` 1_000_000; note type `Language` with fields `{Word,Translation,Explanation}` and layouts 1 `front {Word}` / `back {Translation,Explanation}`, 2 `front {Translation}` / `back {Word,Explanation}`; languages in `0005`.

- [ ] **Step 1:** Write failing tests in `tests/schema.rs`: two top decks `Turkish`/`turkish` for one user violate the unique index; the same name is accepted under another parent, for another user, and after the first is deleted; `count(*) from languages >= 183` and `tr` is `Turkish`; layout count is 2; default limit is `1_000_000`.
- [ ] **Step 2:** Run `cargo test --test schema`. Expected: FAIL, relation does not exist.
- [ ] **Step 3:** Write the migrations. Generate `0005` once from the official ISO 639-2 list (`https://www.loc.gov/standards/iso639-2/ISO-639-2_utf-8.txt`), rows with a two-letter code, first English name.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit `feat: add database schema`.

### Task 3: Accounts, sessions and links

**Files:** Create `src/core/{password,sessions,users,links}.rs`, `src/web/{session,auth,account}.rs`, `tests/auth.rs`, `tests/isolation.rs`; modify `src/main.rs`, `tests/common/mod.rs`

**Interfaces:**
- Produces: `password::hash(&str) -> String`, `password::verify(&str, &str) -> bool`; `password::check_new(&str) -> Result<()>` (≥ 8 characters)
- Produces: `sessions::create(pool, user_id) -> String` (token), `sessions::user(pool, token) -> Option<CurrentUser>` (slides expiry 90 days, sets `last_seen_at`, `None` if suspended), `sessions::end(pool, token)`, `sessions::end_all(pool, user_id, except: Option<&str>)`
- Produces: `links::create(pool, LinkKind, user_id: Option<Uuid>, expires_in_days: i64) -> String`; `links::kind_of(pool, token) -> Result<LinkKind>`; `links::accept_invite(pool, token, NewAccount { username, password, app_language, time_zone }) -> Result<Uuid>`; `links::use_reset(pool, token, new_password) -> Result<()>`
- Produces: `web::session::{AuthUser { id, is_admin }, AdminUser}` extractors; cookie `session`, HttpOnly, SameSite=Lax, Secure per config; the database holds only the SHA-256 of tokens
- Produces routes: `POST /api/login {username,password,time_zone}`, `POST /api/logout`, `GET /api/me` → `{id, username, is_admin, app_language, day_start_hour, time_zone}`, `PATCH /api/me {app_language?, day_start_hour?, time_zone?}`, `POST /api/me/password {current, new}`, `GET /api/links/{token}` → `{kind}`, `POST /api/links/{token}/invite`, `POST /api/links/{token}/reset {password}`
- Produces: subcommand `cargo run -- create-admin <username>` (password read from stdin)
- Produces test helpers: `common::user(&pool, name) -> (Client, Uuid)`, `common::admin(&pool) -> (Client, Uuid)`, both logged in

- [ ] **Step 1:** Write failing tests in `tests/auth.rs`, one per line:
  - login with the right password → 200 and `/api/me` works; wrong password and unknown user both → `wrong_login`
  - suspended user: right password → `suspended`; wrong password → `wrong_login`; an existing session → 401
  - `ANNA` logs in as `anna`; a second `Anna` account → `username_taken`
  - invite works once (second use `dead_link`), expired → `dead_link`, a failed accept (`password_too_short`, `username_taken`) does not use it up
  - reset sets the password and ends all sessions; changing the password keeps this session and ends the others; wrong current → `wrong_current_password`
  - logout ends the session; restarting the router (new `build_router`, same pool) keeps it
  - an invalid time zone name is stored as `UTC`
- [ ] **Step 2:** Run `cargo test --test auth`. Expected: FAIL.
- [ ] **Step 3:** Implement. `accept_invite` marks the link used in the same transaction as the insert (`UPDATE … WHERE used_at IS NULL … RETURNING`).
- [ ] **Step 4:** Start `tests/isolation.rs` with a table-driven test: user A's resources, user B's client, each route → 404. Every later task with an id in a route adds rows here.
- [ ] **Step 5:** Run `cargo test`. Expected: PASS. Commit `feat: add accounts, sessions and single-use links`.

### Task 4: App shell and shared components

**Files:** Create `app/` (SvelteKit, TypeScript, adapter-static with `fallback: 'index.html'`), `app/src/lib/{api.ts,format.ts}`, `app/src/lib/i18n/{index.ts,en.json,it.json,de.json,tr.json}`, `app/src/lib/components/{Button,SaveButton,ScreenHeader,Field,Select,Dialog,Notice,SettingRow,ShareLink,DeckRow,Icon}.svelte`; modify `src/lib.rs` (serve `config.app_dir`, unknown non-API paths → `index.html`)

**Interfaces:**
- Produces: `api<T>(method, path, body?) : Promise<T>`, throwing `ApiError { code: string, data: any }`; network failure or non-JSON → code `failed`
- Produces: `t(key: string, params?): string`, `setLanguage(code)`, initial language from the browser among en/it/de/tr else en; `errorText(code): string` with key `error.<code>`
- Produces components (props mirror the mockup file of the same name):

| Component | Props |
|---|---|
| Button | `label, kind, icon?, disabled?, onpress`; kinds `primary, secondary, danger, dangerOutline, link, underlined, row, dangerRow, menu, dangerMenu` |
| SaveButton | `current, saved, onsave, label?, icon?`; disabled when `JSON.stringify` of both is equal |
| ScreenHeader | `title, backLabel, onback, onmenu?` |
| Field | `label, value` (bindable), `hideLabel?, type?, placeholder?, hint?, maxlength?, autocomplete?, rows?, list?` |
| Select | `label, value` (bindable), `options: {value,label}[], hideLabel?` |
| Dialog | `title, text?, headline?, sub?, rows?, error?, cancelLabel?, oncancel?, confirmLabel?, onconfirm?, danger?`, children for fields |
| Notice | `text, kind: 'success' \| 'error' \| 'toast'` |
| SettingRow | `label, value` (bindable), `tip, open, ontip` |
| ShareLink | `url, note?` (Copy link / Copied, Send via `navigator.share`) |
| DeckRow | `name, level, hasChildren, expanded, counts: {new,learn,due}, ontoggle, onopen, onadd` |
| Icon | `name, size?` |

- [ ] **Step 1:** Write failing Vitest tests: every language file has the same keys and the same `{placeholders}` as `en.json`; every `core::Error` code in Task 1's table has an `error.<code>` or is one of `not_found, stale, word_problem, ai_limit`; `errorText('unknown_code')` equals the `failed` text; `SaveButton` is disabled for equal objects and enabled after one field changes.
- [ ] **Step 2:** Run `npm --prefix app test`. Expected: FAIL.
- [ ] **Step 3:** Implement. Error texts are the scope table's, in all four languages; `not_logged_in` = "Please log in again.".
- [ ] **Step 4:** Add a Rust test: with `app_dir` pointing at a temp folder holding `index.html`, `GET /decks/abc` returns it and `GET /api/nope` is 404.
- [ ] **Step 5:** Run `npm --prefix app test && npm --prefix app run build && cargo test`. Expected: PASS. Commit `feat: add app shell and shared components`.

### Task 5: Account screens

**Files:** Create routes `app/src/routes/{login,invite/[token],reset/[token],account}/+page.svelte`, `app/src/routes/+layout.svelte`, `app/e2e/account.spec.ts`, `app/playwright.config.ts`

**Interfaces:**
- Consumes: Task 3 routes, Task 4 components
- Produces: layout that loads `/api/me`, redirects to `/login` when 401 (showing "Please log in again." only if a session had existed), applies `app_language`, and sends the browser's time zone by `PATCH /api/me` when it differs
- Produces: Playwright setup that builds the app, runs the server on a fresh database with an admin `owner` / `password123`, `AI_PROVIDER=fake`

- [ ] **Step 1:** Write the failing browser test: log in → decks screen; wrong password keeps both fields and shows "Wrong username or password."; change password then log in with the new one; log out; an invalid `/invite/x` shows only "This link no longer works. Ask for a new one.".
- [ ] **Step 2:** Run `npm --prefix app run e2e`. Expected: FAIL.
- [ ] **Step 3:** Implement the screens as in `docs/mockups/Main.dc.html` (`isLogin`, `isInvite`, `isReset`, `isDeadLink`, `isAccount`). "Passwords don't match" is checked in the app. Account: day start (tooltip) and app language behind one SaveButton, Change password dialog, Log out. "Send feedback" and the Admin section arrive in Task 20.
- [ ] **Step 4:** Run e2e. Expected: PASS. Commit `feat: add account screens`.

---

# Milestone 2: decks and cards by hand

### Task 6: Decks API

**Files:** Create `src/core/{decks,languages}.rs`, `src/web/decks.rs`, `tests/decks.rs`

**Interfaces:**
- Produces: `decks::list(pool, user) -> Vec<Deck { id, parent_id, name }>` sorted by name; `decks::create(pool, user, NewDeck { name, parent_id: Option<Uuid>, learning: Option<String>, starting: Option<String> }) -> Result<Uuid>`; `decks::rename`; `decks::delete`; `decks::owned(pool, user, id) -> Result<Deck>` (`NotFound` otherwise); `decks::subtree(pool, user, id) -> Vec<Uuid>` (self first, not deleted); `decks::languages_of(pool, deck_id) -> (Language, Language)` (walks to the top deck)
- Produces: `decks::Settings` (the `deck_settings` columns, serde), `decks::settings`, `decks::save_settings`
- Produces routes: `GET /api/languages`, `GET/POST /api/decks`, `GET /api/decks/{id}` → `{id, parent_id, name, learning, starting}`, `PATCH /api/decks/{id} {name}`, `DELETE /api/decks/{id}`, `GET/PUT /api/decks/{id}/settings`

- [ ] **Step 1:** Write failing tests:
  - name trimmed, case kept; `turkish` after `Turkish` → `deck_name_taken`; same name under another parent is fine
  - empty name, or top deck without both languages → `empty_fields`
  - subdeck has no languages of its own, reports the top deck's, and copies its parent's settings (later changes to the parent do not follow)
  - deleting a parent marks all decks, notes and cards inside deleted; `reviews` and `ai_costs` rows remain
  - settings are clamped: new/reviews 0–9999, retention 70–99, 1–5 learning steps each 1–1440, relearning 1–1440, years 1–100; `focus` and `ai_note` ≤ 200 characters
  - isolation rows: all routes above; creating a deck with another user's `parent_id` → 404
- [ ] **Step 2:** Run `cargo test --test decks`. Expected: FAIL.
- [ ] **Step 3:** Implement (`subtree` with a recursive CTE).
- [ ] **Step 4:** Run `cargo test`. Expected: PASS. Commit `feat: add decks and deck settings API`.

### Task 7: Deck screens

**Files:** Create routes `app/src/routes/+page.svelte` (list), `decks/new`, `decks/[id]`, `decks/[id]/settings`; `app/e2e/decks.spec.ts`

**Interfaces:**
- Consumes: Task 6 routes
- Produces: `lib/decks.ts`: `tree(decks): Node[]`, `path(decks, id): string` ("Turkish › Verbs"), `languageName(code, englishName, appLanguage)` via `Intl.DisplayNames`, falling back to the English name

- [ ] **Step 1:** Failing Vitest tests for `tree` (orphan-free nesting at depth 3) and `languageName` (`tr` in `it` → `turco`; unknown code → English name). Failing browser test: create `Turkish` (Turkish from Italian), create `Verbs` inside it, chevron shows it, rename, "You already have a deck with that name.", delete `Turkish` with a warning naming `Verbs`.
- [ ] **Step 2:** Run both. Expected: FAIL.
- [ ] **Step 3:** Implement as mockups `isHome`, `noDecks`, `isNew`, `isSettings`, the deck menu and dialogs. Open chevrons are kept in `localStorage`. Counts show 0 until Task 12. Under Study only new and reviews per day are visible; the rest under "Additional settings". Tooltips close on a tap elsewhere.
- [ ] **Step 4:** Run tests. Expected: PASS. Commit `feat: add deck screens`.

### Task 8: Notes and cards API

**Files:** Create `src/core/notes.rs`, `src/web/notes.rs`, `tests/notes.rs`

**Interfaces:**
- Produces: `notes::Fields { word, translation, explanation }` (stored as `{"Word":…,"Translation":…,"Explanation":…}`)
- Produces: `notes::create(pool, user, deck_id, note_id: Uuid, &Fields) -> Result<()>` (one note, one card per layout); `notes::search(pool, user, deck_id, query: &str) -> Vec<NoteRow { id, word, translation }>` over the subtree; `notes::get`, `notes::update`, `notes::delete`
- Produces routes: `GET /api/decks/{id}/notes?q=`, `POST /api/decks/{id}/notes {id, word, translation, explanation}`, `GET/PUT/DELETE /api/notes/{id}`

- [ ] **Step 1:** Write failing tests:
  - create makes exactly 2 `new` cards; posting the same `id` again changes nothing and returns 200
  - empty word or translation (after trim) → `empty_fields`; empty explanation is saved; a field over 10_000 characters is refused
  - update leaves both cards' `state`, `due_at`, `stability` untouched
  - search is case-insensitive over word and translation, includes subdecks only downward, and treats `%` and `_` literally
  - delete marks note and both cards
  - isolation rows, including posting into another user's deck and reusing another user's note id (→ 404, nothing changed)
- [ ] **Step 2:** Run `cargo test --test notes`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS. Commit `feat: add notes and cards API`.

### Task 9: Card screens

**Files:** Modify `app/src/routes/decks/[id]/+page.svelte`; create `decks/[id]/add/+page.svelte`, `cards/[id]/+page.svelte`, `lib/components/CardFields.svelte`, `app/e2e/cards.spec.ts`

**Interfaces:**
- Produces: `CardFields { fields (bindable), editing: boolean }`, used by the check screen and edit card
- Produces: the add route with states `input` and `check`; in this task `input` has only "Write it yourself"

- [ ] **Step 1:** Failing browser test: write a card by hand → "2 cards saved to Turkish" and still on the add screen; search finds it; edit (Save disabled until a change); "Fill in all the fields." keeps the text; delete ("Both directions are deleted.").
- [ ] **Step 2:** Run it. Expected: FAIL.
- [ ] **Step 3:** Implement as mockups `isCards`, `isCard`, `isPreview` (hand-written: no "Heard", no Regenerate). The note id is made in the browser (`crypto.randomUUID()`) when the check screen opens. Edit card bottom row: delete and save icons (regenerate arrives in Task 17).
- [ ] **Step 4:** Run it. Expected: PASS. Commit `feat: add card screens`.

---

# Milestone 3: studying

### Task 10: Day clock and scheduler

**Files:** Create `src/core/time.rs`, `src/core/scheduler/mod.rs` (unit tests in both files)

**Interfaces:**
- Produces: `DayClock { zone: chrono_tz::Tz, start_hour: u32 }` with `day_of(DateTime<Utc>) -> NaiveDate`, `start_of(NaiveDate) -> DateTime<Utc>`
- Produces:

```rust
pub enum State { New, Learning, Review, Relearning }
pub enum Rating { Again = 1, Hard = 2, Good = 3, Easy = 4 }
pub struct Schedule { pub state: State, pub step: usize, pub stability: Option<f32>, pub difficulty: Option<f32>,
                      pub due: Option<DateTime<Utc>>, pub last_review: Option<DateTime<Utc>> }
pub struct Params { pub retention: f32, pub learning_steps: Vec<u32>, pub relearning_step: u32, pub max_interval_days: u32 }
pub fn next(card: &Schedule, rating: Rating, now: DateTime<Utc>, p: &Params, clock: &DayClock) -> Schedule
```

Rules: memory from `FSRS::new(&fsrs::FSRS6_DEFAULT_PARAMETERS)` and `next_states(state, retention, days)` (`stability_fast` = `stability`), updated on every rating; `days` = `day_of(now) - day_of(last_review)`.
- New/Learning: Again → step 0; Hard → on step 0 the mean of steps 0 and 1 (one step: 1.5×), later steps repeat; Good → next step, or graduate after the last; Easy → graduate.
- Review: Again → Relearning with `relearning_step`; Hard/Good/Easy → FSRS intervals rounded to whole days, `hard ≥ 1`, `good ≥ hard+1`, `easy ≥ good+1`, then capped at `max_interval_days`.
- Relearning: Again → repeat; Hard → 1.5× step; Good → Review; Easy → Review, at least one day more than Good.
- Learning steps are due `now + minutes`; review intervals are due `clock.start_of(day_of(now) + n)`.

- [ ] **Step 1:** Write failing tests with `Params { 0.90, [1,10], 10, 36500 }`:
  - new card: due in 60 s / 330 s / 600 s for Again/Hard/Good (state Learning); Easy → Review, ≥ 1 day
  - Good on step 1 → Review; its interval < Easy's from the same card
  - review card: Again → Relearning due +10 min, stability lower; intervals strictly ordered hard < good < easy
  - no interval above `max_interval_days`
  - `day_of` at 03:59 Europe/Rome with start 4 is the previous date; at 04:00 the same date
  - start hour 2 on the spring-forward day (`2027-03-28`, Europe/Rome) returns 01:00 UTC; on the autumn day (`2027-10-31`) returns the first 02:00
- [ ] **Step 2:** Run `cargo test scheduler time`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS. Commit `feat: add FSRS scheduler and day clock`.

### Task 11: Study queue and counts

**Files:** Create `src/core/study.rs`, `src/web/study.rs`, `tests/study.rs`; modify `src/web/decks.rs`

**Interfaces:**
- Consumes: `scheduler::next`, `DayClock`, `decks::subtree`
- Produces: `study::counts(pool, user, now) -> HashMap<Uuid, Counts { new, learn, due }>`, each deck as if it were the opened one; `GET /api/decks` adds `counts`
- Produces: `study::next_card(pool, user, deck_id, now) -> Option<StudyCard { card_id, front: Vec<String>, back: Vec<String>, previews: [i64; 4] /* seconds */, seen: Option<DateTime<Utc>> }>`
- Produces: `study::rate(pool, user, card_id, rating, seen, now) -> Result<()>` (`Stale` if `seen` differs from the card's `last_review_at`)
- Produces routes: `GET /api/decks/{id}/study` → `{card: StudyCard | null, day_start_hour}`, `POST /api/cards/{id}/review {rating, seen}`

Counting: studied today = rows in `reviews` since `start_of(today)` with `state_before` `new` or `review`, in a deck's subtree. For each deck, bottom-up: `available = min(limit - studied, own + sum(children's available))`, for reviews first, then new with `min(its new allowance, review allowance - available reviews)`. Limits above the opened deck are ignored. `learn` = learning/relearning cards due before the next day start.

Order: learning cards with `due_at ≤ now`; then new or review picked at random in proportion to what is left; if neither, the earliest learning card due within 20 minutes.

- [ ] **Step 1:** Write failing tests:
  - 30 new cards, default limit → count 20; after rating 20 new, 0; next day, 10
  - parent limit 5, subdeck limit 3, 10 cards in each → parent row new 5, subdeck row 3; opening the subdeck ignores the parent's limit
  - reviews per day 0 → no new cards either
  - one new card rated Good (due +10 min) is still returned; rated Easy → `null`
  - rating stores `state_before` and the schedule; a second rating with the old `seen` → `stale`, one `reviews` row
  - deleted notes are never returned or counted
  - a day start change moves which reviews count as today's
  - isolation rows for both routes
- [ ] **Step 2:** Run `cargo test --test study`. Expected: FAIL.
- [ ] **Step 3:** Implement. The allocation over the deck tree is a pure function with its own unit tests; `rate` locks the card row (`FOR UPDATE`).
- [ ] **Step 4:** Run `cargo test`. Expected: PASS. Commit `feat: add study queue and daily counts`.

### Task 12: Study screen

**Files:** Create `app/src/routes/decks/[id]/study/+page.svelte`, `app/e2e/study.spec.ts`; modify `lib/format.ts`, the list and deck pages

**Interfaces:** Produces `interval(seconds, t): string` → `1 min`, `6 min` (330), `10 min`, `4 days`, `2 months`, `1 year`

- [ ] **Step 1:** Failing tests: the `interval` examples above; browser: add a card, Study, Show answer, see `1 min / 6 min / 10 min` on the first three buttons, rate Easy on both, see "Done for today", go back, tap Study → "Nothing to study" popup.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement as mockup `isStudy`: front large; answer in accent colour with the explanation aligned left; `stale` just loads the next card; a failed rating shows the error above the buttons and keeps the card. Wire Study and the list counts.
- [ ] **Step 4:** Run. Expected: PASS. Commit `feat: add study screen`.

---

# Milestone 4: AI cards

### Task 13: Speech recognition trial (can run any time after Task 1)

**Files:** Create `ops/try-speech.sh`, `docs/speech-trial.md`

- [ ] **Step 1:** Ask the owner for the key and about 10 phone recordings of the kind "add *kitap*, from the sentence …" with the request in one language and the words in another. Keep the audio out of git.
- [ ] **Step 2:** Script: send each file to the candidate transcription model(s), with and without naming the deck's languages in the prompt, and print transcript and reported usage.
- [ ] **Step 3:** Record in `docs/speech-trial.md` how often the foreign word is spelled right, and recommend a model. If it is poor, stop and discuss with the owner before Task 18.
- [ ] **Step 4:** Commit `docs: record speech recognition trial`.

### Task 14: Limits and metered AI calls

**Files:** Create `src/core/limits.rs`, `src/core/ai/{mod,fake,prices}.rs`, `config/prices.toml`, `tests/ai.rs`; modify `src/config.rs`, `Cargo.toml` (`async-trait`)

**Interfaces:**
- Produces:

```rust
pub enum Usage { Tokens { input: u64, output: u64 }, Seconds(f64) }
pub struct Reply { pub text: String, pub usage: Usage }
#[async_trait] pub trait TextModel { fn id(&self) -> ModelId;
    async fn complete(&self, prompt: &str, schema: &serde_json::Value) -> Result<Reply, AiError>; }
#[async_trait] pub trait SpeechModel { fn id(&self) -> ModelId;
    async fn transcribe(&self, audio: Vec<u8>, mime: &str, hint: &str) -> Result<Reply, AiError>; }
pub struct ModelId { pub provider: String, pub model: String }
impl Prices { pub fn load(path) -> Result<Prices>; pub fn cost_micros(&self, &ModelId, &Usage) -> Option<i64>; }
```
- Produces: `limits::status(pool, user, now) -> LimitStatus { used_today, left_today, used_month, left_month, reached: Option<Period> }` (serialised into the `ai_limit` error as micros plus `period: "day" | "month"`)
- Produces: `AiService { text, speech, prices, locks }` with `text(&self, Meta { user_id, kind, deck_id, subject }, prompt, schema) -> Result<String>` and `speech(&self, Meta, audio, mime, hint) -> Result<String>`; added to `AppState`
- Produces: `AI_PROVIDER` (`openai` default, `fake`), `PRICES_FILE`; `fake::Fake` with scripted replies, a delay and a call counter; unscripted (as in browser tests) it answers a fixed card or transcript, reports `problem` for input containing `__problem__` and fails for `__silent__`

`prices.toml` entries: `provider, model, input_per_million, output_per_million, per_minute` (dollars). Tokens × dollars-per-million = micros; round up.

Order inside every call, all on a spawned task so a dropped request cannot cancel it: take the user's lock → check limit → insert `ai_costs` row holding the most the call could cost → call provider (60 s timeout) → replace it with the real cost (and, for transcription, `subject` = transcript). `AiError` is `Refused` (the provider answered with an error: cost becomes 0) or `NoAnswer` (timeout or broken connection: the maximum stays, also after a crash).

The maximum comes from `Prices::max_cost_micros(&ModelId, prompt_bytes)`: for text, one input token per prompt byte plus 1_500 output tokens; for speech, a `max_per_call` dollar value on the model's price entry.

`today` is the sum of rows since 00:00 of the current date in the user's time zone; `month` is the sum since the 1st 00:00 UTC.

- [ ] **Step 1:** Write failing tests:
  - limit 1_000_000: daily is 50_000; a user with 49_999 spent today may call; with 50_000 → `ai_limit` period `day` and the provider is not called
  - month reached → period `month`; a user's own limit overrides the default; changing the default moves only users without their own
  - the day starts at 00:00 in the user's zone (a `Europe/Rome` cost at 23:30 UTC in winter belongs to the next day); changing the day start hour does not change `used_today`
  - the month starts at 00:00 UTC on the 1st, whatever the user's zone
  - `Refused` → `ai_silent` and one row with cost 0; `NoAnswer` → `ai_silent` and one row with the maximum cost
  - the caller's future is dropped mid-call → the row ends up with the cost
  - two simultaneous calls with room for one: one succeeds, one gets `ai_limit`, provider called once
  - price cost rounds up; a configured model missing from the price list stops startup with an error
- [ ] **Step 2:** Run `cargo test --test ai`. Expected: FAIL.
- [ ] **Step 3:** Implement. No other code may hold a `TextModel` or `SpeechModel`: keep the fields private to `core::ai`.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS. Commit `feat: add metered AI calls and spending limits`.

### Task 15: Standard prompt, OpenAI provider, try-prompt command

**Files:** Create `prompts/standard.txt`, `src/core/prompts.rs`, `src/core/ai/openai.rs`, `src/bin/try_prompt.rs`; modify `config/prices.toml`, `.env.example`

**Interfaces:**
- Produces: `prompts::current(pool) -> String` (latest upload, else the file built in with `include_str!`), `prompts::upload(pool, bytes) -> Result<()>`, `prompts::fill(template, &Values) -> String`
- Produces: `openai::{Text, Speech}` implementing the Task 14 traits; env `OPENAI_API_KEY`, `AI_TEXT_MODEL`, `AI_SPEECH_MODEL`; without a key the server starts and AI calls answer `ai_silent`
- Produces: `cargo run --bin try_prompt -- <prompt-file> <words-file> --learning <code> --starting <code>`, printing the three fields per line and the total cost

- [ ] **Step 1 (gate):** Agree with the owner: models and their current prices (from OpenAI's pricing page), placeholder names, and the wording. Starting proposal for names: `{{learning_language}}`, `{{starting_language}}`, `{{level}}`, `{{focus}}`, `{{detail}}`, `{{note}}`, `{{input}}`, `{{target}}`, `{{current_card}}`, `{{hints}}`. Base the wording on `java_legacy/.../repository/ChatGptRepository.java` and the scope's rules (explanation = example sentence split with dashes, its translation, short grammar note; sentence input is the example; verbs as infinitive; typos corrected; problem reported when the word cannot be worked out).
- [ ] **Step 2:** Write failing tests with the agreed names: every placeholder is replaced; a placeholder inside a user value is left as typed (single pass); an empty value leaves no `{{…}}`; upload refuses empty, non-UTF-8, control bytes, and over 65_536 bytes (`bad_prompt_file`); the latest upload wins.
- [ ] **Step 3:** Run `cargo test prompts`. Expected: FAIL.
- [ ] **Step 4:** Implement. The reply format is a JSON schema passed by code, not text in the prompt file, so an upload cannot break it. OpenAI requests use structured output, a maximum output of 1_500 tokens, and report the provider's own usage numbers.
- [ ] **Step 5:** Run `cargo test`, then with the owner run `try_prompt` on their word list and adjust the wording until they accept it. Commit `feat: add standard prompt and OpenAI provider`.

### Task 16: AI card API

**Files:** Create `src/core/cards_ai.rs`, `src/web/ai.rs`; extend `tests/ai.rs`

**Interfaces:**
- Consumes: `AiService`, `prompts`, `decks::{owned, languages_of, settings}`
- Produces: `Draft { word, translation, explanation, understood_word: String, from_sentence: bool }`; reply schema adds `problem: bool`
- Produces routes:
  - `POST /api/decks/{id}/ai/card {text, target}` → `Draft`
  - `POST /api/decks/{id}/ai/voice` (multipart `audio`, body limit 10 MB) → `{heard} + Draft`
  - `POST /api/decks/{id}/ai/regenerate {word, translation, explanation, hints}` → `Draft`; saves nothing

- [ ] **Step 1:** Write failing tests with `Fake`:
  - deck settings and languages reach the prompt; a subdeck uses the top deck's languages
  - `problem: true` → `word_problem` with the input as `heard`, cost recorded
  - unparseable reply → `ai_silent`, cost recorded
  - `text` empty → `empty_fields`; over 500 characters (`target` 100, `hints` 500) refused without a call
  - voice: two `ai_costs` rows (`transcription`, `new_card`); empty transcript → `nothing_heard`, no second call
  - voice with limit used up by the transcription, or card call failing: the error body carries `heard`
  - `audio/mp4` and `audio/webm;codecs=opus` are accepted and passed on with file names `.mp4` / `.webm`; other types and over 10 MB are refused without a call
  - regenerate sends the current three fields and hints, kind `regeneration`
  - isolation rows: all three routes on another user's deck → 404, no call, no cost
- [ ] **Step 2:** Run `cargo test --test ai`. Expected: FAIL.
- [ ] **Step 3:** Implement. Audio is held in memory and never written.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS. Commit `feat: add AI card creation API`.

### Task 17: Add, check and regenerate screens (typing)

**Files:** Modify `decks/[id]/add`, `cards/[id]`; create `lib/draft.ts`, `lib/components/{LimitDialog,RegenerateDialog}.svelte`, `app/e2e/ai.spec.ts`

**Interfaces:**
- Produces: `draft.save(key, value)`, `draft.load(key)`, `draft.clear(key)` over `sessionStorage`, keyed by user and screen
- Produces: `RegenerateDialog { deckId, current: Fields, onaccept(fields) }` (ask with hints → "Regenerating…" → "Replace your card?" Keep old / Replace); `LimitDialog { status }`

- [ ] **Step 1:** Failing browser tests (fake AI; the limit popup by intercepting the request with a 429, since limits cannot be set until Task 19): type a word → Make → "You typed" + understood line → Save → notice, still on add; `__problem__` shows the word popup and keeps the text; limit popup with used/left today and month; `__silent__` shows "The AI didn't answer. Try again." above Make with the text kept; regenerate from the check screen and from edit card (Keep old leaves the card); expire the session on the check screen, save, log in, the card text is still there.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement as mockups `isAdd`, `isPreview` and the dialogs: text field, optional "Word you want from the sentence", Make when text is present, "Write it yourself". Make, Save and Regenerate are disabled while their request runs. Replace on edit card saves at once with `PUT /api/notes/{id}`.
- [ ] **Step 4:** Run. Expected: PASS. Commit `feat: add AI add and regenerate screens`.

### Task 18: Voice on the add screen

**Files:** Create `lib/recorder.ts`; modify `decks/[id]/add`; extend `app/e2e/ai.spec.ts`

**Interfaces:** Produces `record(maxSeconds = 60): { stop(): Promise<Blob>, cancel() }`, throwing `ApiError('mic_blocked')`; MIME is the first supported of `audio/webm`, `audio/mp4`

- [ ] **Step 1:** Failing tests: Vitest with a stubbed `MediaRecorder` (mp4 only → `audio/mp4`; stops itself at 60 s; permission refused → `mic_blocked`). Browser with Chromium's fake microphone: mic → "Listening… tap when done" → tap → check screen shows "Heard:"; with permission denied, "Allow the microphone, or type instead." and typing still works.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement the round mic button (shown when the text field is empty) as in the mockup. If an error carries `heard`, put it in the text field.
- [ ] **Step 4:** Run tests, then try on a real phone over HTTPS (a temporary tunnel only with the owner's permission; otherwise record this check as pending). Commit `feat: add voice input`.

---

# Milestone 5: admin and feedback

### Task 19: Admin and feedback API

**Files:** Create `src/core/{admin,feedback}.rs`, `src/web/admin.rs`, `tests/admin.rs`

**Interfaces (all `/api/admin/*` require `AdminUser`):**
- `POST /api/admin/invites {days}` → `{token, expires_at}` (days 1–365)
- `GET /api/admin/users?from=YYYY-MM-DD&to=YYYY-MM-DD` → `[{id, username, suspended, last_seen_at, cost_micros, limit_micros}]`
- `GET /api/admin/users/{id}` → `{username, suspended, last_seen_at, own_limit_micros, default_limit_micros, month, today}`
- `PUT /api/admin/users/{id}/limit {micros | null}`, `POST /api/admin/users/{id}/{suspend|reactivate}`, `POST /api/admin/users/{id}/reset-link` → `{token}`
- `GET/PUT /api/admin/default-limit {micros}`
- `GET /api/admin/prompt` → text; `PUT /api/admin/prompt` (raw body)
- `GET /api/admin/feedback`; `POST /api/feedback {message}` (any user, ≤ 5_000 characters)

- [ ] **Step 1:** Write failing tests: every admin route → 404 for a non-admin and 401 logged out; suspend ends sessions and keeps decks and costs; suspending oneself is refused; cost ranges are UTC dates and include both end dates; the user page's `today` is the user's calendar day and `month` the UTC month; users with no spending appear with 0; negative limits refused; reset link expires in 7 days; empty feedback → `empty_fields`.
- [ ] **Step 2:** Run `cargo test --test admin`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS. Commit `feat: add admin and feedback API`.

### Task 20: Admin and feedback screens

**Files:** Create routes `admin/{users,users/[id],invite,limit,prompt,feedback}`, `lib/period.ts`, `lib/components/QrCode.svelte` (`qrcode` package), `app/e2e/admin.spec.ts`; modify `account`

**Interfaces:** Produces `range(mode: 'day'|'week'|'month'|'year', offset: number, today): [from, to]` (weeks start Monday)

- [ ] **Step 1:** Failing tests: `range` for each mode including a week across New Year; browser: invite → link and QR → accept in a second context → that user appears; search, filter, order; set own and default limit; suspend; reset link; upload a prompt and a bad file ("This file can't be used."); send feedback and read it.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement as mockups `isAdminInvite`, `isUsers`, `isUser`, `isDefault`, `isPrompt`, `isFeedbackList`, plus the Send feedback dialog. Links are built from `location.origin`. "of $x" shows only for the current day or month; "Later" is disabled at the current period.
- [ ] **Step 4:** Run. Expected: PASS. Commit `feat: add admin and feedback screens`.

---

# Milestone 6: export and release

### Task 21: Export to Anki

**Files:** Create `src/core/export.rs`, `src/web/export.rs`, `tests/export.rs`, `ops/check-apkg.py`; modify the deck menu

**Interfaces:** Produces `export::apkg(pool, user, deck_id) -> Result<(String /* file name */, Vec<u8>)>`; route `GET /api/decks/{id}/export`

Format: zip of `collection.anki2` (legacy schema 11: `col, notes, cards, revlog, graves`) and `media` containing `{}`.
- Decks named `Parent::Child` from the exported deck downward.
- One model from `note_types`; one template per layout: front `{{F}}`, back `{{FrontSide}}<hr id=answer>` then the back fields.
- Field values HTML-escaped, newlines → `<br>`, joined by `\x1f`; `csum` = first 8 hex digits of SHA-1 of the first field; `guid` derived from the note's UUID.
- Card type/queue: new 0/0, learning 1/1, review 2/2, relearning 3/1. Review `due` = days since `col.crt`, `ivl` = days between last review and due; learning `due` = epoch seconds. `data` = `{"s":stability,"d":difficulty}`.
- `revlog`: `id` = review time in ms (+1 on collision), `ease` = rating, `type` from `state_before`.

- [ ] **Step 1:** Write failing test: unzip, open with sqlx sqlite: 2 cards per note, subdeck name `Turkish::Verbs`, one revlog row per review, `<` escaped, deleted notes absent, exporting `Verbs` excludes `Turkish`'s own cards; isolation row.
- [ ] **Step 2:** Run `cargo test --test export`. Expected: FAIL.
- [ ] **Step 3:** Implement; the temporary SQLite file is removed afterwards. The app downloads it and shows "{deck} exported".
- [ ] **Step 4:** Run `cargo test`, then `ops/check-apkg.py <file>` in a throwaway venv with the official `anki` package: import into an empty collection. Expected: card, note and review counts match. Commit `feat: add Anki export`.

### Task 22: Backups, README and release check

**Files:** Create `ops/backup.sh`, `ops/restore.md`; modify `README.md`

**Interfaces:** `ops/backup.sh` reads `DATABASE_URL` and `BACKUP_REMOTE` (an rclone destination), writes a dated `pg_dump -Fc`, copies it there, exits non-zero on any failure

- [ ] **Step 1:** Write the script and restore steps.
- [ ] **Step 2:** Verify with a local folder as the remote: back up, restore into an empty database, compare row counts for every table. Scheduling it and choosing the real destination wait for hosting.
- [ ] **Step 3:** README: features, setup, environment variables, `create-admin`, `try_prompt`, tests; state that hosting and scheduled backups are still open.
- [ ] **Step 4:** Run `cargo test && cargo clippy -- -D warnings && npm --prefix app test && npm --prefix app run e2e`. Expected: all pass.
- [ ] **Step 5:** Check each screen against its mockup at 390×844 and each anti-goal against the running app; record findings for the owner. Commit `docs: update README and add backups`.
