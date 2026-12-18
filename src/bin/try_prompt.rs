//! The owner's tool to try a prompt on a list of words, with their own key.
//! It pays for each word; no limit applies and nothing is recorded.
//!
//! The words file has a word or a sentence on each line. To name the word
//! wanted from a sentence, put it after a tab.

use std::{error::Error, process::ExitCode};

use anki::core::{
    self,
    ai::{self, OpenAiSettings, Prices},
    languages::Language,
    prompts::{self, Values},
};
use serde::Deserialize;

const USAGE: &str =
    "usage: try_prompt <prompt-file> <words-file> --learning <code> --starting <code>";

#[derive(Debug, PartialEq)]
struct Args {
    prompt_file: String,
    words_file: String,
    learning: String,
    starting: String,
}

fn args(given: &[&str]) -> Option<Args> {
    let (mut files, mut learning, mut starting) = (Vec::new(), None, None);
    let mut given = given.iter();
    while let Some(&arg) = given.next() {
        match arg {
            "--learning" => learning = Some(given.next()?.to_string()),
            "--starting" => starting = Some(given.next()?.to_string()),
            _ => files.push(arg.to_string()),
        }
    }
    let [prompt_file, words_file] = <[String; 2]>::try_from(files).ok()?;
    Some(Args {
        prompt_file,
        words_file,
        learning: learning?,
        starting: starting?,
    })
}

/// The prompt of a file, refused when an upload of it would be.
fn template_of(path: &str, file: &[u8]) -> Result<String, String> {
    prompts::text_of(file).map(str::to_string).ok_or_else(|| {
        format!("{path}: an upload would refuse it (empty, too long, or not plain UTF-8 text)")
    })
}

/// Each request of the file: the input, and the word wanted from it if named.
fn requests(file: &str) -> Vec<(&str, &str)> {
    file.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split_once('\t').unwrap_or((line, "")))
        .map(|(input, target)| (input.trim(), target.trim()))
        .collect()
}

/// A reply in the shape of the card schema, as far as it is printed.
#[derive(Deserialize)]
struct Card {
    problem: bool,
    word: String,
    translation: String,
    explanation: String,
}

/// The reply as it is printed.
fn shown(reply: &str) -> String {
    match serde_json::from_str::<Card>(reply) {
        Ok(card) if card.problem => "Problem with the word.".to_string(),
        Ok(card) => format!(
            "Word: {}\nTranslation: {}\nExplanation:\n{}",
            card.word, card.translation, card.explanation
        ),
        Err(_) => "No card in the reply.".to_string(),
    }
}

fn dollars(micros: i64) -> String {
    format!("${}.{:06}", micros / 1_000_000, micros % 1_000_000)
}

/// The name the AI gets for a language.
fn name_of<'a>(languages: &'a [Language], code: &str) -> Result<&'a str, String> {
    languages
        .iter()
        .find(|language| language.code == code)
        .map(|language| language.english_name.as_str())
        .ok_or_else(|| format!("no language has the code {code}"))
}

