# Design: first release

Date: 2026-12-14. Status: **approved** (2026-12-14).

Features, screen decisions and error messages are in
`2026-12-13-product-scope.md` and are not repeated here. Screens:
<https://claude.ai/artifact/4w9Urh3R6sPoNhQpgsGa1i>. Where this document and
the scope document disagree, this one wins.

"(Claude's call)" marks a detail the owner did not decide. Change any of them
when reviewing.

## Intent

An online flashcard app for invited people, mainly to learn languages. Its
advantage over Anki: you type or say a word and AI makes the cards. The owner
pays for the AI, so spending is measured and limited.

## Goals

- Feels like a phone app; works the same on phone and computer.
- Adding a word with AI takes as few steps as possible.
- Studying behaves like Anki (FSRS, subdecks, daily limits).
- Easy to extend: another language or feature should not need a redesign.
- Well-written code with one coherent style; repeated behaviour in one place.

## Non-goals

Everything under "Later" in the scope document: offline use, Anki import,
images and audio, general decks, sharing, payments. Also not included, because
they were proposed but never confirmed: a spending cap for the whole app, users
seeing their own usage outside the limit popup, and a warning for duplicate
words.

## Anti-goals

The release fails, even if it works, if:

- an AI call can happen without being recorded and checked against the limits;
- one user can read or change another user's data;
- an error loses what was typed or shows technical text;
- screens have elements or features nobody asked for.

## Constraints

- Server: Rust, Axum, sqlx (already in use), with PostgreSQL. The owner chose
  PostgreSQL over SQLite; the current SQLite code is replaced.
- The database is backed up automatically, to somewhere outside the server.
- One OpenAI key, belonging to the owner. Text generation and speech-to-text
  must be replaceable by another provider or model.
- App texts in English, Italian, German and Turkish.
- Claude writes the code.

## Approaches

1. **Server builds each page** (current code: Askama). Quicker now, but the
   study and card screens would be rebuilt for offline use.
2. **App in the browser, server provides data** (chosen). More work now and the
   two existing pages are redone, but offline use can be added without
   rebuilding the screens.

The owner chose 2.

## Architecture

```
browser: Svelte + TypeScript app
   |  JSON over HTTPS, session cookie
server: Rust / Axum
   |-- web   : requests and responses
   |-- core  : rules and database, knows nothing about HTTP
   |     |-- scheduler : FSRS, no database access
   |     '-- ai        : one interface for text, one for speech
   '-- PostgreSQL
```

