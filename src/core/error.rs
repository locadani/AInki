use super::limits::LimitStatus;

/// Everything that can go wrong in `core`. The web layer turns each variant
/// into a status and a code; the app shows the matching message.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("wrong username or password")]
    WrongLogin,
    #[error("not logged in")]
    NotLoggedIn,
    #[error("account suspended")]
    Suspended,
    #[error("not found")]
    NotFound,
    #[error("username taken")]
    UsernameTaken,
    #[error("an email address cannot be a username")]
    UsernameIsEmail,
    #[error("deck name taken")]
    DeckNameTaken,
    #[error("changed elsewhere in the meantime")]
    Stale,
    #[error("empty fields")]
    EmptyFields,
    #[error("password too short")]
    PasswordTooShort,
    #[error("wrong current password")]
    WrongCurrentPassword,
    #[error("bad prompt file")]
    BadPromptFile,
    #[error("nothing heard")]
    NothingHeard,
    /// Input the app already prevents, so there is no message of its own.
    #[error("refused input")]
    Invalid,
    #[error("a day already past")]
    PastDay,
    #[error("dead link")]
    DeadLink,
    #[error("problem with the word")]
    WordProblem { heard: String },
    #[error("no answer from the AI")]
    AiSilent,
    #[error("AI spending limit reached")]
    AiLimit(LimitStatus),
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("internal error: {0}")]
    Internal(String),
}

pub type Result<T> = std::result::Result<T, Error>;
