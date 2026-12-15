//! A single test in its own binary, so the count of hashings is its own.

mod common;

use anki::core::{
    Error,
    links::{self, LinkKind, NewAccount},
    password,
};
use sqlx::PgPool;

fn account() -> NewAccount {
    NewAccount {
        username: "ann".to_string(),
        password: common::PASSWORD.to_string(),
        app_language: "en".to_string(),
        time_zone: "UTC".to_string(),
    }
}

#[sqlx::test]
async fn a_dead_link_costs_no_password_hashing(pool: PgPool) {
    let before = password::work_done();
    let accepted = links::accept_invite(&pool, "nonsense", account()).await;
    assert!(matches!(accepted, Err(Error::DeadLink)));
    let reset = links::use_reset(&pool, "nonsense", common::PASSWORD).await;
    assert!(matches!(reset, Err(Error::DeadLink)));

    // A reset token handed to the invitation, and an expired one.
    let expired = links::create(&pool, LinkKind::Invite, None, -1)
        .await
        .unwrap();
    let accepted = links::accept_invite(&pool, &expired, account()).await;
    assert!(matches!(accepted, Err(Error::DeadLink)));
    assert_eq!(password::work_done(), before);

    let live = links::create(&pool, LinkKind::Invite, None, 1)
        .await
        .unwrap();
    links::accept_invite(&pool, &live, account()).await.unwrap();
    assert_eq!(password::work_done(), before + 1);
}
