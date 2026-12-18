# Changing a card by chat (issue #16)

## Intent

Replace the one-shot Regenerate popup with a chat: ask for changes one after
another, and go back to any earlier version. Today the example sentence is also
lost on regeneration, which must stop.

Not wanted: questions to the AI that leave the card alone, and history kept
with the saved card.

## Approaches

- **A. History lives while the card is being worked on (chosen).** Kept on the
  device with the screen's draft. No database change.
- **B. History saved with the card.** Restorable weeks later, but needs a new
  table and rules for unsaved cards, manual edits and deletion.

## What the learner sees

- A card's screen is the chat: checking new cards and editing a saved one. There
  is no Regenerate or Edit button and no separate chat to open.
- The latest card stays pinned on top, with a pencil at its top right. The
  messages scroll below it, newest at the bottom, as in WhatsApp.
- It reads as a chat: each message on the right is answered on the left by a
  miniature of the card it produced. The first miniature is the starting card.
- The pencil opens the card's fields, with "Done". A change made this way shows
  in the chat as "You edited the card" and its miniature, and the next message is
  asked about the changed card. "Write it yourself" opens empty fields first;
  what is written there is the starting card.
- Under the messages: the message box with "Send", then "Save 2 cards", or
  "Delete card" and "Save" on a saved card. Saving saves the pinned card.
- Tapping an earlier miniature shows that card below the latest one, half of the
  screen each, with "Close" under them.
- Tapping the latest miniature opens nothing: a toast says "Current card". It closes
  after one second, or at once when something else is tapped.
- The earlier card has a "Rewind" button. A popup says it replaces the current
  card and takes the chat back to that point, deleting the later messages.
- The check screen no longer says what was typed or how the word was understood.
- The chat lasts as long as the screen: Back, or saving, drops it. A reload, or
  a session that ended, keeps it.
- Sending needs some text: one types "another example" for a new sentence.
- If a call fails, the message stays in the box. The limit and word popups are
  as today.

## What is sent

`POST /api/decks/{id}/ai/regenerate` takes the fields of the latest card, the
new message, and the messages before it (the last 10 at most, 500 characters
each). Messages removed by going back are not sent.
The server puts them all into the existing `{{hints}}` placeholder, so a prompt
uploaded earlier still works. Costs and limits are counted per message, as now.

## The prompt

The REGENERATING section of `prompts/standard.txt` becomes:

```
REGENERATING
Current card: {{current_card}}
What the learner wants changed: {{hints}}
If there is a current card, change only what the learner asks for now. Copy everything else exactly as it is, above all the example sentence and its translation. Change the sentence only if they ask for a new or different one, or if the change they ask for cannot be made without changing it. If nothing specific is asked, use a different example sentence. Earlier requests, if listed, are already in the current card: they are there to explain the new one.
```

The live prompt is in the database, so the owner uploads the file on the admin
prompt screen. Until then the sentence can still be lost.

## Left to the builder

Layout of the chat within the existing components, wording of new strings in
the four languages, and tests.
