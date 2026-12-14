//! AI providers, and `AiService`, the only way to call one: it checks the user's
//! limits first and records what the call cost. A provider handed to it cannot
//! be taken out again, so nothing else can call it.

pub mod fake;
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
use sqlx::PgPool;
use uuid::Uuid;

pub use prices::Prices;

use super::{Error, Result, limits};

/// How long a provider has to answer.
const TIMEOUT: Duration = Duration::from_secs(60);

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

    /// Asks the text model for an answer in the shape of `schema`.
    pub async fn text(&self, meta: Meta, prompt: &str, schema: &Value) -> Result<String> {
        let model = self.text.clone().ok_or(Error::AiSilent)?;
        let id = model.id();
        // The schema is sent along with the prompt, and paid for like it.
        let bytes = prompt.len() + schema.to_string().len();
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
        // the server stops in the middle.
        let row = self.record(&meta, &model, most, now).await?;

        let reply = tokio::time::timeout(TIMEOUT, call)
            .await
            .unwrap_or_else(|_| Err(AiError::NoAnswer("timed out".to_string())));
        match reply {
            Ok(reply) => {
                let cost = self.prices.cost_micros(&model, &reply.usage);
                let cost = cost.unwrap_or_else(|| {
                    tracing::error!("no price for {:?} of {}", reply.usage, model.model);
                    most
                });
                let transcript = (meta.kind == Kind::Transcription).then_some(&*reply.text);
                self.settle(meta.user_id, row, cost, transcript).await?;
                Ok(reply.text)
            }
            Err(error) => {
                tracing::warn!("{error}");
                if let AiError::Refused(_) = error {
                    self.settle(meta.user_id, row, 0, None).await?;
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
        .fetch_optional(&self.pool)
        .await?
        .ok_or(Error::NotFound)
    }

    /// Replaces the most the call could cost with what it did cost.
    async fn settle(
        &self,
        user_id: Uuid,
        row: Uuid,
        cost: i64,
        subject: Option<&str>,
    ) -> Result<()> {
        sqlx::query(
            "update ai_costs set cost_micros = $3, subject = coalesce($4, subject)
             where id = $2 and user_id = $1",
        )
        .bind(user_id)
        .bind(row)
        .bind(cost)
        .bind(subject)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
