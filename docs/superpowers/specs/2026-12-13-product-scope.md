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
- Each language deck has a learning language and a starting language (the one
  translated into),
  chosen by the user (for example learning English, translation Italian).
  Both must be stored in the database (not there yet).
  They are picked from a searchable list of all languages, stored in its own
  database table. Dialects are left aside for now.
- A deck's languages cannot be changed after it is created.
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
  Explanation). Imported types come later with Anki import, with scripts
  stripped from their layouts.
- The two cards are scheduled independently; showing both on the same day is
  fine.
- Export decks as Anki files (`.apkg`).

### AI card creation
- Input: a word (required, may be misspelled or misheard) and an optional
  sentence. The model checks the word against the sentence.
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
- If the AI cannot work out the word, a popup says so.
- With a sentence, use the word's meaning in that sentence; otherwise its most
  common meaning.
- A conjugated verb becomes the infinitive; the conjugated form goes in the
  explanation.
- The AI corrects typos. If it cannot work out the word, tell the user.
- Prompt wording will be discussed later.
- Text generation and speech-to-text must not depend on one provider or model.

### Voice
- The add screen has a Word field (required) and an optional Sentence field.
  Each can be typed or spoken; a mic fills only its own field.
- The deck decides the card languages, not the language being spoken. Example:
  an Italian-Turkish deck and a user speaking English still gives
  Italian-Turkish cards.
- The preview shows what you typed (the word, and the sentence if given) and
  how it was understood.
- Typing always works as a fallback.
- Risk to test early with real recordings: speech recognition misspelling a
  foreign word inside a sentence in another language.

### Standard prompt
- Fixed part, managed by the owner: the two cards, output format, language
  rules.
- Editable by the user per deck: level, what to focus on, how detailed the
  explanation is, and a short free note with a length limit.
- The admin can see, download and upload the fixed part. It is tracked in git
  and tested locally.

Implementation note: the fixed part will contain keywords (placeholders) that
the app replaces with the user's values before sending it to the AI. Their
names and syntax are not decided; settle them with the prompt wording. Values
this scope already sends, as candidates (list proposed by Claude):
- from the deck: learning language, starting language, level, focus,
  explanation detail, the user's note;
- from the request: the word, or the sentence and target word;
- when regenerating: the current three fields and the optional hints.

Also proposed, not confirmed: on upload, reject a prompt with an unknown
keyword or a required one missing, so a typo cannot reach every user.

### Study
- Show due cards, reveal the answer, rate Again / Hard / Good / Easy.
- Scheduling inside the app (FSRS).
- Every review is stored with its time, as a history.
- Phone and computer show the same data (both read from the server).
- Times are stored in UTC. The user's phone time zone decides when a day
  starts.
- No undo of a rating and no pausing of cards.
- Each rating button shows when the card would come back, computed for that
  card (FSRS and the learning steps).
- With nothing left to study, tapping Study shows a popup; finishing the last
  card shows the same text on the study screen.
