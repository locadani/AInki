# The same word already in the deck (issue #17)

## Intent

Before the AI is called, the app looks for the typed word among the cards of the
deck. If it is there, the user sees those cards and chooses whether to make
another one, for example for another meaning. No AI money is spent on a card
the user already has.

Screens: <https://claude.ai/artifact/4w9Urh3R6sPoNhQpgsGa1i>, boards "Already
in the deck".

## What counts as the same word

The word of the card equals the typed word. Capitals and the spaces around it
do not matter, and Turkish I, ı, İ and i count as one letter, as in the deck's
search. Nothing else: no similar spellings, no longer forms, no translations.

Only the deck being added to is searched, not the decks inside it or above it.

## The screens

1. **Input.** "Make cards" first looks for the word. Not found: the AI is
   called, as today. Found: the list.
2. **List**, "Already in this deck": every card with the word, oldest first,
   with its translation and two lines of the explanation. "<" goes to the input,
   with the word and sentence still there. "Make new card" at the bottom calls
   the AI with them.
3. **Card**, opened from the list: the card screen as it is today (chat, pencil,
   Save, Delete). "<" goes to the list. Save returns to the list, which shows
   the new text. Delete returns to the list, or to the input if no card is left.

The browser's own "back" does the same as "<".

"Write it yourself" does not look for the word: it calls no AI.

If looking for the word fails, the input screen says why and the AI is not
called.

## Approaches

- **Popup over the input**: less new screen, but cramped with several cards and
  no room to open them. Not chosen.
- **A full screen**: chosen by the owner, with cards that open and can be
  changed.

The list and the card are steps of the add screen, not pages of their own, so
that the typed word and sentence stay. Each step is a history entry
(SvelteKit shallow routing), so "back" works. The card screen moves into one
component that the add screen and the card page both use.

After a reload the add screen shows the input, with the word and sentence.

## Not included

Similar spellings, a check when writing by hand, a check on the check screen
(where the AI may have corrected the spelling), and opening cards of other decks.
