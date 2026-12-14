//! What to study now: each deck's counts, the next card and its rating. A card
//! is its deck owner's; to everyone else, and once deleted, it does not exist.

use std::collections::HashMap;

use chrono::{DateTime, Days, TimeDelta, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    Error, Result, decks,
    scheduler::{self, Params, Rating, Schedule, State},
    time::DayClock,
    users,
};

/// A learning card due within this is shown when nothing else is left.
const LEARN_AHEAD: TimeDelta = TimeDelta::minutes(20);
const SECONDS_PER_DAY: i64 = 24 * 60 * 60;
const DAYS_PER_YEAR: i64 = 365;

/// What a deck has to study today, with everything inside it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub new: i64,
    pub learn: i64,
    pub due: i64,
}

/// A card to study.
#[derive(Debug, Serialize)]
pub struct StudyCard {
    pub card_id: Uuid,
    pub front: Vec<String>,
    pub back: Vec<String>,
    /// Seconds until the card comes back, for Again, Hard, Good and Easy.
    pub previews: [i64; 4],
    /// The card's last review. A rating sends it back, so that a card is not
    /// rated twice.
    pub seen: Option<DateTime<Utc>>,
}

/// Each deck's counts, as if it were the one opened: the limits of the decks
/// inside it apply, those of the decks above it do not.
pub async fn counts(
    pool: &PgPool,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<HashMap<Uuid, Counts>> {
    let clock = clock(pool, user_id).await?;
    Ok(allocate(&tallies(pool, user_id, &clock, now).await?))
}

/// The card to show now, from the deck or a deck inside it: a learning card
/// that is due; else a new or a review card; else a learning card that is
/// nearly due.
pub async fn next_card(
    pool: &PgPool,
    user_id: Uuid,
    deck_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<StudyCard>> {
    // Only the user's decks: anyone else's is not found.
    let subtree = decks::subtree(pool, user_id, deck_id).await?;
    let clock = clock(pool, user_id).await?;

    let mut card = first(pool, user_id, &subtree, Queue::Learning, now).await?;
    if card.is_none() {
        let tallies = tallies(pool, user_id, &clock, now).await?;
        let allocated = allocate(&tallies);
        let left = allocated.get(&deck_id).copied().unwrap_or_default();
        if left.new + left.due > 0 {
            let draw = getrandom::u64().map_err(|error| Error::Internal(error.to_string()))?;
            card = if picks_new(left, draw) {
                let open = open_decks(deck_id, &tallies, &allocated, |counts| counts.new);
                first(pool, user_id, &open, Queue::New, now).await?
            } else {
                let open = open_decks(deck_id, &tallies, &allocated, |counts| counts.due);
                let until = next_day_start(&clock, now);
                first(pool, user_id, &open, Queue::Review, until).await?
            };
        }
    }
    if card.is_none() {
        card = first(pool, user_id, &subtree, Queue::Learning, now + LEARN_AHEAD).await?;
    }

    card.map(|row| {
        let schedule = row.scheduling.schedule()?;
        let params = row.scheduling.params();
        let previews = [Rating::Again, Rating::Hard, Rating::Good, Rating::Easy].map(|rating| {
            wait(
                &scheduler::next(&schedule, rating, now, &params, &clock),
                now,
                &clock,
            )
        });
        Ok(StudyCard {
            card_id: row.id,
            front: row.front,
            back: row.back,
            previews,
            seen: schedule.last_review,
        })
    })
    .transpose()
}

/// Stores the rating and the card's new schedule. `seen` is the card's last
/// review as the app got it: if it has changed, this card was rated meanwhile.
pub async fn rate(
    pool: &PgPool,
    user_id: Uuid,
    card_id: Uuid,
    rating: Rating,
    seen: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Result<()> {
    let clock = clock(pool, user_id).await?;
    let mut tx = pool.begin().await?;
    // The lock makes a second rating, or a delete, wait; whoever waited then
    // reads the card as it has become.
    let scheduling: Scheduling = sqlx::query_as(
        "select c.state, c.step, c.stability, c.difficulty, c.due_at, c.last_review_at,
             s.retention_percent, s.learning_steps, s.relearning_step, s.max_interval_years
         from cards c
         join notes n on n.id = c.note_id
         join decks d on d.id = n.deck_id
         join deck_settings s on s.deck_id = d.id
         where c.id = $2 and d.user_id = $1 and c.deleted_at is null
             and n.deleted_at is null and d.deleted_at is null
         for update of c",
    )
    .bind(user_id)
    .bind(card_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    let card = scheduling.schedule()?;
    if card.last_review != seen {
        return Err(Error::Stale);
    }

    let rated = scheduler::next(&card, rating, now, &scheduling.params(), &clock);
    sqlx::query(
        "update cards set state = $2, step = $3, stability = $4, difficulty = $5,
             due_at = $6, last_review_at = $7
         where id = $1",
    )
    .bind(card_id)
    .bind(state_name(rated.state))
    .bind(rated.step as i32)
    .bind(rated.stability)
    .bind(rated.difficulty)
    .bind(rated.due)
    .bind(rated.last_review)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "insert into reviews (card_id, reviewed_at, rating, state_before)
         values ($1, $2, $3, $4)",
    )
    .bind(card_id)
    .bind(now)
    .bind(rating as i16)
    .bind(state_name(card.state))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// The study day of the user: their time zone and the hour they start it.
async fn clock(pool: &PgPool, user_id: Uuid) -> Result<DayClock> {
    let user = users::get(pool, user_id).await?;
    Ok(DayClock {
        // Only known zones are stored.
        zone: user.time_zone.parse().unwrap_or(chrono_tz::UTC),
        start_hour: user.day_start_hour as u32,
    })
}

/// The end of today's study day. Reviews due before it are today's.
fn next_day_start(clock: &DayClock, now: DateTime<Utc>) -> DateTime<Utc> {
    clock.start_of(clock.day_of(now) + Days::new(1))
}

/// One deck's own cards and limits, those of its subdecks left out.
#[derive(Debug, Clone, sqlx::FromRow)]
struct Tally {
    id: Uuid,
    parent_id: Option<Uuid>,
    new_per_day: i64,
    reviews_per_day: i64,
    /// Cards waiting, whatever the limits.
    new: i64,
    learn: i64,
    due: i64,
    /// Ratings given today to new cards and to review cards.
    new_studied: i64,
    reviews_studied: i64,
}

/// A tally for each of the user's decks.
async fn tallies(
    pool: &PgPool,
    user_id: Uuid,
    clock: &DayClock,
    now: DateTime<Utc>,
) -> Result<Vec<Tally>> {
    // What was studied today counts even if its card has been deleted since.
    let tallies = sqlx::query_as(
        "with waiting as (
             select n.deck_id,
                 count(*) filter (where c.state = 'new') as new,
                 count(*) filter (where c.state in ('learning', 'relearning')
                     and c.due_at < $3) as learn,
                 count(*) filter (where c.state = 'review' and c.due_at < $3) as due
             from cards c
             join notes n on n.id = c.note_id
             join decks d on d.id = n.deck_id
             where d.user_id = $1 and c.deleted_at is null and n.deleted_at is null
             group by n.deck_id
         ), studied as (
             select n.deck_id,
                 count(*) filter (where r.state_before = 'new') as new,
                 count(*) filter (where r.state_before = 'review') as reviews
             from reviews r
             join cards c on c.id = r.card_id
             join notes n on n.id = c.note_id
             join decks d on d.id = n.deck_id
             where d.user_id = $1 and r.reviewed_at >= $2
             group by n.deck_id
         )
         select d.id, d.parent_id,
             s.new_per_day::bigint, s.reviews_per_day::bigint,
             coalesce(w.new, 0) as new, coalesce(w.learn, 0) as learn,
             coalesce(w.due, 0) as due,
             coalesce(t.new, 0) as new_studied, coalesce(t.reviews, 0) as reviews_studied
         from decks d
         join deck_settings s on s.deck_id = d.id
         left join waiting w on w.deck_id = d.id
         left join studied t on t.deck_id = d.id
         where d.user_id = $1 and d.deleted_at is null",
    )
    .bind(user_id)
    .bind(clock.start_of(clock.day_of(now)))
    .bind(next_day_start(clock, now))
    .fetch_all(pool)
    .await?;
    Ok(tallies)
}

/// The decks directly inside each deck; those of `None` are the top decks.
fn children(tallies: &[Tally]) -> HashMap<Option<Uuid>, Vec<&Tally>> {
    let mut children: HashMap<_, Vec<_>> = HashMap::new();
    for tally in tallies {
        children.entry(tally.parent_id).or_default().push(tally);
    }
    children
}

/// Shares out the daily limits, from the deepest decks up: a deck offers what
/// it and its subdecks offer, up to what is left of its own limit after what
/// was studied anywhere inside it.
fn allocate(tallies: &[Tally]) -> HashMap<Uuid, Counts> {
    let children = children(tallies);
    let mut counts = HashMap::new();
    for top in children.get(&None).into_iter().flatten() {
        allocate_deck(top, &children, &mut counts);
    }
    counts
}

/// Fills in the counts of the deck and those inside it. Returns how many new
/// and review cards were studied today anywhere inside the deck.
fn allocate_deck(
    deck: &Tally,
    children: &HashMap<Option<Uuid>, Vec<&Tally>>,
    counts: &mut HashMap<Uuid, Counts>,
) -> (i64, i64) {
    let mut studied = (deck.new_studied, deck.reviews_studied);
    let mut offered = Counts {
        new: deck.new,
        learn: deck.learn,
        due: deck.due,
    };
    for child in children.get(&Some(deck.id)).into_iter().flatten() {
        let (new, reviews) = allocate_deck(child, children, counts);
        studied.0 += new;
        studied.1 += reviews;
        let below = counts[&child.id];
        offered.new += below.new;
        offered.learn += below.learn;
        offered.due += below.due;
    }
    // As in Anki, a new card studied today uses up the review limit too.
    let review_allowance = (deck.reviews_per_day - studied.0 - studied.1).max(0);
    let due = offered.due.min(review_allowance);
    // New cards also stop when the reviews use up the review limit.
    let new = offered
        .new
        .min((deck.new_per_day - studied.0).max(0))
        .min(review_allowance - due);
    let learn = offered.learn;
    counts.insert(deck.id, Counts { new, learn, due });
    studied
}

/// The decks under `opened`, itself included, that may still give a card: those
/// with something left, `of` their counts, in them and in every deck between.
fn open_decks(
    opened: Uuid,
    tallies: &[Tally],
    counts: &HashMap<Uuid, Counts>,
    of: impl Fn(&Counts) -> i64,
) -> Vec<Uuid> {
    let children = children(tallies);
    let left = |id: &Uuid| counts.get(id).is_some_and(|counts| of(counts) > 0);
    let mut open = Vec::new();
    let mut next = vec![opened];
    while let Some(id) = next.pop() {
        if left(&id) {
            open.push(id);
            next.extend(children.get(&Some(id)).into_iter().flatten().map(|c| c.id));
        }
    }
    open
}

/// Whether a new card rather than a review is next: each as likely as its share
/// of what is left. `draw` is a random number.
fn picks_new(counts: Counts, draw: u64) -> bool {
    let left = (counts.new + counts.due) as u64;
    left > 0 && draw % left < counts.new as u64
}

#[derive(Debug, Clone, Copy)]
enum Queue {
    Learning,
    New,
    Review,
}

/// What the scheduler needs of a card and of the settings of its own deck.
#[derive(Debug, sqlx::FromRow)]
struct Scheduling {
    state: String,
    step: i32,
    stability: Option<f32>,
    difficulty: Option<f32>,
    due_at: Option<DateTime<Utc>>,
    last_review_at: Option<DateTime<Utc>>,
    retention_percent: i32,
    learning_steps: Vec<i32>,
    relearning_step: i32,
    max_interval_years: i32,
}

impl Scheduling {
    fn schedule(&self) -> Result<Schedule> {
        Ok(Schedule {
            state: state_of(&self.state)?,
            step: self.step.max(0) as usize,
            stability: self.stability,
            difficulty: self.difficulty,
            due: self.due_at,
            last_review: self.last_review_at,
        })
    }

    /// The settings are kept in range when saved.
    fn params(&self) -> Params {
        Params {
            retention: self.retention_percent as f32 / 100.0,
            learning_steps: self
                .learning_steps
                .iter()
                .map(|&step| step as u32)
                .collect(),
            relearning_step: self.relearning_step as u32,
            max_interval_days: (i64::from(self.max_interval_years) * DAYS_PER_YEAR) as u32,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct CardRow {
    id: Uuid,
    front: Vec<String>,
    back: Vec<String>,
    #[sqlx(flatten)]
    scheduling: Scheduling,
}

/// The first card of a queue in these decks. Learning cards due by `until`,
/// review cards due before it, or new cards: the earliest due first. Among
/// cards due at once, and new ones, all Word to Translation cards go before the
/// reverse ones, so that a note's two do not follow each other, and then in the
/// order their notes were written.
async fn first(
    pool: &PgPool,
    user_id: Uuid,
    decks: &[Uuid],
    queue: Queue,
    until: DateTime<Utc>,
) -> Result<Option<CardRow>> {
    let queue = match queue {
        Queue::Learning => "learning",
        Queue::New => "new",
        Queue::Review => "review",
    };
    // The layout says which fields are on each side of the card.
    let card = sqlx::query_as(
        "select c.id, c.state, c.step, c.stability, c.difficulty, c.due_at, c.last_review_at,
             s.retention_percent, s.learning_steps, s.relearning_step, s.max_interval_years,
             array(select coalesce(n.fields->>f.name, '')
                   from unnest(l.front_fields) with ordinality as f(name, position)
                   order by f.position) as front,
             array(select coalesce(n.fields->>b.name, '')
                   from unnest(l.back_fields) with ordinality as b(name, position)
                   order by b.position) as back
         from cards c
         join notes n on n.id = c.note_id
         join decks d on d.id = n.deck_id
         join deck_settings s on s.deck_id = d.id
         join card_layouts l on l.id = c.layout_id
         where d.user_id = $1 and d.id = any($2) and c.deleted_at is null
             and n.deleted_at is null and d.deleted_at is null
             and case $3
                 when 'new' then c.state = 'new'
                 when 'review' then c.state = 'review' and c.due_at < $4
                 else c.state in ('learning', 'relearning') and c.due_at <= $4
             end
         order by c.due_at, l.position, n.created_at, n.id
         limit 1",
    )
    .bind(user_id)
    .bind(decks)
    .bind(queue)
    .bind(until)
    .fetch_optional(pool)
    .await?;
    Ok(card)
}

/// Seconds until the card comes back. A review comes back on a day, not at a
/// moment, so for one these are whole days.
fn wait(rated: &Schedule, now: DateTime<Utc>, clock: &DayClock) -> i64 {
    let due = rated.due.expect("a rated card is due some time");
    if rated.state == State::Review {
        (clock.day_of(due) - clock.day_of(now)).num_days() * SECONDS_PER_DAY
    } else {
        (due - now).num_seconds()
    }
}

/// The states as the database spells them.
const STATES: [(State, &str); 4] = [
    (State::New, "new"),
    (State::Learning, "learning"),
    (State::Review, "review"),
    (State::Relearning, "relearning"),
];

fn state_name(state: State) -> &'static str {
    STATES
        .iter()
        .find(|(known, _)| *known == state)
        .map(|(_, name)| *name)
        .expect("every state has a name")
}

fn state_of(name: &str) -> Result<State> {
    STATES
        .iter()
        .find(|(_, known)| *known == name)
        .map(|(state, _)| *state)
        .ok_or_else(|| Error::Internal(format!("unknown card state {name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    /// A deck with plenty of room and nothing in it.
    fn tally(n: u128, parent: Option<u128>) -> Tally {
        Tally {
            id: id(n),
            parent_id: parent.map(id),
            new_per_day: 100,
            reviews_per_day: 100,
            new: 0,
            learn: 0,
            due: 0,
            new_studied: 0,
            reviews_studied: 0,
        }
    }

    fn counts(new: i64, learn: i64, due: i64) -> Counts {
        Counts { new, learn, due }
    }

    #[test]
    fn a_parent_adds_up_what_its_subdecks_allow() {
        let tallies = [
            Tally {
                new_per_day: 5,
                new: 1,
                learn: 1,
                ..tally(1, None)
            },
            Tally {
                new_per_day: 3,
                new: 10,
                learn: 2,
                due: 4,
                ..tally(2, Some(1))
            },
            // Listed before its parent's other children make no difference.
            Tally {
                new: 10,
                reviews_per_day: 2,
                due: 7,
                ..tally(3, Some(2))
            },
        ];

        let allocated = allocate(&tallies);

        // The deepest deck: its two reviews leave no room for new cards.
        assert_eq!(allocated[&id(3)], counts(0, 0, 2));
        assert_eq!(allocated[&id(2)], counts(3, 2, 6));
        assert_eq!(allocated[&id(1)], counts(4, 3, 6));
    }

    #[test]
    fn what_was_studied_inside_a_deck_uses_up_its_limit() {
        let tallies = [
            Tally {
                new_per_day: 10,
                reviews_per_day: 20,
                new: 30,
                due: 30,
                ..tally(1, None)
            },
            Tally {
                new_studied: 4,
                reviews_studied: 15,
                ..tally(2, Some(1))
            },
        ];

        // 19 of the 20 reviews are used up, 4 of them by new cards.
        assert_eq!(allocate(&tallies)[&id(1)], counts(0, 0, 1));
        let more = Tally {
            reviews_per_day: 100,
            ..tallies[0].clone()
        };
        let allocated = allocate(&[more, tallies[1].clone()]);
        assert_eq!(allocated[&id(1)], counts(6, 0, 30));
    }

    #[test]
    fn a_limit_lowered_below_what_was_studied_leaves_nothing() {
        let deck = Tally {
            new_per_day: 1,
            reviews_per_day: 1,
            new: 5,
            due: 5,
            new_studied: 3,
            reviews_studied: 3,
            ..tally(1, None)
        };

        assert_eq!(allocate(&[deck])[&id(1)], counts(0, 0, 0));
    }

    #[test]
    fn cards_come_only_from_decks_open_all_the_way_up() {
        let tallies = [
            tally(1, None),
            tally(2, Some(1)),
            tally(3, Some(2)),
            tally(4, Some(1)),
            tally(5, None),
        ];
        let new = |n| (id(n), counts(1, 0, 0));
        let allocated = HashMap::from([new(1), (id(2), counts(0, 0, 1)), new(3), new(4), new(5)]);

        let mut open = open_decks(id(1), &tallies, &allocated, |c| c.new);
        open.sort();

        assert_eq!(open, [id(1), id(4)]);
    }

    #[test]
    fn new_cards_are_drawn_in_proportion_to_what_is_left() {
        let drawn = |counts: Counts| (0..100).filter(|&draw| picks_new(counts, draw)).count();

        assert_eq!(drawn(counts(1, 9, 3)), 25);
        assert_eq!(drawn(counts(4, 0, 0)), 100);
        assert_eq!(drawn(counts(0, 0, 4)), 0);
        assert_eq!(drawn(counts(0, 0, 0)), 0);
    }
}
