//! OpenAI's text and transcription APIs. Private to `core::ai`, so that no
//! other code can hold a model and call it past the limits.
//!
//! One call is one request: nothing is retried and no redirect is followed,
//! because the cost of one request is what gets recorded.

use async_trait::async_trait;
use reqwest::{
    StatusCode,
    header::{AUTHORIZATION, HeaderValue},
    multipart::{Form, Part},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use super::{AiError, ModelId, Reply, SpeechModel, TextModel, Usage, prices::MAX_OUTPUT_TOKENS};
use crate::core::{Error, Result};

/// Where the real API is.
pub(super) const BASE_URL: &str = "https://api.openai.com/v1";

/// How to reach the API.
#[derive(Clone)]
pub(super) struct Api {
    client: reqwest::Client,
    authorization: HeaderValue,
    base_url: String,
}

impl Api {
    pub(super) fn new(key: &str, base_url: &str) -> Result<Api> {
        // The error must not show the key.
        let mut authorization = HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| {
            Error::Internal("OPENAI_API_KEY holds characters that cannot be sent".to_string())
        })?;
        authorization.set_sensitive(true);
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .build()
            .map_err(|error| Error::Internal(format!("no HTTP client: {error}")))?;
        Ok(Api {
            client,
            authorization,
            base_url: base_url.to_string(),
        })
    }

    fn post(&self, path: &str) -> reqwest::RequestBuilder {
        self.client
            .post(format!("{}{path}", self.base_url))
            .header(AUTHORIZATION, self.authorization.clone())
    }

    /// Sends the request once and reads the reply. Only a 4xx is a clear
    /// refusal, which costs nothing. Anything else that is not a readable
    /// reply may have been billed: a 408 too, being a timeout.
    async fn send<T: DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
    ) -> std::result::Result<T, AiError> {
        let broken = |error: reqwest::Error| AiError::NoAnswer(format!("{error:?}"));
        let response = request.send().await.map_err(broken)?;
        let status = response.status();
        if status.is_client_error() && status != StatusCode::REQUEST_TIMEOUT {
            // Of the body only the code is logged: the message can quote the key.
            let body: Value = response.json().await.unwrap_or_default();
            let code = body["error"]["code"].as_str().unwrap_or("no code");
            return Err(AiError::Refused(format!("HTTP {status}, {code}")));
        }
        if !status.is_success() {
            return Err(AiError::NoAnswer(format!("HTTP {status}")));
        }
        let body = response.bytes().await.map_err(broken)?;
        serde_json::from_slice(&body)
            .map_err(|error| AiError::NoAnswer(format!("unreadable reply: {error}")))
    }
}

pub(super) struct Text {
    pub(super) api: Api,
    pub(super) model: String,
}

pub(super) struct Speech {
    pub(super) api: Api,
    pub(super) model: String,
}

fn id(model: &str) -> ModelId {
    ModelId {
        provider: "openai".to_string(),
        model: model.to_string(),
    }
}

/// A reply of the Responses API, as far as it is used.
#[derive(Deserialize)]
struct Response {
    status: String,
    #[serde(default)]
    output: Vec<Item>,
    usage: TokenUsage,
}

#[derive(Deserialize)]
struct Item {
    content: Option<Vec<Content>>,
}

#[derive(Deserialize)]
struct Content {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct TokenUsage {
    input_tokens: u64,
    output_tokens: u64,
}

impl From<TokenUsage> for Usage {
    fn from(usage: TokenUsage) -> Usage {
        Usage::Tokens {
            input: usage.input_tokens,
            output: usage.output_tokens,
        }
    }
}

#[derive(Deserialize)]
struct Transcription {
    text: String,
    usage: TranscriptionUsage,
}

/// Which one comes depends on how the model is billed.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum TranscriptionUsage {
    Tokens(TokenUsage),
    Duration { seconds: f64 },
}

#[async_trait]
impl TextModel for Text {
    fn id(&self) -> ModelId {
        id(&self.model)
    }

