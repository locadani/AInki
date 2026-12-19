//! AI providers, and `AiService`, the only way to call one: it checks the user's
//! limits first and records what the call cost. A provider handed to it cannot
//! be taken out again, so nothing else can call it.

pub mod fake;
mod openai;
pub mod prices;

use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

pub use prices::Prices;

use super::{Error, Result, credits, limits};

/// How long a provider has to answer.
const TIMEOUT: Duration = Duration::from_secs(60);

/// The OpenAI key. It is never printed.
#[derive(Clone)]
pub struct ApiKey(String);

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApiKey(..)")
    }
}

/// What the environment says about OpenAI. There is no model unless one is
/// named: which to use, and pay for, is the owner's choice.
#[derive(Debug, Clone, Default)]
pub struct OpenAiSettings {
    pub api_key: Option<ApiKey>,
    pub text_model: Option<String>,
    pub speech_model: Option<String>,
}

impl OpenAiSettings {
    /// `var` reads an environment variable; an empty one is one not set.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> OpenAiSettings {
        let var = |name| {
            var(name)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        OpenAiSettings {
            api_key: var("OPENAI_API_KEY").map(ApiKey),
            text_model: var("AI_TEXT_MODEL"),
            speech_model: var("AI_SPEECH_MODEL"),
        }
    }

    /// The connection, if there is a key.
    fn api(&self) -> Result<Option<openai::Api>> {
        let api = |key: &ApiKey| openai::Api::new(&key.0, openai::BASE_URL);
        self.api_key.as_ref().map(api).transpose()
    }
}

/// What a provider says a call used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Usage {
    Tokens { input: u64, output: u64 },
    Seconds(f64),
}

/// A provider's answer.
#[derive(Debug, Clone)]
pub struct Reply {
    pub text: String,
    pub usage: Usage,
}

/// The name a model is priced and recorded under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelId {
    pub provider: String,
    pub model: String,
}

/// Why a call brought no reply. The text is for the log.
#[derive(Debug, Clone, thiserror::Error)]
pub enum AiError {
    /// The provider answered with an error, so the call costs nothing.
    #[error("the provider refused: {0}")]
    Refused(String),
    /// A timeout or a broken connection: the provider may have done the work.
    #[error("no answer from the provider: {0}")]
    NoAnswer(String),
}

#[async_trait]
pub trait TextModel: Send + Sync {
    fn id(&self) -> ModelId;

    /// An answer to `prompt` in the shape of the JSON `schema`.
    async fn complete(&self, prompt: &str, schema: &Value) -> std::result::Result<Reply, AiError>;
}

#[async_trait]
pub trait SpeechModel: Send + Sync {
    fn id(&self) -> ModelId;

    /// What is said in `audio`. `hint` tells the model what to expect.
    async fn transcribe(
        &self,
        audio: Vec<u8>,
        mime: &str,
        hint: &str,
    ) -> std::result::Result<Reply, AiError>;
}

/// What a call is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Transcription,
    NewCard,
    Regeneration,
}

impl Kind {
    /// As the database spells it.
    fn name(self) -> &'static str {
        match self {
            Kind::Transcription => "transcription",
            Kind::NewCard => "new_card",
            Kind::Regeneration => "regeneration",
        }
    }
}

/// Who a call is for, and what is recorded about it.
#[derive(Debug, Clone)]
pub struct Meta {
    pub user_id: Uuid,
    pub kind: Kind,
    /// A deck of the user's, not deleted.
    pub deck_id: Option<Uuid>,
    /// For a transcription the transcript takes its place.
    pub subject: String,
}

/// The schema is sent along with the prompt, and paid for like it.
fn sent_bytes(prompt: &str, schema: &Value) -> usize {
    prompt.len() + schema.to_string().len()
}

