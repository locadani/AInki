# AI trials

Scripts used to choose the AI models and to test OpenAI's billing. What they found
and what is still open is in `docs/ai-trials.md`. Read that first.

Python 3, standard library only. Keys are read from the environment, never from a
file, and never put in this repository.

    export OPENROUTER_API_KEY=...      # in your own terminal
    python3 test_text.py               # cards for every word in words.json, a few cents
    python3 test_speech.py             # needs recordings/, see below

    export OPENAI_API_KEY=...
    python3 cutoff.py                  # one request, cut after 1 s (billing test)

Results are written to `results/` (created next to the scripts). `results/` here
holds the runs the decisions were taken on.

## Recordings (not in the repository)

The 15 recordings are the owner's voice, and this repository is public, so they are
kept out. To run `test_speech.py`, record them again with Voice Memos, one file
each, as `recordings/01.m4a` ... `15.m4a`, spoken naturally. `recordings.csv` lists
the word expected in each and, where the app would have it typed, the typed word.

Italian, with the German word inside:
- 01 aggiungi Feierabend
- 02 aggiungi la parola Eichhörnchen
- 03 come si dice... metti abholen
- 04 aggiungi Genehmigung
- 05 voglio imparare Sehnsucht

Mixing in another language:
- 06 add Schmetterling, per favore
- 07 aggiungi the word gemütlich
- 08 can you add Streichholz

Only a German sentence (the word is typed):
- 09 Ohne Genehmigung darfst du hier nicht bauen.
- 10 the same sentence again (the typed word is misspelled)
- 11 Er hört endlich mit dem Rauchen auf.
- 12 Wir müssen den Termin auf nächste Woche verschieben.

Word and sentence said in one go (the old product scope, no longer the design):
- 13 aggiungi Genehmigung, dalla frase "Ohne Genehmigung darfst du hier nicht bauen"
- 14 metti aufhören, dalla frase "Er hört endlich mit dem Rauchen auf"
- 15 add verschieben, from the sentence "Wir müssen den Termin auf nächste Woche verschieben"

Known flaw: the mark for 11 looks for "aufhören", but the sentence has "hört ... auf".
Read the transcript, not the mark.

## Files

- `common.py`: the OpenRouter call, shared by the two tests.
- `test_text.py`, `words.json`: card text with every model in `MODELS`. Models are shown
  as A, B, C so cards can be judged before reading the names. It reads the live
  `prompts/standard.txt`; round one's prompt is in `results/standard-round1.txt`.
- `test_speech.py`, `recordings.csv`: transcription of the recordings by each model,
  with and without hints.
- `cutoff.py`: the OpenAI cut-off billing test.