    async fn complete(&self, prompt: &str, schema: &Value) -> std::result::Result<Reply, AiError> {
        let body = json!({
            "model": self.model,
            "input": prompt,
            "max_output_tokens": MAX_OUTPUT_TOKENS,
            // The prices and the output cap count on a card being written without
            // thinking first: thinking is billed as output and eats the cap.
            "reasoning": {"effort": "none"},
            // Nothing of the learner's is kept there for later.
            "store": false,
            // The price list holds the standard prices, whatever tier the
            // account's project is set to.
            "service_tier": "default",
            "text": {"format": {
                "type": "json_schema",
                "name": "reply",
                "strict": true,
                "schema": schema,
            }},
        });
        let response: Response = self
            .api
            .send(self.api.post("/responses").json(&body))
            .await?;

        // A reply cut short or declined is billed like any other, so its usage
        // counts; only its text is of no use.
        let mut text = String::new();
        if response.status == "completed" {
            let content = response.output.into_iter().filter_map(|item| item.content);
            for part in content.flatten() {
                if part.kind == "output_text" {
                    text.push_str(&part.text);
                }
            }
        }
        if text.is_empty() {
            tracing::warn!("no text in a reply with status {}", response.status);
        }
        Ok(Reply {
            text,
            usage: response.usage.into(),
        })
    }
}

#[async_trait]
impl SpeechModel for Speech {
    fn id(&self) -> ModelId {
        id(&self.model)
    }

