# Product scope: draft of features

Date: 2026-12-13, updated 2026-12-14. Status: **draft, not final**. Features
can still be missing or change. Features were reviewed; most screens are drawn
(see "Screens"). Then come the remaining screens, the database, the full design
and its approval. No code has been written for this scope.

This replaces the product scope and the collaboration model in
`2026-08-27-anki-web-rust-design.md` and its roadmap. Where they disagree,
this document wins.

## Goal

An online app where invited people log in, manage their decks and cards, and
study them. For language decks, AI creates the cards from a typed or spoken
word or sentence. The owner pays for AI with their own OpenAI key, so usage
must be visible and limited.

## How we work

- Claude writes all the code. (The old rule "the user writes everything to
  learn Rust" no longer applies. The README still states it and must be
  updated.)
- Database and graphics are to be defined together with the user **before**
  coding.

## Users

- Invite only for now. No public signup, no payments.

## First release

### Accounts
- Accept an invitation, log in, log out, change or reset password.
- Invitations and password resets are links the admin sends by hand; the app
  sends no email.

### Decks and cards
- Language decks only in this release, but the deck itself stays general:
  language settings are kept apart from it, so other kinds of deck later have
  no language fields.
- Each language deck has a learning language and a translation language,
  chosen by the user (for example learning English, translation Italian).
  Both must be stored in the database (not there yet).
  They are picked from a searchable list of all languages, stored in its own
  database table. Dialects are left aside for now.
- Create, rename, delete decks.
- Add, edit, delete and search cards by hand.
- A saved card can also be regenerated with AI from its edit screen. It asks
  before regenerating, and the card is not overwritten until the user
  confirms the new version.
  Whenever regenerating, the user can give optional hints for the new version.
  The current card (its three fields) is sent to the AI with the hints.
- Use Anki's structure: a note holds named free-text fields, its note type
  holds the card layouts, and cards are built from the note. This replaces the
  earlier idea of two linked cards with a question on edit.
- First release: users edit what is in the fields, not note types or layouts.
  Built-in "Language" type with exactly three fields (Word, Translation,
  Explanation) plus imported types, with scripts stripped from imported
  layouts.
- The two cards are scheduled independently; showing both on the same day is
  fine.
- Export decks.

### AI card creation
- Input: a word, or a sentence with the target word specified.
- One word or sentence at a time (no bulk adding for users, because of cost).
- Two cards per input: translation to word, and word to translation. Both show
  the Explanation on the back: one free-text field holding an example sentence
  in the learned language split with dashes, its translation, and a short
  grammar explanation. With a sentence as input, that sentence is the example.
  A user who wants a sentence as front/back copies it into Word and
  Translation by hand.
- Current prompt and format: `java_legacy/.../repository/ChatGptRepository.java`
  and `service/VocabularyService.java`.
- Preview the three fields, then edit, regenerate or save.
- With a sentence, use the word's meaning in that sentence; otherwise its most
  common meaning.
- A conjugated verb becomes the infinitive; the conjugated form goes in the
  explanation.
- The AI corrects typos. If it cannot work out the word, tell the user.
- Prompt wording will be discussed later.
- Text generation and speech-to-text must not depend on one provider or model.

### Voice
- The whole request is said in one go ("add *kitap*, from the sentence ...").
- The deck decides the card languages, not the language being spoken. Example:
  an Italian-Turkish deck and a user speaking English still gives
  Italian-Turkish cards.
- The preview shows what was heard and how it was understood.
- Typing always works as a fallback.
- Risk to test early with real recordings: speech recognition misspelling a
  foreign word inside a sentence in another language.

### Standard prompt
- Fixed part, managed by the owner: the two cards, output format, language
  rules.
- Editable by the user per deck: level, what to focus on, how detailed the
  explanation is, and a short free note with a length limit.
- The admin can download and upload the fixed part. It is tracked in git and
  tested locally.

### Study
- Show due cards, reveal the answer, rate Again / Hard / Good / Easy.
- Scheduling inside the app (FSRS).
- Every review is stored with its time, as a history.
- Phone and computer show the same data (both read from the server).
- Times are stored in UTC. The user's phone time zone decides when a day
  starts.
