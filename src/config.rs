use std::path::PathBuf;

use crate::core::ai::OpenAiSettings;

/// Server settings, read from the environment.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub bind: String,
    pub cookie_secure: bool,
    pub app_dir: PathBuf,
    pub ai_provider: AiProvider,
    pub prices_file: PathBuf,
    pub openai: OpenAiSettings,
}

/// Who answers the AI calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProvider {
    OpenAi,
    /// Made-up answers, for tests.
    Fake,
}

impl Config {
    /// Panics if `DATABASE_URL` is not set, or `AI_PROVIDER` is set to a name
    /// there is no provider for: the server cannot start like that.
    pub fn from_env() -> Config {
        Config::from_vars(|name| std::env::var(name).ok())
    }

    fn from_vars(var: impl Fn(&str) -> Option<String>) -> Config {
        Config {
            database_url: var("DATABASE_URL").expect("DATABASE_URL is not set"),
            bind: var("BIND").unwrap_or_else(|| "0.0.0.0:3500".to_string()),
            // Only an explicit "false" turns it off, so a typo stays safe.
            cookie_secure: var("COOKIE_SECURE").is_none_or(|value| value != "false"),
            app_dir: var("APP_DIR")
                .unwrap_or_else(|| "app/build".to_string())
                .into(),
            ai_provider: match var("AI_PROVIDER").as_deref() {
                None | Some("openai") => AiProvider::OpenAi,
                Some("fake") => AiProvider::Fake,
                Some(other) => panic!("AI_PROVIDER is openai or fake, not {other}"),
            },
            prices_file: var("PRICES_FILE")
                .unwrap_or_else(|| "config/prices.toml".to_string())
                .into(),
            openai: OpenAiSettings::from_vars(&var),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(vars: &[(&str, &str)]) -> Config {
        Config::from_vars(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn only_the_database_url_is_needed() {
        let config = config(&[("DATABASE_URL", "postgres://db")]);
        assert_eq!(config.database_url, "postgres://db");
        assert_eq!(config.bind, "0.0.0.0:3500");
        assert!(config.cookie_secure);
        assert_eq!(config.app_dir, PathBuf::from("app/build"));
        assert_eq!(config.ai_provider, AiProvider::OpenAi);
        assert_eq!(config.prices_file, PathBuf::from("config/prices.toml"));
        assert!(config.openai.api_key.is_none());
        assert!(config.openai.text_model.is_none());
        assert!(config.openai.speech_model.is_none());
    }

    #[test]
    fn every_setting_can_be_changed() {
        let config = config(&[
            ("DATABASE_URL", "postgres://db"),
            ("BIND", "127.0.0.1:8080"),
            ("COOKIE_SECURE", "false"),
            ("APP_DIR", "/srv/app"),
            ("AI_PROVIDER", "fake"),
            ("PRICES_FILE", "/srv/prices.toml"),
            ("OPENAI_API_KEY", "sk-test"),
            ("AI_TEXT_MODEL", "some-text"),
            ("AI_SPEECH_MODEL", "some-speech"),
        ]);
        assert!(config.openai.api_key.is_some());
        assert_eq!(config.openai.text_model.as_deref(), Some("some-text"));
        assert_eq!(config.openai.speech_model.as_deref(), Some("some-speech"));
        assert_eq!(config.bind, "127.0.0.1:8080");
        assert!(!config.cookie_secure);
        assert_eq!(config.app_dir, PathBuf::from("/srv/app"));
        assert_eq!(config.ai_provider, AiProvider::Fake);
        assert_eq!(config.prices_file, PathBuf::from("/srv/prices.toml"));
    }

    #[test]
    #[should_panic(expected = "AI_PROVIDER")]
    fn a_provider_there_is_none_of_stops_the_start() {
        config(&[("DATABASE_URL", "postgres://db"), ("AI_PROVIDER", "fkae")]);
    }
}
