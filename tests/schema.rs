use sqlx::PgPool;

// Ids travel as text, so these tests need no UUID type.
async fn user(pool: &PgPool, username: &str) -> String {
    sqlx::query_scalar(
        "insert into users (username, password_hash) values ($1, 'x') returning id::text",
    )
    .bind(username)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn deck(
    pool: &PgPool,
    user_id: &str,
    parent_id: Option<&str>,
    name: &str,
) -> sqlx::Result<String> {
    sqlx::query_scalar(
        "insert into decks (user_id, parent_id, name)
         values ($1::uuid, $2::uuid, $3) returning id::text",
    )
    .bind(user_id)
    .bind(parent_id)
    .bind(name)
    .fetch_one(pool)
    .await
}

fn is_unique_violation(result: sqlx::Result<String>) -> bool {
    matches!(result, Err(sqlx::Error::Database(error)) if error.is_unique_violation())
}

#[sqlx::test]
async fn sibling_decks_cannot_share_a_name(pool: PgPool) {
    let ada = user(&pool, "ada").await;
    let top = deck(&pool, &ada, None, "Turkish").await.unwrap();
    assert!(is_unique_violation(
        deck(&pool, &ada, None, "turkish").await
    ));

    deck(&pool, &ada, Some(&top), "Verbs").await.unwrap();
    assert!(is_unique_violation(
        deck(&pool, &ada, Some(&top), "verbs").await
    ));
}

#[sqlx::test]
async fn a_deck_name_can_be_reused_elsewhere(pool: PgPool) {
    let ada = user(&pool, "ada").await;
    let top = deck(&pool, &ada, None, "Turkish").await.unwrap();

    // Under another parent.
    deck(&pool, &ada, Some(&top), "Turkish").await.unwrap();

    // For another user.
    let bob = user(&pool, "bob").await;
    deck(&pool, &bob, None, "Turkish").await.unwrap();

    // After the first is deleted.
    sqlx::query("update decks set deleted_at = now() where id = $1::uuid")
        .bind(&top)
        .execute(&pool)
        .await
        .unwrap();
    deck(&pool, &ada, None, "Turkish").await.unwrap();
}

#[sqlx::test]
async fn languages_are_seeded(pool: PgPool) {
    let count: i64 = sqlx::query_scalar("select count(*) from languages")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(count >= 183, "only {count} languages");

    let turkish: String =
        sqlx::query_scalar("select english_name from languages where code = 'tr'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(turkish, "Turkish");
}

#[sqlx::test]
async fn the_language_note_type_has_two_layouts(pool: PgPool) {
    let count: i64 = sqlx::query_scalar(
        "select count(*) from card_layouts l
         join note_types t on t.id = l.note_type_id
         where t.name = 'Language'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 2);
}

#[sqlx::test]
async fn the_default_monthly_limit_is_one_dollar(pool: PgPool) {
    let limit: i64 = sqlx::query_scalar("select default_monthly_limit_micros from app_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(limit, 1_000_000);
}
