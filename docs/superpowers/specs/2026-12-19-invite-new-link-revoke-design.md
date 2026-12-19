# New link and revoke for invitations

Approved by the owner on 2026-12-19.

## Why

Once the admin leaves the screen, a pending invitation's link cannot be seen
again, and an invitation cannot be withdrawn.

## Behaviour

- **Pending:** "New link", "Extend" and "Revoke". **Expired:** "Extend" and
  "Revoke". **Accepted:** no buttons.
- **New link:** after a confirmation, a new link for the same invitation, with
  the same name and expiry date, shown with its QR code at the top. The earlier
  link stops working.
- **Revoke:** after a confirmation, the invitation is deleted: its link stops
  working and it leaves the list.

## Approaches

- **A new link (chosen).** Only a digest of each link stays in the database.
  Works for invitations made before this.
- **The same link, stored encrypted.** The sent link would keep working, but
  needs a new secret key on the server, and older invitations have none.