- The app is built with SvelteKit as static files, served by the Rust server,
  so there is one program to run. (Claude's call)
- `core` keeps its current rule: no dependency on Axum.
- The scheduler is a separate module so it can later run on a phone.
- Database changes are sqlx migrations. The two existing ones are replaced by
  new ones for PostgreSQL; the current data is test data and is discarded.
  (Claude's call)
- The first admin account is created with a command on the server.
  (Claude's call)
- The AI key is read from the server's environment, never sent to the browser.

The mockups' shared parts become Svelte components with the same names: Button,
SaveButton, ScreenHeader, Field, Dialog, Notice, SettingRow, ShareLink,
DeckRow. Dropdowns become one too. Icons are copied from Lucide one by one.

## Database

Ids are UUIDs, so devices can create rows offline later without clashing.
(Claude's call) Times are UTC. Money is stored as whole millionths of a dollar.
(Claude's call)

| Table | Holds |
|---|---|
| users | username, password hash, admin, suspended, own monthly limit (empty: the default), app language, day start hour, time zone |
| links | hash of the token, invitation or reset, user (reset only), expires, used at |
| sessions | who is logged in |
| languages | code, English name |
| decks | user, parent deck (empty for a top deck), name, deleted at |
| deck_settings | deck, new and reviews per day, target retention, new-card steps, step after forgetting, longest interval, level, focus, explanation detail, AI note |
| deck_languages | deck (top decks only), learning language, starting language |
| note_types | name, field names |
| card_layouts | note type, front, back |
| notes | deck, note type, fields by name, deleted at |
| cards | note, layout, state (new, learning, review, relearning), step, due, stability, difficulty, last review, deleted at |
| reviews | card, time, rating, card state before the answer |
| ai_costs | user, time, kind (transcription, new card, regeneration), provider, model, deck, what it was for, cost |
| prompts | uploaded at, text |
| feedback | user, time, message |
| app_settings | default monthly limit |

Rules:

- A deck belongs to a user; notes, cards and reviews belong to that user
  through the deck. Every query filters by the logged-in user.
- Deck names are unique among a user's decks with the same parent, ignoring
  upper and lower case, and are shown as typed. (Claude's call; today the code
  lowercases them.)
- A deck cannot be moved, and its languages cannot change. (Moving: Claude's
  call.)
- Deleting marks decks, notes and cards as deleted and includes everything
  inside. Reviews and AI costs are kept.
- The built-in "Language" note type has Word, Translation, Explanation and two
  layouts, one in each direction.

## How the main things work

### Adding a card with AI

1. The add screen has a "Word" field and a "Sentence" field, each to be typed
   or spoken; the user fills only what they know. A mic only fills its own
   field: the recording is uploaded, transcribed into that field and then thrown
   away (not stored: Claude's call). The text of the two fields goes to the
   server.
2. Before **each** AI call the server checks the user's limits.
3. The server fills the latest standard prompt with the deck's settings and the
   request, and asks for the three fields. From a word alone the model writes
   the example; from a sentence alone it picks the word; with both, the word may
   be misspelled and is checked against the sentence.
4. After each call, a row goes into `ai_costs`, also if the card is later
   discarded. The cost comes from a price list in the server's settings.
   (Claude's call)
5. The user checks, edits, regenerates or saves; corrections are shown. Saving
   creates one note and two cards.

If the word cannot be worked out, the popup says so. Regenerating shows the new
version first; accepting it changes the note and keeps both cards' schedules.
(Keeping the schedules: Claude's call.)

### Limits

The monthly limit is per user; the daily one is 5% of it. The daily limit
starts again at midnight in the phone's time zone; the day start hour does not
affect it. The monthly limit counts the calendar month in UTC, checked by the
server. When a call is cut off with no answer, the most it could have
cost is recorded. A call starts only if money is left, so the last call can
go over by its own cost. (Claude's call)

There is one default monthly limit, set by the admin in the app; it starts at
1.00 dollar. It applies to every user without a limit of their own, so changing
it changes theirs too. The admin can give a user their own limit, or clear it
to go back to the default.

### Studying

- The server picks the next card of the deck and its subdecks and sends it with
  the four next due times. The rating goes back; the server stores the review
  and the new schedule.
- Order: learning cards that are due, then reviews and new cards mixed.
  (Claude's call)
- Today's counts come from `reviews`. The opened deck's limits cover it and
  everything inside; each subdeck's own limits also apply; limits above the
  opened deck do not.
- A day starts at the user's chosen hour in their time zone.

### Accounts

- Invitation and reset links work once and expire. The admin copies them or
  shows the QR code.
- Passwords are hashed with Argon2 and need at least 8 characters; the message
  is "Use at least 8 characters." (Claude's call, new message)
- Sessions are stored in the database, so a restart logs nobody out. Suspending
  a user or changing a password ends their other sessions. (Claude's call)
- Before login, the app uses the browser's language, else English.
  (Claude's call)

### Standard prompt

The first version is a file in git. The admin can download the latest and
upload a new one; uploads are kept in `prompts`. An upload is refused if it is
empty, not plain text or very large. Placeholder names and the prompt wording
are decided with the owner before the AI step is built.

A command on the owner's computer takes a list of words and prints the cards a
prompt file produces.

### Language names

The browser names each language in the user's app language, from its code
(`Intl.DisplayNames`). Where a browser has no name, the stored English name is
shown; the English name is also what the AI receives. Problems with missing
names are handled when a user reports one. The list starts with the 184
two-letter languages. (The starting list is Claude's call.)

### Export

Export gives an Anki file (`.apkg`) of the deck and everything inside it, with
subdecks and study history, so it opens in Anki.

### Errors

The server answers with a short error code. The app turns it into the message
from the scope document, in the user's language. Technical details go only to
the server's log. A card can be saved with an empty Explanation, but not with
an empty Word or Translation. (Claude's call)

## Testing

- `core` and the scheduler: unit tests written first, including limits, day
  boundaries and subdecks.
- Server: tests of each request against a temporary database, including that
  one user cannot reach another's data.
- AI: a fake provider in tests; real calls only from the prompt test command.
- App: a few browser tests of log in, add a card and study.

## Risks

- Speech recognition may misspell a foreign word inside a sentence in another
  language. Test with real recordings early, before building the voice screen.
- The browser allows the microphone only over HTTPS.

## Still open

- **Where the app is hosted**, including HTTPS, and whether the hosting company
  runs PostgreSQL and its backups. Needed before other people use it.

## Left to the plan

Order of work, file layout, request names, exact column types and libraries for
small jobs (QR code, translations). The README is updated as part of the work.