/// The provider's answer, if it gives one in time.
async fn in_time(
    call: impl Future<Output = std::result::Result<Reply, AiError>>,
) -> std::result::Result<Reply, AiError> {
    tokio::time::timeout(TIMEOUT, call)
        .await
        .unwrap_or_else(|_| Err(AiError::NoAnswer("timed out".to_string())))
}

/// What a reply cost; `most` if the price list cannot say.
fn cost_of(prices: &Prices, model: &ModelId, reply: &Reply, most: i64) -> i64 {
    prices.cost_micros(model, &reply.usage).unwrap_or_else(|| {
        tracing::error!("no price for {:?} of {}", reply.usage, model.model);
        most
    })
}

/// What a trial of a prompt brought and cost.
#[derive(Debug)]
pub struct Trial {
    pub reply: std::result::Result<String, AiError>,
    pub cost_micros: i64,
}

/// Asks the OpenAI text model, with no limit and no record of the cost.
///
/// Only for the owner's `try_prompt` tool, run on their own machine with their
/// own key. Nothing the server runs may call this: every AI call of the app
/// goes through [`AiService`].
pub async fn try_text(
    settings: &OpenAiSettings,
    prices: &Prices,
    prompt: &str,
    schema: &Value,
) -> Result<Trial> {
    let missing = |name: &str| Error::Internal(format!("{name} is not set"));
    let api = settings.api()?.ok_or_else(|| missing("OPENAI_API_KEY"))?;
    let model = settings.text_model.clone();
    let model = model.ok_or_else(|| missing("AI_TEXT_MODEL"))?;
    trial(&openai::Text { api, model }, prices, prompt, schema).await
}

async fn trial(
    model: &dyn TextModel,
    prices: &Prices,
    prompt: &str,
    schema: &Value,
) -> Result<Trial> {
    let id = model.id();
    prices.check_text(&id)?;
    let most = prices
        .max_cost_micros(&id, sent_bytes(prompt, schema))
        .ok_or_else(|| Error::Internal(format!("no price for {}", id.model)))?;
    let reply = in_time(model.complete(prompt, schema)).await;
    let cost_micros = match &reply {
        Ok(reply) => cost_of(prices, &id, reply, most),
        Err(AiError::Refused(_)) => 0,
        Err(AiError::NoAnswer(_)) => most,
    };
    Ok(Trial {
        reply: reply.map(|reply| reply.text),
        cost_micros,
    })
}

/// One lock for each user who has made a call.
type Locks = Mutex<HashMap<Uuid, Arc<tokio::sync::Mutex<()>>>>;

/// Clones share the locks, so a user's calls run one at a time among all of
/// them. The server makes one.
#[derive(Clone)]
pub struct AiService {
    pool: PgPool,
    text: Option<Arc<dyn TextModel>>,
    speech: Option<Arc<dyn SpeechModel>>,
    prices: Arc<Prices>,
    locks: Arc<Locks>,
}

impl AiService {
    /// Without a model, its calls answer that the AI is silent. A model the
    /// price list does not cover in full is refused: its calls could not be
    /// counted.
    pub fn new(
        pool: PgPool,
        text: Option<Arc<dyn TextModel>>,
        speech: Option<Arc<dyn SpeechModel>>,
        prices: Prices,
    ) -> Result<AiService> {
        if let Some(model) = &text {
            prices.check_text(&model.id())?;
        }
        if let Some(model) = &speech {
            prices.check_speech(&model.id())?;
        }
        Ok(AiService {
            pool,
            text,
            speech,
            prices: Arc::new(prices),
            locks: Arc::default(),
        })
    }

