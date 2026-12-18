# A name on each invitation

Approved by the owner on 2026-12-18. Follows from issue #9.

## Why

The admin cannot tell invitations apart, so does not know whom an "Extend"
touches. The person opening the link can also be greeted by name.

## Behaviour

- **Creating:** a "Name" field above "Link expires after". Required: 1 to 40
  characters after trimming spaces, without emojis.
- **List and "Extend" popup:** the name is the main line; status and date are
  below it.
- **Opening the link:** the title "Accept your invitation" becomes
  "Welcome, {name}", in the person's language. Anyone who has the link sees it.
- **Accepted:** the row keeps the name and shows "Accepted by {username}". The
  username field is not pre-filled.
- **Invitations made before this** have no name and look and open as before.

## Approaches

- **A column on the link (chosen).** Returned with the list and when the link
  is opened.
- **The name in the link's address.** No migration, but the list could not show
  it and anyone could change it.

## Not included

Email addresses, sending the link, editing a name, searching by name.

## Constraints

The migration is `0009`: `0008` is taken by the language instructions work.
