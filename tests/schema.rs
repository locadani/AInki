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
    let layouts: Vec<(i32, Vec<String>, Vec<String>)> = sqlx::query_as(
        "select l.position, l.front_fields, l.back_fields from card_layouts l
         join note_types t on t.id = l.note_type_id
         where t.name = 'Language'
         order by l.position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let names = |fields: &[&str]| fields.iter().map(|f| f.to_string()).collect::<Vec<_>>();
    assert_eq!(
        layouts,
        [
            (1, names(&["Word"]), names(&["Translation", "Explanation"])),
            (2, names(&["Translation"]), names(&["Word", "Explanation"])),
        ]
    );
}

#[sqlx::test]
async fn the_schema_refuses_incomplete_or_doubled_rows(pool: PgPool) {
    let ada = user(&pool, "ada").await;
    let refused = [
        "insert into links (token_hash, expires_at) values ('x', now())",
        "insert into ai_costs (user_id, provider, model) select id, 'p', 'm' from users",
        "insert into card_layouts (note_type_id, position, front_fields, back_fields)
         select id, 1, '{}', '{}' from note_types where name = 'Language'",
    ];
    for statement in refused {
        let result = sqlx::query(statement).execute(&pool).await;
        assert!(
            matches!(result, Err(sqlx::Error::Database(_))),
            "{statement}"
        );
    }

    // A review needs a card.
    let top = deck(&pool, &ada, None, "Turkish").await.unwrap();
    let card: String = sqlx::query_scalar(
        "with note as (
             insert into notes (deck_id, note_type_id, fields)
             select $1::uuid, id, '{}' from note_types where name = 'Language'
             returning id, note_type_id
         )
         insert into cards (note_id, layout_id)
         select note.id, l.id from note
         join card_layouts l on l.note_type_id = note.note_type_id and l.position = 1
         returning id::text",
    )
    .bind(&top)
    .fetch_one(&pool)
    .await
    .unwrap();

    let review = |rating: Option<i16>, state: &'static str| {
        sqlx::query(
            "insert into reviews (card_id, reviewed_at, rating, state_before)
             values ($1::uuid, now(), $2, $3)",
        )
        .bind(card.clone())
        .bind(rating)
        .bind(state)
        .execute(&pool)
    };
    review(Some(3), "new").await.unwrap();
    assert!(review(None, "new").await.is_err(), "no rating");
    assert!(review(Some(3), "buried").await.is_err(), "unknown state");
}

#[sqlx::test]
async fn the_default_monthly_limit_is_one_dollar(pool: PgPool) {
    let limit: i64 = sqlx::query_scalar("select default_monthly_limit_micros from app_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(limit, 1_000_000);
}
