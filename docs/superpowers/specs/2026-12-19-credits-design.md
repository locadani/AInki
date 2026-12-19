# Top-up credits

Date: 2026-12-19. Status: approved by the owner on 2026-12-19.

## Intent

People will pay the owner to use the AI more. The owner takes the payment
outside the app and adds credits to that person's account by hand. This adds to
the product scope, which left payments for later; there is still no checkout.

## What it does

- The admin adds a top-up to a user: an amount in US dollars and, optionally, a
  last day of use and a note. Without a date it never expires.
- The note says why the credit was given, up to 500 characters. Only the admin
  sees it: on the top-up in the list and in the popup that removes it. It is not
  changed afterwards.
- The free allowance is used first, exactly as today (monthly limit, a
  twentieth of it per day). Credits pay only for what the allowance no longer
  covers.
- Credits have no daily or monthly limit.
- With several top-ups, the one that expires soonest is used first; those
  without a date come last.
- A top-up with a date can be used until the end of that day in the user's time
  zone (proposed). What is left then is lost.
- AI stops only when the allowance is used up and no credits are left. The
  popup the user sees then stays as it is.
- The admin can remove a top-up, which cancels what is left of it, for mistakes
  and refunds (proposed). What was already used stays recorded.

## User, account screen

Users see what is left of the free allowance, this month and today, and their
credit balance.

    Free this month      $0.80 of $1.00 left
    Free today           $0.05 of $0.05 left

    Credits                            $4.60
    [ Credit details ]

- The free lines are shown to everyone. What is left today is never more than
  what is left this month.
- The credits line shows only the total available now. It and its button are
  shown only to someone who has credits left (proposed).
- "Credit details" opens a popup with what is left of each active top-up and
  until when, soonest first:

      Until 31 Jan 2027    $2.00
      No expiry            $2.60
      Total                $4.60

## Admin, user page

    Free this month   $1.00 of $1.00
    Free today        $0.05 of $0.05
    Credits left      $4.60

    19 Dec 2026   $5.00   $4.60 left   no expiry     [Remove]

    [ Show old top-ups ]
    [ Add credits ]      asks: amount, last day and note (optional)

Only active top-ups are listed: not expired, not used up, not removed. The
others are hidden until "Show old top-ups" is tapped, and say which of the three
they are. That button appears only if there are any.

"Free this month" and "today" count only what the allowance paid for. The user
list keeps showing total cost, whoever paid for it.

## How it is kept

- A migration adds the top-ups (user, amount, added at, last day, removed at)
  and records what each AI call took from which top-up.
- The amount a call reserves before it starts is taken from the allowance
  first, then from credits. When the real cost is known, what was not needed
  goes back, to credits first.
- As today, a call may start if anything at all is left and may end up costing
  more; what neither credits nor allowance cover counts against the allowance.
- The new texts exist in all four app languages.

## Not included

A screen listing which calls used which credits, a column for a payment's
transaction number (later), Online payment, a price in euros, users seeing their past top-ups, and a cap
for the whole app.

## Approaches

1. **A history of top-ups (chosen).** Shows what was given, when, and what is
   left of it. Needed for expiry dates.
2. **One balance per user.** Less code, but no history, and it cannot expire
   parts of the balance.

Working the balance out from past costs alone was ruled out: changing the
default limit would change what past months appear to have taken from credits.
