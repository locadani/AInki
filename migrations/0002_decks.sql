-- Filled by 0005_languages.sql.
create table languages (
    code text primary key,
    english_name text not null
);

create table decks (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users,
    parent_id uuid references decks,
    name text not null,
    deleted_at timestamptz,
    created_at timestamptz not null default now()
);

-- Sibling decks cannot share a name. Top decks have no parent, hence "nulls not distinct".
create unique index decks_sibling_name on decks (user_id, parent_id, lower(name))
    nulls not distinct
    where deleted_at is null;

create table deck_settings (
    deck_id uuid primary key references decks,
    new_per_day int not null default 20,
    reviews_per_day int not null default 200,
    retention_percent int not null default 90,
    learning_steps int[] not null default '{1,10}',
    relearning_step int not null default 10,
    max_interval_years int not null default 100,
    level text not null default 'B1',
    focus text not null default '',
    detail text not null default 'normal',
    ai_note text not null default ''
);

create table deck_languages (
    deck_id uuid primary key references decks,
    learning_code text not null references languages,
    starting_code text not null references languages
);
