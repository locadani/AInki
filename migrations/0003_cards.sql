create table note_types (
    id uuid primary key default gen_random_uuid(),
    name text not null unique,
    field_names text[] not null
);

create table card_layouts (
    id uuid primary key default gen_random_uuid(),
    note_type_id uuid not null references note_types,
    position int not null,
    front_fields text[] not null,
    back_fields text[] not null,
    unique (note_type_id, position)
);

create table notes (
    id uuid primary key default gen_random_uuid(),
    deck_id uuid not null references decks,
    note_type_id uuid not null references note_types,
    fields jsonb not null,
    deleted_at timestamptz,
    created_at timestamptz not null default now()
);

create table cards (
    id uuid primary key default gen_random_uuid(),
    note_id uuid not null references notes,
    layout_id uuid not null references card_layouts,
    state text not null default 'new' check (state in ('new', 'learning', 'review', 'relearning')),
    step int not null default 0,
    due_at timestamptz,
    stability real,
    difficulty real,
    last_review_at timestamptz,
    deleted_at timestamptz,
    unique (note_id, layout_id)
);

create table reviews (
    id uuid primary key default gen_random_uuid(),
    card_id uuid not null references cards,
    reviewed_at timestamptz not null,
    rating smallint not null check (rating between 1 and 4),
    state_before text not null check (state_before in ('new', 'learning', 'review', 'relearning'))
);

with language_type as (
    insert into note_types (name, field_names)
    values ('Language', '{Word,Translation,Explanation}')
    returning id
)
insert into card_layouts (note_type_id, position, front_fields, back_fields)
select language_type.id, layout.position, layout.front_fields::text[], layout.back_fields::text[]
from language_type,
    (values
        (1, '{Word}', '{Translation,Explanation}'),
        (2, '{Translation}', '{Word,Explanation}')
    ) as layout (position, front_fields, back_fields);
