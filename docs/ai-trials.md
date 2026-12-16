# AI trials: what was tested, what was decided, what is open

State on 2026-12-15. The scripts and the results they produced are in `ops/ai-trials/`
(how to run them: its README). Nothing here ran against the app: all trials called
the providers directly, through OpenRouter, except the billing test (OpenAI).

## Decided

**Card text model: `gpt-6.1-terra`, reasoning off.**
- Price $1 / $5 per million tokens; measured $0.00117 a card (about 42 typed a day,
  850 a month). Entered in `config/prices.toml` at 1.0 and 5.0.
- Why 1.0 and not the highest rate: the other input rates are cache writes ($1.25 for
  30 minutes, $2.50 for 12 hours), and the app sets no cache option. The rates come
  from aggregator sites, not from OpenAI's own page: check them before the first real
  call. Over 272,000 input tokens the rates double; our prompts are far smaller.
- Runner-up, cheaper: `gpt-6-luna` with low reasoning, $0.10 / $0.50, $0.000215 a card,
  a few more slips in the explanations.
- Evidence: `results/text-20261214-211351.md` (round two, the one decided on). Round one
  is `results/text-20261214-205821.md`, with its prompt in `results/standard-round1.txt`.
  Tested with German learned and Italian as the owner's language, 2 runs per word.
- The model is called with reasoning effort `none` (`openai.rs`, checked by its request test): the price and the 1,500-token output cap assume no thinking.

**Card rules** (in `prompts/standard.txt`): the Word is the bare word (verbs in the
infinitive, reflexive pronoun kept); a single-word translation when one matches;
article and plural in the explanation; German verbs get irregular and separable forms,
the preposition and the case. The word is always given, the sentence is optional, and
the model never picks a word.

**Placeholders:** `prompts::fill` drops a line whose values are all empty, and a whole
paragraph when all its values are empty (`fill` in `test_text.py` shows the rule).

## Not decided: speech

Voice is paused (the microphone is hidden: `VOICE` in `app/src/lib/features.ts`).
The test (`results/speech-20261215-074137.md`; an earlier run was all HTTP 401 from an
expired key and was dropped) gave, as corrected by hand out of 15 recordings:

| Model | Right |
|---|---|
| ElevenLabs Scribe v2 | 11 |
| gemini-3.5-transcribe | 11 |
| gemini-3.5-flash-lite (not a transcriber, listens and writes) | 10 |
| gpt-transcribe | 9 |

What it showed:
- One speaker, one session: a small sample.
- The script's mark for recording 11 is wrong (see the README of `ops/ai-trials`).
- A bare German word inside an Italian request (Genehmigung, Sehnsucht) failed on
  every model. That is a flow problem rather than a model choice: the app now has the
  user say the word or the sentence into its own field, and the user can correct it.
- The language hints ("it", "it+de") never helped and made some models worse.
  OpenRouter probably does not pass them through.
- flash-lite rewrote content (verschieben became aufschieben): unsafe as a transcriber.
- With the typed word as a hint: Scribe v2 and gpt-transcribe 4 of 4, gemini-3.5-transcribe
  3 of 4 (it copied a typo).
- whisper-1 and the gpt-4o transcribe models shut down on 2027-02-26.
- List prices per minute: gemini-transcribe-1 about $0.0032, Scribe v3 $0.0033,
  gpt-transcribe $0.0045.
- The leaning before the pause: Scribe v2 through OpenRouter, no language hint.

**To bring voice back:**
1. Choose the model and run the test again with more recordings (and the current flow:
   a word or a sentence into its own field, not a whole request).
2. If the model is not OpenAI's, the code needs work: it has one `AI_PROVIDER` and
   talks only to OpenAI with one key. Split it into `AI_TEXT_PROVIDER` and
   `AI_SPEECH_PROVIDER`.
3. Set `AI_SPEECH_MODEL`; add the model's price to `config/prices.toml`: its highest
   input rate (audio costs more than text) and a `max_per_call` that covers the longest
   audio that fits the 2 MB upload (2 MB × 8 ÷ lowest bitrate you accept ÷ 60 × price per
   minute: at 8 kbps that is about 35 minutes).
4. Set `VOICE = true` in `app/src/lib/features.ts` (the 12 voice browser tests then run).
5. Test the microphone on a real phone over HTTPS: never done.
6. The app must show the heard word and let the user correct it.

## Does OpenAI bill a call that is cut off? Not when cut early

The app records the maximum possible cost when a call gets no answer. The question was
whether OpenAI really bills such a call. No official statement was found.

`cutoff.py` sends one `gpt-6-luna` request (Responses API, up to 4000 output tokens, a
full answer costs at most $0.002018) and cuts the connection after 1.0 s, in a separate
OpenAI project ("Tests project").

- 2026-12-14 16:48 UTC, first cut: the dashboard showed nothing. Not valid evidence: the
  prepaid credits had probably expired in September 2026 (first payment September 2025),
  so the call may have been refused anyway.
- 2026-12-16 13:35 UTC, control: `cutoff.py --full`, the same request left to finish
  (after a top-up; a first attempt at 13:18 had failed with 429 `credit_balance_exhausted`).
  OpenAI reported 36 input and 4000 output tokens, $0.002004, 35 s. The dashboard showed
  it: 1 request, 4036 tokens. So the dashboard reads this project.
- 2026-12-16 13:44 UTC, second cut, with credits: the dashboard still shows 1 request,
  the control. The cut call was not counted.

Result: a request cut after 1 s, before any answer, is not billed.

Limits of the test:
- Only an early cut. At 1 s the model had barely started. The app waits 60 s
  (`TIMEOUT` in `src/core/ai/mod.rs`) and this answer needed 35 s, so a real timeout may
  fall after the answer was generated.
- Text only (transcription is not covered); one run is one observation.
- It closes the whole connection, while a Rust HTTP/2 client may cancel only the request.
- The maximum counts prompt bytes while the JSON schema adds input tokens.

The rule today: the app writes the maximum cost before the call and keeps it when the
call ends in `AiError::NoAnswer` (timeout, broken connection, HTTP 5xx or 408, unreadable
reply); only a clear 4xx (`Refused`) is settled at 0. The rule stays for now, because
early cuts are only part of what `NoAnswer` covers. The next test is a cut after 10 to
30 s, and the same with the Rust client, before settling `NoAnswer` below the maximum.

## Still to think through: languages other than German

How cards handle each learning language's particularities (German: article, plural,
irregular and separable verbs; unknown for Chinese, Russian and others), automatically
for any language. Two ideas, neither chosen: (1) one general rule in the standard
prompt; (2) an AI-written checklist per language, stored and added to each card request
(needs storage and a placeholder). The prompt's "WHEN LEARNING GERMAN" section is the
only language-specific part today.
