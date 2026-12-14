create table users (
    id uuid primary key default gen_random_uuid(),
    username text not null,
    password_hash text not null,
    is_admin boolean not null default false,
    suspended boolean not null default false,
    monthly_limit_micros bigint,
    app_language text not null default 'en',
    day_start_hour smallint not null default 4,
    time_zone text not null default 'UTC',
    last_seen_at timestamptz,
    created_at timestamptz not null default now()
);

create unique index users_username on users (lower(username));

-- Single-use links for invites and password resets.
create table links (
    token_hash bytea primary key,
    kind text not null check (kind in ('invite', 'reset')),
    user_id uuid references users,
    expires_at timestamptz not null,
    used_at timestamptz
);

create table sessions (
    token_hash bytea primary key,
    user_id uuid not null references users on delete cascade,
    expires_at timestamptz not null
);
