create table ai_costs (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users,
    at timestamptz not null default now(),
    kind text not null check (kind in ('transcription', 'new_card', 'regeneration')),
    provider text not null,
    model text not null,
    deck_id uuid references decks,
    subject text not null default '',
    cost_micros bigint not null default 0
);

create index ai_costs_user_at on ai_costs (user_id, at);

create table prompts (
    id uuid primary key default gen_random_uuid(),
    uploaded_at timestamptz not null default now(),
    body text not null
);

create table feedback (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users,
    at timestamptz not null default now(),
    message text not null
);

-- One row only: the primary key can only be true.
create table app_settings (
    id boolean primary key default true check (id),
    default_monthly_limit_micros bigint not null
);

insert into app_settings (default_monthly_limit_micros) values (1000000);