- Users can change the study settings. Proposed defaults, per deck (Anki's):
  20 new cards and 200 reviews per day, 90% target retention, new-card steps
  1 and 10 minutes, 10 minutes after forgetting, longest interval 100 years.
  The new day starts at 04:00, set once per user and not per deck. The FSRS
  library only calculates the next due time; the app must handle the limits.

### Limits and usage
- A money budget per user, with a monthly limit and a daily limit of 5% of
  it. No weekly limit.
- When a limit is reached, only AI features stop; study and manual cards keep
  working. A popup tells the user, with what was used and what is left, today
  and this month.
- Money is shown in US dollars (OpenAI bills in them), rounded to cents (store it more precisely: one
  card costs less than a cent).

### Admin
- Invite, suspend and reactivate users. Users are never deleted; their data
  and spending records are kept.
- The invite page gives a link to send and the same link as a QR code.
  Each link is single use, and the admin sets when it expires at creation.
- See who uses the app and what each person costs, by day, week, month, year
  or a chosen date range. The user list can be searched, filtered by status and
  ordered.
- Set the default monthly limit (starts at $1), used by every user without
  their own limit, and set own limits for single users.
- Manage the standard prompt.
- No statistics on edited or regenerated AI cards (rejected).

### Feedback
- Users write to the owner about the app (bugs, ideas). The admin reads the
  messages on a feedback page.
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
- Import decks from Anki `.apkg` files, keeping review history (moved out of
  the first release on 2026-12-14). Already discussed for when it is built:
  fill-in-the-blank cards work as in Anki; decks inside decks keep their
  nesting; paused cards become active and the import summary says how many; no
  AI; before confirming, ask for the deck's two languages and tell the user
  how many images and audio files will be left out and which cards will be
  empty or incomplete.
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

- A global spending cap for the whole app.
- Users see their own usage and what is left.
- Warn when a word is already in the deck.
- Explanation language is the same as the deck's starting language.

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
- Tapping a deck row opens the deck page: search, card list, and Study at the
  bottom. The "..."
  button at the top right has deck settings, rename, export, delete.
- Edit card: a bottom row of icon-only buttons (delete, regenerate, save).
- Deck settings: AI settings including level (kept on purpose, it guides the
  user). Under Study only new cards and reviews per day are visible; the rest
  is under "Additional settings". Each study setting has an (i) tooltip that
  also closes on a tap elsewhere.
- The blue accent stays. All primary buttons are blue.
- The add screen is one page with a "Word" field and a "Sentence" field, each
  to be typed or spoken; a mic only fills its own field. The word is required,
  the sentence optional. The word may be misspelled; with a sentence it is
  checked against it, and the sentence is the example. Corrections are shown.
  Recording happens on the same screen; there is no separate speaking screen
  and no sample quote.
- The check screen says "You typed the word ..." (and the sentence, if given),
  whether it was typed or spoken. Cards
  written by hand show neither, and no Regenerate.
- Admin tools sit under an "Admin" heading on the account screen.
- The study explanation is aligned left.
- Every Save button (account, deck settings, user limit, edit card) is active
  only when something changed. In the code this is one shared component, so the
  rule and the look are changed in one file (in the mockups:
  `SaveButton.dc.html`).
- The app has no name yet.
- Icons come from Lucide (the set shadcn uses), copied one by one.

Shared components, to keep in the real app (each one file in the mockups):
Button, SaveButton, ScreenHeader, Field (text boxes), Dialog (every popup),
Notice (status messages), SettingRow, ShareLink, DeckRow. Buttons are all 52px
high. Dropdowns are not shared yet.

Drawn: deck list (also empty), new deck, add (also recording, limit reached,
word problem), check (also written by hand), study (also done for today),
deck page (also nothing to study), edit card, deck settings, account, log in,
accept invitation, reset password, admin invite, user list, user page,
standard prompt and feedback.

Error messages (decided 2026-12-14, drawn in their own "Error messages" row):
one line of red text just above the button that was tapped (`Notice` with
`kind="error"`, also inside `Dialog`). Plain words, no codes, and what was
typed is kept. An expired or used link shows only the message, in the middle of
the screen. Popups stay only for the AI limit and the problem with the word.

| Case | Message |
|---|---|
| Wrong username or password | Wrong username or password. |
| Suspended user logs in | Your account is suspended. |
| Session ended | Please log in again. |
| Username taken | That username is taken. |
| New passwords differ | The passwords don't match. |
| Current password wrong | Your current password is wrong. |
| Deck name already used (new, rename) | You already have a deck with that name. |
| Something left empty | Fill in all the fields. |
| Microphone blocked | Allow the microphone, or type instead. |
| Nothing heard | We didn't hear you well. Try again. |
| AI does not answer | The AI didn't answer. Try again. |
| No connection, or the app fails | Something went wrong. Try again. |
| Bad prompt file | This file can't be used. |
| Expired or used link | This link no longer works. Ask for a new one. |
| Bad amount (admin screens only) | Enter an amount like 5.00. |
| Bad number of days (admin screens only) | Enter a number of days from 1 to 365. |

Placeholders in the mockups, not confirmed: levels A1 to C2, detail Short /
Normal / Detailed, 200 characters for the AI note, "feels like a phone" meaning
a web app added to the home screen.

## Database (agreed step by step)

Agreed 2026-12-14, simplified:
- **decks**: owner (user), name, parent deck (empty for a top deck);
- **notes**: deck, named fields (Word, Translation, Explanation);
- **cards**: note, direction, next due date, what the scheduler remembers;
- **reviews**: card, time, answer.

- **users**: username, password (hashed), admin, suspended, monthly limit,
  app language, day start;
- **links**: invitation or password reset, user, expiry, used;
- **deck settings**: one set per deck (study and AI settings);
- **deck languages**: learning and starting language, top decks only.

- **AI costs**: one row per AI call: user, time, kind (transcription, new
  card, regeneration), what it was for (deck and word or sentence), cost.
  Transcription and card are separate rows;
- **feedback**: user, time, message;
- **standard prompt**: upload time and text; the latest is used, older kept;
- **languages**: the searchable list.

- **note types**: name and field names; **card layouts**: note type, what
  is on the front and back. Each note has a type; each card has a layout
  (this is its "direction");
- **sessions**: who is logged in.

Also: users store their time zone, AI cost rows store provider and model, and
deleted decks, notes and cards are marked as deleted (for offline later).

Requirement (2026-12-14): the design must be easy to extend (another language,
another feature). Languages and card types are rows, not code; app texts are
kept in one file per language; database changes are added as migrations.

Everything is per user: each deck has an owner, and notes, cards and reviews
belong to that user through their deck.

## Next steps

1. ~~Review the features and look for what is missing.~~ Done.
2. ~~Finish the screens.~~ Error messages drawn; the user still has to check
   them.
3. ~~Database.~~ Agreed, see "Database".
4. Full design written: `2026-12-14-anki-online-design.md`. Approved
   2026-12-14. **Start here**: write the implementation plan (in a new chat),
   then code.

Decks inside decks: in the first release (confirmed 2026-12-14). Studying a
parent includes its subdecks, deleting it deletes them (after a warning), users
can create subdecks in the app at any depth, and languages come from the top
deck. In the mockups: indented rows in the deck list, an "Inside" choice on the
new deck screen, and the delete warning names the decks inside.

As in Anki: a parent can have its own cards and its counts include its
subdecks. Studying a deck applies its daily limits to it and everything inside,
each subdeck's own limits apply too, and limits of decks above the one opened
do not count. The deck list shows subdecks only after tapping a chevron.

Every deck is a normal deck that can be grouped under another (confirmed
2026-12-14):
- each has its own settings, copied from the parent when it is created;
- search and export cover the deck you are in and everything inside it, so from
  a subdeck they are limited to that subdeck;
- names only need to be unique among decks in the same parent;
- whether a chevron is open is not stored in the database; it is only how
  the list looks on that device.
