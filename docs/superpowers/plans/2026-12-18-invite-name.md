# Invitation Name Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every new invitation carries the invited person's name, shown to the admin and on the accept screen.

**Architecture:** A nullable `name` column on `links`, set when an invitation is made, returned by the admin list and by `GET /api/links/{token}`.

**Tech Stack:** Rust (axum, sqlx, PostgreSQL), SvelteKit, Vitest, Playwright.

**Spec:** `docs/superpowers/specs/2026-12-18-invite-name-design.md`

## Global Constraints

- Name: required for new invitations, 1 to 40 characters after trimming.
- Invitations without a name look and open as before. The username field is never pre-filled.
- Migration number is `0009` (`0008` is taken on another branch).
- Every new text exists in `en`, `it`, `de` and `tr`.

## Review Focus

- A long name with no spaces wraps and does not push "Extend" off a 390 px screen.
- A name of 40 non-ASCII characters (`ş`, `ü`) is accepted: count characters, not bytes.
- A dead or used link reveals no name.
- A name containing `{date}` or `$&` is shown literally.
- The uncommitted popup fix for issue #9 stays working for invitations without a name.

---

### Task 0: Commit the popup fix

- [ ] **Step 1:** Commit `app/src/routes/admin/invite/+page.svelte` and `app/e2e/admin.spec.ts` as "Show which invitation is being extended".
- [ ] **Step 2:** Commit the spec and this plan.

### Task 1: The server keeps the name

**Files:**
- Create: `migrations/0009_invite_name.sql`
- Modify: `src/core/links.rs`, `src/core/admin.rs`, `src/web/admin.rs`, `src/web/auth.rs`
- Test: `tests/admin.rs`, `tests/auth.rs`, `tests/isolation.rs` if it posts an invitation

**Interfaces:**
- Produces: `POST /api/admin/invites` takes `{name, days}`; extend still takes `{days}` only, so it needs its own body struct.
- Produces: `links::create_invite(pool, name: &str, days: i64) -> Result<String>`; it trims and validates the name (`Error::Invalid`). `links::create` keeps its signature.
- Produces: `admin::invite(pool, admin_id, name: &str, days)`; `InviteRow.name: Option<String>`.
- Produces: `GET /api/links/{token}` answers `{"kind": "invite", "name": "Anna"}`; without a name (reset, old invitation) just `{"kind": …}`.

- [ ] **Step 1: Write the failing tests.** Add `"name"` to every existing post to `/api/admin/invites`, then:
  - `an_invitation_needs_a_name`: `""`, `"   "` and `"a".repeat(41)` answer 400; `"ş".repeat(40)` answers 200.
  - `an_invitation_carries_its_name`: posting `"  Anna {date} "` lists `name == "Anna {date}"`, and the link answers `{"kind":"invite","name":"Anna {date}"}`.
  - in the same test: after expiring the link in SQL, it answers `dead_link` with no `name` in the body.
  - the existing `json!({"kind": "invite"})` assertion in `tests/auth.rs` stays as it is (nameless link).
- [ ] **Step 2:** `cargo test --test admin --test auth`. Expected: the new tests FAIL.
- [ ] **Step 3: Implement.** Migration: `alter table links add column name text;`. `kind_of` becomes `pub async fn live_link(pool, token) -> Result<(LinkKind, Option<String>)>` (update its callers).
- [ ] **Step 4:** `cargo test && cargo clippy -- -D warnings && cargo fmt --check`. Expected: PASS.
- [ ] **Step 5:** Commit "Keep a name on each invitation".

### Task 2: The screens show it

**Files:**
- Modify: `app/src/routes/admin/invite/+page.svelte`, `app/src/lib/components/LinkGate.svelte`, `app/src/routes/invite/[token]/+page.svelte`, `app/src/lib/i18n/{en,it,de,tr}.json`
- Test: `app/e2e/admin.spec.ts`

**Interfaces:**
- Consumes: the API shapes of Task 1.
- Produces: `LinkGate`'s `children` snippet gets `[dead: () => void, name: string | undefined]`.

Texts:

| key | en | it | de | tr |
|---|---|---|---|---|
| `invite_name` | Name | Nome | Name | Ad |
| `error.bad_invite_name` | Enter a name of up to 40 characters. | Inserisci un nome di al massimo 40 caratteri. | Gib einen Namen mit höchstens 40 Zeichen ein. | En fazla 40 karakterlik bir ad gir. |
| `invite_welcome` | Welcome, {name} | Ti diamo il benvenuto, {name} | Willkommen, {name} | Hoş geldin, {name} |

- [ ] **Step 1: Write the failing e2e checks.** The `invited` helper and every "Create invitation" click fill `Name` first. Assert:
  - creating with an empty name alerts `Enter a name of up to 40 characters.`
  - the guest sees heading `Welcome, Anna`, and `Username` is empty.
  - the accepted row contains `Anna` and `Accepted by {username}`.
  - the Extend dialog contains the name and the row's status and date.
  - with a 40-character name without spaces, the row's Extend button is inside the viewport (`toBeInViewport({ ratio: 1 })`).
- [ ] **Step 2:** `npm --prefix app run e2e -- admin.spec.ts`. Expected: FAIL (no `Name` field). If port 3501 is busy, use another port and database temporarily and revert.
- [ ] **Step 3: Implement.**
  - Form: `Field` for the name (`maxlength={40}`) above the days; check the trimmed name before posting.
  - Row: main line is the name; below it `{status} · {detail}` for pending and expired (the status keeps its `.expired` colour), and `detail` alone for accepted. `.what` gets `min-width: 0; overflow-wrap: anywhere`.
  - Popup: `headline` is the name, `sub` is the row's second line.
  - No name: row and popup stay as they are now.
  - Accept screen: title is `invite_welcome` when there is a name, else `invite_title`.
- [ ] **Step 4:** `npm --prefix app run e2e && npm --prefix app run check && npm --prefix app test`. Expected: PASS.
- [ ] **Step 5:** Add the name to the "Accounts" line of `README.md`; commit "Show the invited person's name".