#[tokio::main]
async fn main() -> ExitCode {
    // The server's settings: its .env file and environment.
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_writer(std::io::stderr)
        .init();

    let given: Vec<String> = std::env::args().skip(1).collect();
    let given: Vec<&str> = given.iter().map(String::as_str).collect();
    let Some(args) = args(&given) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: Args) -> Result<(), Box<dyn Error>> {
    let read = |path: &str| std::fs::read(path).map_err(|error| format!("{path}: {error}"));
    let template = template_of(&args.prompt_file, &read(&args.prompt_file)?)?;
    let words = String::from_utf8(read(&args.words_file)?)
        .map_err(|error| format!("{}: {error}", args.words_file))?;

    let var = |name: &str| std::env::var(name).ok();
    let settings = OpenAiSettings::from_vars(var);
    let prices_file = var("PRICES_FILE").unwrap_or_else(|| "config/prices.toml".to_string());
    let prices = Prices::load(prices_file)?;
    // The names of the languages are in the database.
    let database_url = var("DATABASE_URL").ok_or("DATABASE_URL is not set")?;
    let pool = core::db::connect(&database_url).await?;
    let languages = core::languages::list(&pool).await?;
    let learning_language = name_of(&languages, &args.learning)?;
    let starting_language = name_of(&languages, &args.starting)?;

    let language_instructions = prompts::instructions(&pool, &args.learning).await?;

    let schema = prompts::card_schema();
    let (mut total, mut unanswered) = (0, 0);
    for (input, target) in requests(&words) {
        let values = Values {
            learning_language,
            starting_language,
            // What a new deck is set to.
            level: "B1",
            detail: "normal",
            input,
            target,
            language_instructions: &language_instructions,
            ..Values::default()
        };
        let prompt = prompts::fill(&template, &values);
        let trial = ai::try_text(&settings, &prices, &prompt, &schema).await?;
        total += trial.cost_micros;
        println!("== {input}");
        match trial.reply {
            Ok(reply) => println!("{}\n", shown(&reply)),
            Err(error) => {
                unanswered += 1;
                println!("No card: {error}\n");
            }
        }
    }
    println!("Total cost: {}", dollars(total));
    if unanswered > 0 {
        println!("A call without an answer counts as the most it could cost.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_files_and_two_languages_are_asked_for() {
        let expected = Args {
            prompt_file: "p.txt".to_string(),
            words_file: "w.txt".to_string(),
            learning: "de".to_string(),
            starting: "it".to_string(),
        };
        let line = |line: &str| args(&line.split(' ').collect::<Vec<_>>());

        assert_eq!(
            line("p.txt w.txt --learning de --starting it"),
            Some(expected)
        );
        assert!(line("--starting it p.txt --learning de w.txt").is_some());
        assert_eq!(line("p.txt w.txt --learning de"), None);
        assert_eq!(line("p.txt --learning de --starting it"), None);
        assert_eq!(line("p.txt w.txt x --learning de --starting it"), None);
        assert_eq!(line("p.txt w.txt --learning de --starting"), None);
    }

    #[test]
    fn a_prompt_file_an_upload_would_refuse_is_refused() {
        let too_long = vec![b'a'; 65_537];
        for file in [
            b"".to_vec(),
            b" \n".to_vec(),
            b"\xff".to_vec(),
            b"a\0b".to_vec(),
            too_long,
        ] {
            let why = template_of("p.txt", &file).unwrap_err();
            assert!(why.contains("p.txt"), "{why}");
        }
        assert_eq!(
            template_of("p.txt", b"{{input}}\r\n\t"),
            Ok("{{input}}\r\n\t".to_string())
        );
    }

    #[test]
    fn each_line_is_a_request_with_its_word_after_a_tab() {
        let file = "Feierabend\r\n\n  \nIch mache Schluss.\tSchluss\n";

        assert_eq!(
            requests(file),
            [("Feierabend", ""), ("Ich mache Schluss.", "Schluss")]
        );
    }

    #[test]
    fn a_card_is_shown_by_its_three_fields() {
        let reply = r#"{"understood_word":"ev","from_sentence":false,"problem":false,
            "word":"ev","translation":"casa","explanation":"Ev büyük.\nLa casa è grande."}"#;

        assert_eq!(
            shown(reply),
            "Word: ev\nTranslation: casa\nExplanation:\nEv büyük.\nLa casa è grande."
        );
    }

    #[test]
    fn a_reply_without_a_card_is_said_so() {
        let problem = r#"{"understood_word":"","from_sentence":false,"problem":true,
            "word":"","translation":"","explanation":""}"#;

        assert_eq!(shown(problem), "Problem with the word.");
        assert_eq!(shown(""), "No card in the reply.");
    }

    #[test]
    fn a_cost_is_shown_in_dollars_to_the_micro() {
        assert_eq!(dollars(0), "$0.000000");
        assert_eq!(dollars(1_234_567), "$1.234567");
    }
}