    async fn transcribe(
        &self,
        audio: Vec<u8>,
        mime: &str,
        hint: &str,
    ) -> std::result::Result<Reply, AiError> {
        // The API tells the format by the file's name. Nothing is sent for a
        // type it cannot be told of, so that refusal costs nothing.
        let base = mime.split(';').next().unwrap_or_default().trim();
        let extension = match base {
            "audio/mp4" => "mp4",
            "audio/webm" => "webm",
            _ => return Err(AiError::Refused(format!("no file name for {mime}"))),
        };
        let file = Part::bytes(audio)
            .file_name(format!("audio.{extension}"))
            .mime_str(base)
            .map_err(|error| AiError::Refused(format!("{error}")))?;
        let mut form = Form::new()
            .part("file", file)
            .text("model", self.model.clone())
            .text("response_format", "json");
        if !hint.is_empty() {
            form = form.text("prompt", hint.to_string());
        }
        let request = self.api.post("/audio/transcriptions").multipart(form);
        let heard: Transcription = self.api.send(request).await?;

        Ok(Reply {
            text: heard.text,
            usage: match heard.usage {
                TranscriptionUsage::Tokens(usage) => usage.into(),
                TranscriptionUsage::Duration { seconds } => Usage::Seconds(seconds),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    };

    use super::*;

    const KEY: &str = "sk-test-secret";

    /// A request as the server got it: its head in lower case, and its body.
    #[derive(Clone)]
    struct Request {
        head: String,
        body: String,
    }

    /// A server on this machine that answers every request with the same bytes,
    /// or, with none, hangs up without an answer.
    struct Server {
        base_url: String,
        requests: Arc<Mutex<Vec<Request>>>,
    }

    impl Server {
        async fn answering(status: u16, body: &str) -> Server {
            Server::start(Some(format!(
                "HTTP/1.1 {status} Status\r\ncontent-type: application/json\r\n\
                 location: /v1/elsewhere\r\ncontent-length: {}\r\n\
                 connection: close\r\n\r\n{body}",
                body.len()
            )))
            .await
        }

        async fn start(answer: Option<String>) -> Server {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base_url = format!("http://{}/v1", listener.local_addr().unwrap());
            let requests = Arc::new(Mutex::new(Vec::new()));
            let seen = requests.clone();
            tokio::spawn(async move {
                loop {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let request = read(&mut socket).await;
                    seen.lock().unwrap().push(request);
                    if let Some(answer) = &answer {
                        socket.write_all(answer.as_bytes()).await.unwrap();
                        socket.shutdown().await.unwrap();
                    }
                }
            });
            Server { base_url, requests }
        }

        fn text(&self) -> Text {
            Text {
                api: Api::new(KEY, &self.base_url).unwrap(),
                model: "text-model".to_string(),
            }
        }

        fn speech(&self) -> Speech {
            Speech {
                api: Api::new(KEY, &self.base_url).unwrap(),
                model: "speech-model".to_string(),
            }
        }

        fn requests(&self) -> Vec<Request> {
            self.requests.lock().unwrap().clone()
        }
    }

    async fn read(socket: &mut TcpStream) -> Request {
        let mut bytes = Vec::new();
        loop {
            let mut part = [0; 4096];
            let got = socket.read(&mut part).await.unwrap();
            assert!(got > 0, "the request broke off");
            bytes.extend_from_slice(&part[..got]);
            let text = String::from_utf8_lossy(&bytes);
            if let Some((head, body)) = text.split_once("\r\n\r\n") {
                let head = head.to_ascii_lowercase();
                let length: usize = head
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: "))
                    .expect("no length")
                    .parse()
                    .unwrap();
                if body.len() >= length {
                    let body = body.to_string();
                    return Request { head, body };
                }
            }
        }
    }

    fn response(status: &str, output: Value) -> String {
        json!({
            "status": status,
            "output": output,
            "usage": {
                "input_tokens": 321,
                "input_tokens_details": {"cached_tokens": 100},
                "output_tokens": 45,
                "total_tokens": 366,
            },
        })
        .to_string()
    }

    fn message(content: Value) -> Value {
        json!({"type": "message", "role": "assistant", "content": content})
    }

    fn output_text(text: &str) -> Value {
        json!({"type": "output_text", "text": text, "annotations": []})
    }

    async fn ask(server: &Server) -> std::result::Result<Reply, AiError> {
        server.text().complete("the prompt", &json!({})).await
    }

    async fn hear(server: &Server) -> std::result::Result<Reply, AiError> {
        let audio = b"sound".to_vec();
        server.speech().transcribe(audio, "audio/webm", "").await
    }

    const USED: Usage = Usage::Tokens {
        input: 321,
        output: 45,
    };

    #[tokio::test]
    async fn a_text_call_asks_for_a_reply_of_the_schema_and_a_bounded_length() {
        let body = response("completed", json!([message(json!([output_text("{}")]))]));
        let server = Server::answering(200, &body).await;
        let schema = json!({"type": "object", "properties": {}});

        server.text().complete("Say \"ev\"", &schema).await.unwrap();

        let [request] = &server.requests()[..] else {
            panic!("not one request");
        };
        assert!(request.head.starts_with("post /v1/responses "));
        assert!(
            request
                .head
                .contains(&format!("authorization: bearer {KEY}"))
        );
        assert!(request.head.contains("content-type: application/json"));
        assert_eq!(
            serde_json::from_str::<Value>(&request.body).unwrap(),
            json!({
                "model": "text-model",
                "input": "Say \"ev\"",
                "max_output_tokens": 1500,
                "reasoning": {"effort": "none"},
                "store": false,
                "service_tier": "default",
                "text": {"format": {
                    "type": "json_schema",
                    "name": "reply",
                    "strict": true,
                    "schema": schema,
                }},
            })
        );
    }

    #[tokio::test]
    async fn a_text_reply_is_the_output_text_with_the_providers_usage() {
        // A reasoning model also answers with what is no part of the reply.
        let output = json!([
            {"type": "reasoning", "summary": []},
            message(json!([output_text("{\"word\":"), output_text("\"ev\"}")])),
        ]);
        let server = Server::answering(200, &response("completed", output)).await;

        let reply = ask(&server).await.unwrap();

        assert_eq!(reply.text, "{\"word\":\"ev\"}");
        assert_eq!(reply.usage, USED);
        assert_eq!(server.text().id().provider, "openai");
        assert_eq!(server.text().id().model, "text-model");
    }

    /// The call was billed and the provider says for how much, so that is what
    /// is recorded; there is just no card in it.
    #[tokio::test]
    async fn a_reply_cut_short_or_declined_has_no_text_and_keeps_its_usage() {
        let cut = response(
            "incomplete",
            json!([message(json!([output_text("{\"word\":\"e")]))]),
        );
        let declined = response(
            "completed",
            json!([message(json!([{"type": "refusal", "refusal": "no"}]))]),
        );

        for body in [cut, declined] {
            let server = Server::answering(200, &body).await;
            let reply = ask(&server).await.unwrap();
            assert_eq!((reply.text.as_str(), reply.usage), ("", USED));
        }
    }

    #[tokio::test]
    async fn a_clear_refusal_is_one() {
        let body = json!({"error": {
            "message": "Incorrect API key provided: sk-test-***cret",
            "type": "invalid_request_error",
            "code": "invalid_api_key",
        }})
        .to_string();

        for status in [400, 401, 403, 404, 413, 429] {
            let server = Server::answering(status, &body).await;
            for result in [ask(&server).await, hear(&server).await] {
                let Err(AiError::Refused(why)) = result else {
                    panic!("{status}: {result:?}");
                };
                assert!(why.contains(&status.to_string()), "{why}");
                assert!(why.contains("invalid_api_key"), "{why}");
                // The provider's message can show parts of the key.
                assert!(!why.contains("sk-test"), "{why}");
            }
        }
    }

    #[tokio::test]
    async fn an_answer_that_may_have_been_billed_is_no_answer_and_is_not_asked_again() {
        let answers = [
            (302, ""),
            (307, ""),
            (408, ""),
            (500, "{\"error\":{}}"),
            (503, "busy"),
            (200, "not JSON"),
            (200, "{\"status\":\"completed\",\"output\":[]}"),
        ];
        for (status, body) in answers {
            let server = Server::answering(status, body).await;
            for result in [ask(&server).await, hear(&server).await] {
                assert!(
                    matches!(result, Err(AiError::NoAnswer(_))),
                    "{status} {body}: {result:?}"
                );
            }
            assert_eq!(server.requests().len(), 2, "{status} {body}");
        }
    }

    #[tokio::test]
    async fn a_broken_connection_is_no_answer_and_is_not_tried_again() {
        let server = Server::start(None).await;

        for result in [ask(&server).await, hear(&server).await] {
            assert!(matches!(result, Err(AiError::NoAnswer(_))), "{result:?}");
        }
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_server_that_cannot_be_reached_is_no_answer() {
        let text = Text {
            // Nothing listens on port 1.
            api: Api::new(KEY, "http://127.0.0.1:1/v1").unwrap(),
            model: "text-model".to_string(),
        };

        let result = text.complete("the prompt", &json!({})).await;

        let Err(AiError::NoAnswer(why)) = result else {
            panic!("{result:?}");
        };
        assert!(!why.contains(KEY), "{why}");
    }

    #[tokio::test]
    async fn a_recording_is_sent_as_a_file_named_for_its_type() {
        let body = json!({"text": "ev", "usage": {"type": "duration", "seconds": 4}});
        let server = Server::answering(200, &body.to_string()).await;
        let speech = server.speech();

        for (mime, kind) in [("audio/mp4", "mp4"), ("audio/webm;codecs=opus", "webm")] {
            speech
                .transcribe(b"sound".to_vec(), mime, "Turkish words")
                .await
                .unwrap();

            let request = server.requests().pop().unwrap();
            assert!(request.head.starts_with("post /v1/audio/transcriptions "));
            assert!(
                request
                    .head
                    .contains(&format!("authorization: bearer {KEY}"))
            );
            assert!(request.head.contains("multipart/form-data; boundary="));
            let part = |text: &str| assert!(request.body.contains(text), "{}", request.body);
            part(&format!(
                "name=\"file\"; filename=\"audio.{kind}\"\r\nContent-Type: audio/{kind}\r\n\r\nsound"
            ));
            part("name=\"model\"\r\n\r\nspeech-model");
            part("name=\"prompt\"\r\n\r\nTurkish words");
            part("name=\"response_format\"\r\n\r\njson");
        }
        hear(&server).await.unwrap();
        assert!(!server.requests()[2].body.contains("name=\"prompt\""));
    }

    #[tokio::test]
    async fn a_transcript_comes_with_the_usage_in_either_of_its_shapes() {
        let seconds = json!({"type": "duration", "seconds": 4.5});
        let tokens = json!({
            "type": "tokens", "input_tokens": 321, "output_tokens": 45, "total_tokens": 366,
        });

        for (usage, expected) in [(seconds, Usage::Seconds(4.5)), (tokens, USED)] {
            let body = json!({"text": "ev", "usage": usage});
            let server = Server::answering(200, &body.to_string()).await;

            let reply = hear(&server).await.unwrap();

            assert_eq!((reply.text.as_str(), reply.usage), ("ev", expected));
            assert_eq!(server.speech().id().provider, "openai");
            assert_eq!(server.speech().id().model, "speech-model");
        }
    }

    #[tokio::test]
    async fn a_recording_of_another_type_is_not_sent() {
        let server = Server::answering(200, "{}").await;

        let result = server
            .speech()
            .transcribe(b"sound".to_vec(), "text/plain", "")
            .await;

        assert!(matches!(result, Err(AiError::Refused(_))), "{result:?}");
        assert!(server.requests().is_empty());
    }

    #[test]
    fn a_key_that_cannot_be_sent_is_refused_without_being_shown() {
        let result = Api::new("sk-secret\nsk-more", BASE_URL);

        let why = result.map(|_| ()).unwrap_err().to_string();
        assert!(why.contains("OPENAI_API_KEY"), "{why}");
        assert!(!why.contains("sk-"), "{why}");
    }
}