    /// The real provider. Without a key there is no model, and without the
    /// name of one there is not that one; the calls answer that the AI is silent.
    pub fn openai(pool: PgPool, settings: &OpenAiSettings, prices: Prices) -> Result<AiService> {
        let api = settings.api()?;
        let text = api.clone().zip(settings.text_model.clone());
        let speech = api.zip(settings.speech_model.clone());
        if text.is_none() {
            tracing::warn!("no OPENAI_API_KEY or AI_TEXT_MODEL: no AI cards");
        }
        if speech.is_none() {
            tracing::warn!("no OPENAI_API_KEY or AI_SPEECH_MODEL: no spoken requests");
        }
        AiService::new(
            pool,
            text.map(|(api, model)| Arc::new(openai::Text { api, model }) as _),
            speech.map(|(api, model)| Arc::new(openai::Speech { api, model }) as _),
            prices,
        )
    }

    /// Asks the text model for an answer in the shape of `schema`.
    pub async fn text(&self, meta: Meta, prompt: &str, schema: &Value) -> Result<String> {
        let model = self.text.clone().ok_or(Error::AiSilent)?;
        let id = model.id();
        let bytes = sent_bytes(prompt, schema);
        let (prompt, schema) = (prompt.to_string(), schema.clone());
        let call = async move { model.complete(&prompt, &schema).await };
        self.metered(meta, id, bytes, call).await
    }

    /// Asks the speech model what is said in `audio`.
    pub async fn speech(
        &self,
        meta: Meta,
        audio: Vec<u8>,
        mime: &str,
        hint: &str,
    ) -> Result<String> {
        let model = self.speech.clone().ok_or(Error::AiSilent)?;
        let id = model.id();
        let (mime, hint) = (mime.to_string(), hint.to_string());
        let call = async move { model.transcribe(audio, &mime, &hint).await };
        // Speech has its most per call, whatever is sent.
        self.metered(meta, id, 0, call).await
    }

    /// Runs the call on a task of its own, so that it is carried through and
    /// recorded even if whoever asked stops waiting. `call` has not started.
    async fn metered(
        &self,
        meta: Meta,
        model: ModelId,
        prompt_bytes: usize,
        call: impl Future<Output = std::result::Result<Reply, AiError>> + Send + 'static,
    ) -> Result<String> {
        let service = self.clone();
        tokio::spawn(async move { service.run(meta, model, prompt_bytes, call).await })
            .await
            .map_err(|error| Error::Internal(format!("the AI call stopped: {error}")))?
    }

    async fn run(
        &self,
        meta: Meta,
        model: ModelId,
        prompt_bytes: usize,
        call: impl Future<Output = std::result::Result<Reply, AiError>>,
    ) -> Result<String> {
        let lock = self.lock_of(meta.user_id);
        // Held until the cost is written, so that the next call counts it.
        let _turn = lock.lock().await;

        let now = Utc::now();
        let limits = limits::status(&self.pool, meta.user_id, now).await?;
        if limits.reached.is_some() {
            return Err(Error::AiLimit(limits));
        }
        let most = self
            .prices
            .max_cost_micros(&model, prompt_bytes)
            .ok_or_else(|| Error::Internal(format!("no price for {}", model.model)))?;
        // Written before the call: it stands if no answer ever comes, also if
        // the server stops in the middle. What the free allowance does not
        // cover is taken from the credits.
        let mut tx = self.pool.begin().await?;
        let row = self.record(&mut tx, &meta, &model, most, now).await?;
        let wanted = most - limits.left_today;
        let drawn = credits::draw(&mut tx, meta.user_id, row, wanted, now).await?;
        tx.commit().await?;
        // What neither the allowance nor the credits cover. A call that costs
        // less than the most gives this up first, then credits.
        let uncovered = (wanted - drawn).max(0);

        match in_time(call).await {
            Ok(reply) => {
                let cost = cost_of(&self.prices, &model, &reply, most);
                let transcript = (meta.kind == Kind::Transcription).then_some(&*reply.text);
                let unused = most - cost - uncovered;
                self.settle(meta.user_id, row, cost, unused, transcript)
                    .await?;
                Ok(reply.text)
            }
            Err(error) => {
                tracing::warn!("{error}");
                if let AiError::Refused(_) = error {
                    self.settle(meta.user_id, row, 0, drawn, None).await?;
                }
                Err(Error::AiSilent)
            }
        }
    }

