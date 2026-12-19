# New link and revoke: plan

**Spec:** `docs/superpowers/specs/2026-12-19-invite-new-link-revoke-design.md`

**Goal:** the admin can replace a pending invitation's link or delete an open invitation.

**Constraints:** no migration; copy in en, de, it, tr; admin only; tests first.

**Review focus:** the replaced link no longer opens; an accepted invitation can be neither replaced nor revoked; an expired one gets no new link; revoking or replacing clears the old link shown on the screen.

## Task 1: server
- `admin::new_invite_link(pool, admin_id, id) -> Result<Invite>`: `POST /api/admin/invites/{id}/new-link`; pending only, else `NotFound`.
- `admin::revoke_invite(pool, admin_id, id) -> Result<()>`: `DELETE /api/admin/invites/{id}`; unaccepted only, else `NotFound`.
- `Invite` gains `id` (hex digest, as in the list).
- Tests in `tests/admin.rs`, including the non-admin check.

## Task 2: screen
- Buttons and two confirmation popups in `app/src/routes/admin/invite/+page.svelte`.
- Browser test in `app/e2e/admin.spec.ts`; README line.
