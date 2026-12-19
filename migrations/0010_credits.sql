-- Credits the admin gives a user by hand, and what each AI call took from them.
create table topups (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users,
    amount_micros bigint not null check (amount_micros > 0),
    added_at timestamptz not null,
    last_day date,
    note text not null default '',
    removed_at timestamptz
);

create index topups_user on topups (user_id);

create table credit_draws (
    cost_id uuid not null references ai_costs on delete cascade,
    topup_id uuid not null references topups,
    micros bigint not null check (micros > 0),
    primary key (cost_id, topup_id)
);

create index credit_draws_topup on credit_draws (topup_id);
