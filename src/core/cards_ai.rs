//! Cards written by the AI: from a word or a sentence, or anew from a card the
//! learner has. Nothing is saved here; the learner saves what they accept.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    Error, Result,
    ai::{AiService, Kind, Meta},
    decks, notes,
    prompts::{self, Values},
};

const MAX_WORD_CHARS: usize = 100;
const MAX_SENTENCE_CHARS: usize = 500;
const MAX_HINTS_CHARS: usize = 500;
/// How many earlier messages of a chat come with a new one.
const MAX_EARLIER: usize = 10;
/// What a browser records in; its codec may follow.
const AUDIO_TYPES: [&str; 2] = ["audio/mp4", "audio/webm"];

/// A card as the AI proposes it.
#[derive(Debug, Serialize)]
pub struct Draft {
    pub word: String,
    pub translation: String,
    pub explanation: String,
    /// The word the AI took to be wanted, spelling corrected.
    pub understood_word: String,
    /// Whether the learner gave a sentence.
    pub from_sentence: bool,
}

/// The reply in the shape of [`prompts::card_schema`], as far as it is used.
#[derive(Deserialize)]
struct CardReply {
    understood_word: String,
    problem: bool,
    word: String,
    translation: String,
    explanation: String,
}

/// What the AI is asked for one card.
struct Request<'a> {
    kind: Kind,
    input: &'a str,
    target: &'a str,
    current_card: &'a str,
    hints: &'a str,
    from_sentence: bool,
}

fn longer_than(text: &str, chars: usize) -> bool {
    text.chars().count() > chars
}

/// What is said in a recording of a word or a sentence for the deck.
pub async fn transcribe(
    pool: &PgPool,
    ai: &AiService,
    user_id: Uuid,
    deck_id: Uuid,
    audio: Vec<u8>,
    mime: &str,
) -> Result<String> {
    let (learning, starting) = decks::languages_of(pool, user_id, deck_id).await?;
    let mime = mime.split(';').next().unwrap_or_default().trim();
    // Nothing recorded: there is nothing to pay a model to listen to.
    if !AUDIO_TYPES.contains(&mime) || audio.is_empty() {
        return Err(Error::Invalid);
    }
    let hint = format!(
        "A learner of {} says a word or a sentence, in {} or {}.",
        learning.english_name, learning.english_name, starting.english_name
    );
    let meta = Meta {
        user_id,
        kind: Kind::Transcription,
        deck_id: Some(deck_id),
        // The transcript takes its place.
        subject: String::new(),
    };
    let heard = ai.speech(meta, audio, mime, &hint).await?;
    match heard.trim() {
        "" => Err(Error::NothingHeard),
        heard => Ok(heard.to_string()),
    }
}

/// A card for a word, or for a word in a sentence. The sentence may be blank;
/// the word may be misspelled or misheard.
pub async fn draft(
    pool: &PgPool,
    ai: &AiService,
    user_id: Uuid,
    deck_id: Uuid,
    word: &str,
    sentence: &str,
) -> Result<Draft> {
    let (word, sentence) = (word.trim(), sentence.trim());
    if word.is_empty() {
        return Err(Error::EmptyFields);
    }
    if longer_than(word, MAX_WORD_CHARS) || longer_than(sentence, MAX_SENTENCE_CHARS) {
        return Err(Error::Invalid);
    }
    let from_sentence = !sentence.is_empty();
    let (input, target) = if from_sentence {
        (sentence, word)
    } else {
        (word, "")
    };
    let request = Request {
        kind: Kind::NewCard,
        input,
        target,
        current_card: "",
        hints: "",
        from_sentence,
    };
    ask(pool, ai, user_id, deck_id, request).await
}

