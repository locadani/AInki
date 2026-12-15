use std::{
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};

use tokio::sync::Semaphore;

use super::{Error, Result, token};

const MIN_CHARS: usize = 8;

/// The rule for a password that is being chosen.
pub fn check_new(password: &str) -> Result<()> {
    if password.is_empty() {
        Err(Error::EmptyFields)
    } else if password.chars().count() < MIN_CHARS {
        Err(Error::PasswordTooShort)
    } else {
        Ok(())
    }
}

pub fn hash(password: &str) -> String {
    let salt = SaltString::encode_b64(&token::random()[..16]).expect("16 bytes make a salt");
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .expect("Argon2 accepts any password the server can receive")
        .to_string()
}

pub fn verify(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok()
    })
}

// Argon2 is slow on purpose, so requests run it off the async threads.

pub(super) async fn hash_in_background(password: String) -> Result<String> {
    in_background(move || hash(&password)).await
}

/// With no stored hash (an unknown user) the answer is `false`, after the same
/// work, so the time taken does not tell which usernames exist.
pub(super) async fn verify_in_background(password: String, stored: Option<String>) -> Result<bool> {
    static NOBODY: LazyLock<String> = LazyLock::new(|| hash("nobody"));
    in_background(move || match stored {
        Some(stored) => verify(&password, &stored),
        None => {
            verify(&password, &NOBODY);
            false
        }
    })
    .await
}

/// Each run takes about 19 MiB, so only about one per CPU runs at a time.
static PERMITS: LazyLock<Semaphore> = LazyLock::new(|| {
    let cpus = std::thread::available_parallelism().map_or(2, usize::from);
    Semaphore::new(cpus.max(2))
});

/// How long a request waits for its turn before it gives up.
const WAIT: Duration = Duration::from_secs(10);

static WORK_DONE: AtomicUsize = AtomicUsize::new(0);

/// How many times the hashing work has started, for tests.
pub fn work_done() -> usize {
    WORK_DONE.load(Ordering::SeqCst)
}

async fn in_background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    // Too busy is a failure like any other to the person asking.
    let permit = tokio::time::timeout(WAIT, PERMITS.acquire())
        .await
        .map_err(|_| Error::Internal("too many password checks at once".to_string()))?
        .map_err(|error| Error::Internal(error.to_string()))?;
    WORK_DONE.fetch_add(1, Ordering::SeqCst);
    let done = tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Error::Internal(error.to_string()));
    drop(permit);
    done
}
