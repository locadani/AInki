-- The admin lists the invitations: when each was made and who accepted it.
alter table links
    add column created_at timestamptz not null default now(),
    add column accepted_by uuid references users on delete set null;