/// What the prompt is told is wanted: the new message, after the earlier ones
/// of the chat, which make it understandable.
fn wanted(earlier: &[String], hints: &str) -> String {
    let earlier: Vec<String> = earlier
        .iter()
        .map(|message| message.trim())
        .filter(|message| !message.is_empty())
        .map(|message| format!("- {message}"))
        .collect();
    if earlier.is_empty() {
        return hints.to_string();
    }
    let earlier = earlier.join("\n");
    format!("Earlier requests, already in the current card:\n{earlier}\nAsked now: {hints}")
}

/// Another version of a card as the learner has it, following their hints.
pub async fn regenerate(
    pool: &PgPool,
    ai: &AiService,
    user_id: Uuid,
    deck_id: Uuid,
    card: &notes::Fields,
    earlier: &[String],
    hints: &str,
) -> Result<Draft> {
    let [word, translation, explanation] =
        [&card.word, &card.translation, &card.explanation].map(|field| field.trim());
    let hints = hints.trim();
    // Without its word there is no card to make another version of.
    if word.is_empty() {
        return Err(Error::EmptyFields);
    }
    let fields = [word, translation, explanation];
    if fields
        .iter()
        .any(|field| longer_than(field, notes::MAX_FIELD_CHARS))
        || longer_than(hints, MAX_HINTS_CHARS)
        || earlier.len() > MAX_EARLIER
        || earlier
            .iter()
            .any(|message| longer_than(message, MAX_HINTS_CHARS))
    {
        return Err(Error::Invalid);
    }
    let current_card =
        format!("Word: {word}\nTranslation: {translation}\nExplanation:\n{explanation}");
    let hints = wanted(earlier, hints);
    let request = Request {
        kind: Kind::Regeneration,
        input: word,
        target: "",
        current_card: &current_card,
        hints: &hints,
        from_sentence: false,
    };
    ask(pool, ai, user_id, deck_id, request).await
}

/// Fills the prompt for the deck, asks, and reads the card out of the reply.
async fn ask(
    pool: &PgPool,
    ai: &AiService,
    user_id: Uuid,
    deck_id: Uuid,
    request: Request<'_>,
) -> Result<Draft> {
    let (learning, starting) = decks::languages_of(pool, user_id, deck_id).await?;
    let settings = decks::settings(pool, user_id, deck_id).await?;
    let template = prompts::current(pool).await?;
    let language_instructions = prompts::instructions(pool, &learning.code).await?;
    let prompt = prompts::fill(
        &template,
        &Values {
            learning_language: &learning.english_name,
            starting_language: &starting.english_name,
            level: &settings.level,
            focus: &settings.focus,
            detail: &settings.detail,
            note: &settings.ai_note,
            input: request.input,
            target: request.target,
            current_card: request.current_card,
            hints: request.hints,
            language_instructions: &language_instructions,
        },
    );
    let meta = Meta {
        user_id,
        kind: request.kind,
        deck_id: Some(deck_id),
        subject: request.input.to_string(),
    };
    let reply = ai.text(meta, &prompt, &prompts::card_schema()).await?;

    let card: CardReply = serde_json::from_str(&reply).map_err(|error| {
        // Not the reply itself: it holds what the learner typed.
        tracing::warn!("no card in the reply: {:?}", error.classify());
        Error::AiSilent
    })?;
    if card.problem {
        // The word is what is in doubt, also when a sentence came with it.
        let word = if request.target.is_empty() {
            request.input
        } else {
            request.target
        };
        return Err(Error::WordProblem {
            heard: word.to_string(),
        });
    }
    let trimmed = |text: String| text.trim().to_string();
    let draft = Draft {
        word: trimmed(card.word),
        translation: trimmed(card.translation),
        explanation: trimmed(card.explanation),
        understood_word: trimmed(card.understood_word),
        from_sentence: request.from_sentence,
    };
    // A card without these could not be saved.
    if draft.word.is_empty() || draft.translation.is_empty() {
        tracing::warn!("a card without a word or a translation in the reply");
        return Err(Error::AiSilent);
    }
    Ok(draft)
}
