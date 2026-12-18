-- Whom an invitation is for. Older invitations and reset links have none.
alter table links add column name text;
