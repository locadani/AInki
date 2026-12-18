//! The prompt a card is made with: the one an admin uploaded last. The first
//! one is put in the database by a migration; nothing is built into the program,
//! so changing the prompt never needs a deploy. The shape of the reply is not
//! part of it: code passes it as a schema, so that no upload can break it.

use serde_json::{Value, json};
use sqlx::PgPool;

use super::{Error, Result};

/// Where the instructions of the learning language go.
const INSTRUCTIONS: &str = "{{language_instructions}}";
const MAX_INSTRUCTIONS_CHARS: usize = 10_000;

/// The largest prompt that can be uploaded, in bytes.
const MAX_BYTES: usize = 65_536;

/// What the placeholders of a prompt stand for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Values<'a> {
    pub learning_language: &'a str,
    pub starting_language: &'a str,
    pub level: &'a str,
    pub focus: &'a str,
    pub detail: &'a str,
    pub note: &'a str,
    pub input: &'a str,
    pub target: &'a str,
    pub current_card: &'a str,
    pub hints: &'a str,
    /// What the admin wrote for the learning language.
    pub language_instructions: &'a str,
}

/// The prompt in use.
pub async fn current(pool: &PgPool) -> Result<String> {
    let latest: Option<String> =
        sqlx::query_scalar("select body from prompts order by uploaded_at desc limit 1")
            .fetch_optional(pool)
            .await?;
    latest.ok_or_else(|| Error::Internal("the prompts table is empty".to_string()))
}

/// Puts `file` in the place of the prompt in use.
pub async fn upload(pool: &PgPool, file: &[u8]) -> Result<()> {
    let body = text_of(file).ok_or(Error::BadPromptFile)?;
    sqlx::query("insert into prompts (body) values ($1)")
        .bind(body)
        .execute(pool)
        .await?;
    Ok(())
}

/// What was written for the language `code`, empty when nothing was.
pub async fn instructions(pool: &PgPool, code: &str) -> Result<String> {
    let found: Option<String> = sqlx::query_scalar(
        "select coalesce(i.body, '') from languages l
         left join language_instructions i on i.language = l.code
         where l.code = $1",
    )
    .bind(code)
    .fetch_optional(pool)
    .await?;
    found.ok_or(Error::NotFound)
}

#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct Instructions {
    pub language: String,
    pub instructions: String,
}

/// Every language something was written for.
pub async fn all_instructions(pool: &PgPool) -> Result<Vec<Instructions>> {
    let all = sqlx::query_as(
        "select language, body as instructions from language_instructions order by language",
    )
    .fetch_all(pool)
    .await?;
    Ok(all)
}

/// Keeps `body` for the language `code`. A blank one removes what was there.
pub async fn set_instructions(pool: &PgPool, code: &str, body: &str) -> Result<()> {
    // Also says when there is no such language.
    instructions(pool, code).await?;
    let body = body.trim();
    if body.is_empty() {
        sqlx::query("delete from language_instructions where language = $1")
            .bind(code)
            .execute(pool)
            .await?;
        return Ok(());
    }
    if body.chars().count() > MAX_INSTRUCTIONS_CHARS || text_of(body.as_bytes()).is_none() {
        return Err(Error::Invalid);
    }
    sqlx::query(
        "insert into language_instructions (language, body) values ($1, $2)
         on conflict (language) do update set body = excluded.body",
    )
    .bind(code)
    .bind(body)
    .execute(pool)
    .await?;
    Ok(())
}

/// The file as a prompt, or None if it cannot be one: it must be text of a
/// sensible length that says something, with no control character other than
/// those of line ends and tabs.
pub fn text_of(file: &[u8]) -> Option<&str> {
    if file.len() > MAX_BYTES {
        return None;
    }
    let text = std::str::from_utf8(file).ok()?;
    let control = |c: char| c.is_control() && !matches!(c, '\n' | '\r' | '\t');
    (!text.trim().is_empty() && !text.contains(control)).then_some(text)
}

/// `template` with each `{{name}}` of `values` filled in. What is filled in is
/// not looked at again, so a user cannot write a placeholder of their own.
/// A template with no place for the language instructions gets them at its end.
pub fn fill(template: &str, values: &Values) -> String {
    let named = [
        ("{{learning_language}}", values.learning_language),
        ("{{starting_language}}", values.starting_language),
        ("{{level}}", values.level),
        ("{{focus}}", values.focus),
        ("{{detail}}", values.detail),
        ("{{note}}", values.note),
        ("{{input}}", values.input),
        ("{{target}}", values.target),
        ("{{current_card}}", values.current_card),
        ("{{hints}}", values.hints),
        (INSTRUCTIONS, values.language_instructions),
    ];
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        filled.push_str(&rest[..start]);
        rest = &rest[start..];
        match named.iter().find(|(name, _)| rest.starts_with(name)) {
            Some((name, value)) => {
                filled.push_str(value);
                rest = &rest[name.len()..];
            }
            // One brace at a time: a placeholder may start at the next.
            None => {
                filled.push('{');
                rest = &rest[1..];
            }
        }
    }
    filled += rest;
    if !values.language_instructions.is_empty() && !template.contains(INSTRUCTIONS) {
        filled.push_str("\n\n");
        filled.push_str(values.language_instructions);
    }
    filled
}