- No undo of a rating and no pausing of cards.
- Users can change the study settings. Proposed defaults, per deck (Anki's):
  20 new cards and 200 reviews per day, 90% target retention, new-card steps
  1 and 10 minutes, 10 minutes after forgetting, longest interval 100 years.
  The new day starts at 04:00, set once per user and not per deck. The FSRS
  library only calculates the next due time; the app must handle the limits.

### Import
- Import decks from Anki `.apkg` files, keeping review history.
- Fill-in-the-blank cards work as in Anki. Decks inside decks keep their
  nesting. Paused cards become active (there is no pausing, which keeps the
  code simpler), and the import summary says how many.
- No AI involved.
- No images or audio (storing them would be heavy). Before confirming, tell the
  user how many files will be left out and which cards will be empty or
  incomplete.

### Limits and usage
- A money budget per user, with a monthly limit and a daily limit of 5% of
  it. No weekly limit.
- When a limit is reached, only AI features stop; study and manual cards keep
  working.

### Admin
- Invite, suspend and reactivate users. Users are never deleted; their data
  and spending records are kept.
- The invite page gives a link to send and the same link as a QR code.
  Each link is single use, and the admin sets when it expires at creation.
- See who uses the app and what each person costs.
- Set limits.
- Manage the standard prompt.
- No statistics on edited or regenerated AI cards (rejected).

### Feedback
- Users write to the owner about the app (bugs, ideas).
- No rating of AI cards.

### Prompt test tool (owner only)
- Runs locally: give it a set of words, see the cards the prompt produces,
  adjust and repeat. Not available to users.

### App language
- Menus and messages in Italian, English, German and Turkish.

## Later (not in the first release)

- Menus and messages in all languages (the first release has four). Keep the
  app texts separate from the screens so a language can be added.
- Offline use.
- General (non-language) decks, manual only, no AI.
- Card audio (pronunciation).
- Importing images and audio.
- Sharing decks between users.
- Payments.

## Offline: build now with it in mind

- Reviews are an append-only history with the time of each answer.
- Cards can be created on a device without clashing with others.
- Deletions are recorded so devices can catch up. Decks do not store when
  they were last changed.
- Scheduling logic is separate, so it can also run on a phone.

Already discussed for when it is built:
- Offline: study, and add, edit and delete cards by hand. Reviews are queued
  and sent on reconnect; the schedule uses the time of study, not of sync.
- Words can be queued for AI; on reconnect the results wait for approval. The
  user can also write the card without AI. Limits are checked when sending.
- No offline voice recording at first.
- Sync works on both phone and computer, like Anki, with a visible status.
- Study and card screens will have to run on the device, which the current
  server-rendered pages cannot do.

## Proposed by Claude, not confirmed

- Keep Rust, Axum and SQLite. Server-rendered pages with htmx need to be
  re-evaluated because of the future offline mode.
- A global spending cap for the whole app.
- Users see their own usage and what is left.
- Warn when a word is already in the deck.
- Explanation language is the same as the deck's translation language.

## Open questions

- Offline: keep all decks on the device, or only recently used ones?
- Sync conflict: if a card is deleted on one device and edited on another,
  should the deletion win?

## Current state of the code

Rust (Axum, sqlx, SQLite, Askama): login, and create / rename / delete decks.
No cards, review, AI, import or admin. `java_legacy/` holds the old CLI.

## Screens

Clickable mockups, private to the owner:
<https://claude.ai/artifact/4w9Urh3R6sPoNhQpgsGa1i>
(sample data only; layout not checked visually on a phone).

Look: clear and simple, somewhat like Anki, must feel like a phone. Adding
cards with AI must be very direct, since it is the app's advantage.

Decided while drawing:
- Deck list: name, new / learn / due counts and a plain yellow "+ add" per
  row, same size as the counts. No language subtitle, no sparkles.
- After saving new cards, stay on the add screen.
- Check screen shows the three fields, then "Makes 2 cards: Word →
  Translation and Translation → Word".
- Tapping a deck row opens the deck page: Study, search, card list. The "..."
  button at the top right has deck settings, rename, export, delete.
- Edit card: a bottom row of icon-only buttons (delete, regenerate, save).
- Deck settings: AI settings including level (kept on purpose, it guides the
  user). Under Study only new cards and reviews per day are visible; the rest
  is under "Additional settings". Each study setting has an (i) tooltip that
  also closes on a tap elsewhere.
- The blue accent stays.
- Icons come from Lucide (the set shadcn uses), copied one by one.

Drawn: deck list, new deck, add, speaking, check, study, deck page, edit card,
deck settings, account, log in, accept invitation, reset password, admin
invite.

Not drawn yet:
- Anki import (show what is left out before confirming; ask for the deck's two
  languages).
- Admin: user list with cost, limits, suspend and reactivate, create a
  password reset link.
- Admin: download and upload the standard prompt.

Placeholders in the mockups, not confirmed: levels A1 to C2, detail Short /
Normal / Detailed, 200 characters for the AI note, "feels like a phone" meaning
a web app added to the home screen.

## Next steps

1. ~~Review the features and look for what is missing.~~ Done.
2. Finish the screens. **Start here**, with Anki import.
3. Database: not defined. An outline was discussed but never written down.
   Only `users` and `decks` exist.
4. Write the full design for approval, then plan the implementation, then
   code.

Parent decks, proposed and not yet confirmed: studying a parent includes its
subdecks, deleting it deletes them (after a warning), and users can create
subdecks in the app.
