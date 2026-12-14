//! A provider that calls nobody, for tests. It answers what it is scripted to,
//! and otherwise a card or a transcript of its own.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use async_trait::async_trait;
use serde_json::{Value, json};

use super::{AiError, ModelId, Reply, SpeechModel, TextModel, Usage};

/// Input holding this gets a card that reports a problem with the word.
const PROBLEM: &str = "__problem__";
/// Input holding this gets no answer.
const SILENT: &str = "__silent__";

/// Clones share the script and the count.
#[derive(Clone, Default)]
pub struct Fake(Arc<Mutex<Script>>);

#[derive(Default)]
struct Script {
    replies: VecDeque<Result<Reply, AiError>>,
    delay: Duration,
    calls: usize,
}

impl Fake {
    pub fn new() -> Fake {
        Fake::default()
    }

    /// The answer to the first call that has none yet.
    pub fn script(&self, reply: Result<Reply, AiError>) {
        self.state().replies.push_back(reply);
    }

    /// How long the calls made from now on take.
    pub fn set_delay(&self, delay: Duration) {
        self.state().delay = delay;
    }

    /// How many calls were made, to either model.
    pub fn calls(&self) -> usize {
        self.state().calls
    }

    fn state(&self) -> MutexGuard<'_, Script> {
        self.0.lock().expect("nothing panics holding it")
    }

    async fn answer(&self, own: Result<Reply, AiError>) -> Result<Reply, AiError> {
        let (reply, delay) = {
            let mut state = self.state();
            state.calls += 1;
            (state.replies.pop_front(), state.delay)
        };
        tokio::time::sleep(delay).await;
        reply.unwrap_or(own)
    }
}

fn silence() -> AiError {
    AiError::NoAnswer(format!("the input holds {SILENT}"))
}

fn id(model: &str) -> ModelId {
    ModelId {
        provider: "fake".to_string(),
        model: model.to_string(),
    }
}

#[async_trait]
impl TextModel for Fake {
    fn id(&self) -> ModelId {
        id("fake-text")
    }

    async fn complete(&self, prompt: &str, _schema: &Value) -> Result<Reply, AiError> {
        let card = json!({
            "word": "ev",
            "translation": "casa",
            "explanation": "Ev büyük.\nLa casa è grande.",
            "understood_word": "ev",
            "from_sentence": false,
            "problem": prompt.contains(PROBLEM),
        });
        let own = if prompt.contains(SILENT) {
            Err(silence())
        } else {
            Ok(Reply {
                text: card.to_string(),
                usage: Usage::Tokens {
                    input: prompt.len() as u64,
                    output: 100,
                },
            })
        };
        self.answer(own).await
    }
}

#[async_trait]
impl SpeechModel for Fake {
    fn id(&self) -> ModelId {
        id("fake-speech")
    }

    async fn transcribe(&self, audio: Vec<u8>, _mime: &str, _hint: &str) -> Result<Reply, AiError> {
        let heard = String::from_utf8_lossy(&audio);
        let own = if heard.contains(SILENT) {
            Err(silence())
        } else {
            let text = if heard.contains(PROBLEM) {
                PROBLEM
            } else {
                "ev"
            };
            Ok(Reply {
                text: text.to_string(),
                usage: Usage::Seconds(3.0),
            })
        };
        self.answer(own).await
    }
}