    fn lock_of(&self, user_id: Uuid) -> Arc<tokio::sync::Mutex<()>> {
        let mut locks = self.locks.lock().expect("nothing panics holding it");
        locks.entry(user_id).or_default().clone()
    }

    async fn record(
        &self,
        tx: &mut PgConnection,
        meta: &Meta,
        model: &ModelId,
        cost: i64,
        now: DateTime<Utc>,
    ) -> Result<Uuid> {
        sqlx::query_scalar(
            "insert into ai_costs
                 (user_id, at, kind, provider, model, deck_id, subject, cost_micros)
             select $1, $2, $3, $4, $5, $6, $7, $8
             where $6::uuid is null
                 or exists (select 1 from decks
                     where id = $6 and user_id = $1 and deleted_at is null)
             returning id",
        )
        .bind(meta.user_id)
        .bind(now)
        .bind(meta.kind.name())
        .bind(&model.provider)
        .bind(&model.model)
        .bind(meta.deck_id)
        .bind(&meta.subject)
        .bind(cost)
        .fetch_optional(tx)
        .await?
        .ok_or(Error::NotFound)
    }

    /// Replaces the most the call could cost with what it did cost, and returns
    /// the credits it did not need.
    async fn settle(
        &self,
        user_id: Uuid,
        row: Uuid,
        cost: i64,
        unused_credits: i64,
        subject: Option<&str>,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "update ai_costs set cost_micros = $3, subject = coalesce($4, subject)
             where id = $2 and user_id = $1",
        )
        .bind(user_id)
        .bind(row)
        .bind(cost)
        .bind(subject)
        .execute(&mut *tx)
        .await?;
        credits::give_back(&mut tx, row, unused_credits).await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{fake::Fake, *};

    const PRICES: &str = r#"
        [[price]]
        provider = "fake"
        model = "fake-text"
        input_per_million = 1.0
        output_per_million = 4.0
    "#;

    /// A trial is paid like any call, so it is counted like one.
    #[tokio::test]
    async fn a_trial_says_what_it_cost_also_without_an_answer() {
        let prices = Prices::parse(PRICES).unwrap();
        let fake = Fake::new();
        fake.script(Ok(Reply {
            text: "hello".to_string(),
            usage: Usage::Tokens {
                input: 1_000,
                output: 500,
            },
        }));
        fake.script(Err(AiError::Refused("no".to_string())));
        fake.script(Err(AiError::NoAnswer("no".to_string())));
        let cost = async || {
            let trial = trial(&fake, &prices, "abcd", &json!({})).await.unwrap();
            (trial.reply.ok(), trial.cost_micros)
        };

        assert_eq!(cost().await, (Some("hello".to_string()), 3_000));
        assert_eq!(cost().await, (None, 0));
        // 6 bytes sent, then the longest answer.
        assert_eq!(cost().await, (None, 6_006));
    }

    #[tokio::test]
    async fn a_trial_needs_a_key_a_model_and_its_price() {
        let prices = Prices::parse(PRICES).unwrap();
        let settings = |key: Option<&str>, model: Option<&str>| {
            OpenAiSettings::from_vars(|name| match name {
                "OPENAI_API_KEY" => key.map(str::to_string),
                "AI_TEXT_MODEL" => model.map(str::to_string),
                _ => None,
            })
        };

        // Each is refused before anything is sent.
        for (key, model, missing) in [
            (None, Some("m"), "OPENAI_API_KEY"),
            (Some("sk-test"), None, "AI_TEXT_MODEL"),
            (Some("sk-test"), Some("unpriced"), "unpriced"),
        ] {
            let result = try_text(&settings(key, model), &prices, "p", &json!({})).await;

            let why = result.map(|_| ()).unwrap_err().to_string();
            assert!(why.contains(missing), "{why}");
        }
    }
}