/// The shape of the reply that makes a card.
pub fn card_schema() -> Value {
    let text = |description: &str| json!({"type": "string", "description": description});
    let flag = |description: &str| json!({"type": "boolean", "description": description});
    // A model writes the fields in this order: what it understood comes before
    // the card it makes of it.
    json!({
        "type": "object",
        "properties": {
            "understood_word": text("The wanted word as you understood it, spelling corrected"),
            "from_sentence": flag("Whether the example sentence is the learner's own"),
            "problem": flag("True if the wanted word cannot be worked out; leave the texts empty"),
            "word": text("The Word of the card"),
            "translation": text("The Translation of the card"),
            "explanation": text("The Explanation of the card"),
        },
        "required": [
            "understood_word", "from_sentence", "problem",
            "word", "translation", "explanation",
        ],
        "additionalProperties": false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Error;

    const NAMES: [&str; 11] = [
        "learning_language",
        "starting_language",
        "level",
        "focus",
        "detail",
        "note",
        "input",
        "target",
        "current_card",
        "hints",
        "language_instructions",
    ];

    fn every_name() -> String {
        NAMES.map(|name| format!("{{{{{name}}}}}")).join("|")
    }

    #[test]
    fn every_placeholder_is_replaced() {
        let values = Values {
            learning_language: "1",
            starting_language: "2",
            level: "3",
            focus: "4",
            detail: "5",
            note: "6",
            input: "7",
            target: "8",
            current_card: "9",
            hints: "10",
            language_instructions: "11",
        };
        let template = format!("{}, again {{{{input}}}}", every_name());

        assert_eq!(fill(&template, &values), "1|2|3|4|5|6|7|8|9|10|11, again 7");
    }

    #[test]
    fn a_prompt_without_their_place_gets_the_instructions_at_its_end() {
        let values = Values {
            language_instructions: "Give the aorist.",
            ..Values::default()
        };

        assert_eq!(fill("A card.", &values), "A card.\n\nGive the aorist.");
    }

    #[test]
    fn a_placeholder_in_a_value_is_left_as_typed() {
        let values = Values {
            input: "{{note}} and {{input}}",
            note: "secret",
            ..Values::default()
        };

        assert_eq!(
            fill("{{input}}; {{note}}", &values),
            "{{note}} and {{input}}; secret"
        );
    }

    #[test]
    fn an_empty_value_leaves_nothing_behind() {
        assert_eq!(fill(&every_name(), &Values::default()), "||||||||||");
    }

    #[test]
    fn braces_that_are_no_placeholder_stay() {
        let values = Values {
            input: "ev",
            ..Values::default()
        };

        assert_eq!(
            fill("{{other}} {input} {{{input}}} {{input {{", &values),
            "{{other}} {input} {ev} {{input {{"
        );
    }

    #[sqlx::test]
    async fn the_first_prompt_uses_every_placeholder_and_no_other(pool: PgPool) {
        let first = current(&pool).await.unwrap();
        for name in NAMES {
            assert!(first.contains(&format!("{{{{{name}}}}}")), "{name}");
        }
        assert!(!fill(&first, &Values::default()).contains("{{"));
    }

    #[test]
    fn the_reply_of_a_card_has_every_field_and_no_other() {
        let schema = card_schema();
        let properties = schema["properties"].as_object().unwrap();
        let names: Vec<&str> = properties.keys().map(String::as_str).collect();

        assert_eq!(
            names,
            [
                "understood_word",
                "from_sentence",
                "problem",
                "word",
                "translation",
                "explanation"
            ]
        );
        // What OpenAI asks of a schema it is to hold to.
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["required"].as_array().unwrap().len(), names.len());
    }

    #[sqlx::test]
    async fn the_latest_upload_wins(pool: PgPool) {
        assert!(!current(&pool).await.unwrap().is_empty());

        upload(&pool, b"first {{input}}").await.unwrap();
        assert_eq!(current(&pool).await.unwrap(), "first {{input}}");

        upload(&pool, "zweite \u{fc}\r\n\tZeile\n".as_bytes())
            .await
            .unwrap();
        assert_eq!(current(&pool).await.unwrap(), "zweite \u{fc}\r\n\tZeile\n");
    }

    #[sqlx::test]
    async fn a_file_that_is_no_prompt_is_refused(pool: PgPool) {
        let too_long = vec![b'a'; MAX_BYTES + 1];
        let files: [&[u8]; 8] = [
            b"",
            b" \n\t ",
            b"\xff\xfe",
            b"a\0b",
            b"a\x07b",
            b"a\x1bb",
            b"a\x7fb",
            &too_long,
        ];

        let before = current(&pool).await.unwrap();
        for file in files {
            let result = upload(&pool, file).await;
            assert!(matches!(result, Err(Error::BadPromptFile)), "{result:?}");
        }
        assert_eq!(current(&pool).await.unwrap(), before);

        upload(&pool, &too_long[1..]).await.unwrap();
    }
}
