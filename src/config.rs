use std::path::PathBuf;

/// Server settings, read from the environment.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub bind: String,
    pub cookie_secure: bool,
    pub app_dir: PathBuf,
}

impl Config {
    /// Panics if `DATABASE_URL` is not set: the server cannot start without it.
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
    }

    #[test]
    fn every_setting_can_be_changed() {
        let config = config(&[
            ("DATABASE_URL", "postgres://db"),
            ("BIND", "127.0.0.1:8080"),
            ("COOKIE_SECURE", "false"),
            ("APP_DIR", "/srv/app"),
        ]);
        assert_eq!(config.bind, "127.0.0.1:8080");
        assert!(!config.cookie_secure);
        assert_eq!(config.app_dir, PathBuf::from("/srv/app"));
    }
}
