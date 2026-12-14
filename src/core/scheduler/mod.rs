//! When a card comes back after a rating: Anki's learning steps around the
//! memory model FSRS. No database and no clock: the caller says what `now` is.

use chrono::{DateTime, Days, NaiveDate, TimeDelta, Utc};
use fsrs::{FSRS, FSRS6_DEFAULT_PARAMETERS, ItemState, MemoryState};

use super::time::DayClock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    New,
    Learning,
    Review,
    Relearning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

/// What is remembered about one card.
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    pub state: State,
    /// The learning step the card is on.
    pub step: usize,
    pub stability: Option<f32>,
    pub difficulty: Option<f32>,
    pub due: Option<DateTime<Utc>>,
    pub last_review: Option<DateTime<Utc>>,
}

/// The study settings of a deck.
#[derive(Debug, Clone)]
pub struct Params {
    /// The wanted chance of recall when a card comes back, such as 0.9.
    pub retention: f32,
    /// Minutes.
    pub learning_steps: Vec<u32>,
    /// Minutes.
    pub relearning_step: u32,
    pub max_interval_days: u32,
}

/// The schedule of `card` after it was rated `rating` at `now`.
pub fn next(
    card: &Schedule,
    rating: Rating,
    now: DateTime<Utc>,
    p: &Params,
    clock: &DayClock,
) -> Schedule {
    let today = clock.day_of(now);
    let [again, hard, good, easy] = memory_after(card, today, p.retention, clock);
    let memory = match rating {
        Rating::Again => &again,
        Rating::Hard => &hard,
        Rating::Good => &good,
        Rating::Easy => &easy,
    }
    .memory;

    // Whole days, each at least a day after the one before.
    let whole = |interval: f32, least: u32| (interval.round() as u32).max(least);
    let next = match card.state {
        State::New | State::Learning => learning(card.step, rating, &p.learning_steps, || {
            let good = whole(good.interval, 1);
            match rating {
                Rating::Easy => whole(easy.interval, good.saturating_add(1)),
                _ => good,
            }
        }),
        State::Review => {
            let hard = whole(hard.interval, 1);
            let good = whole(good.interval, hard.saturating_add(1));
            match rating {
                Rating::Again => Next::relearn(p.relearning_step * 60),
                Rating::Hard => Next::Days(hard),
                Rating::Good => Next::Days(good),
                Rating::Easy => Next::Days(whole(easy.interval, good.saturating_add(1))),
            }
        }
        State::Relearning => {
            let good = whole(good.interval, 1);
            match rating {
                Rating::Again => Next::relearn(p.relearning_step * 60),
                Rating::Hard => Next::relearn(p.relearning_step * 90),
                Rating::Good => Next::Days(good),
                Rating::Easy => Next::Days(whole(easy.interval, good.saturating_add(1))),
            }
        }
    };

    let (state, step, due) = match next {
        Next::Step {
            state,
            step,
            seconds,
        } => (state, step, now + TimeDelta::seconds(seconds.into())),
        Next::Days(days) => {
            let days = Days::new(days.min(p.max_interval_days).into());
            (State::Review, 0, clock.start_of(today + days))
        }
    };
    Schedule {
        state,
        step,
        stability: Some(memory.stability),
        difficulty: Some(memory.difficulty),
        due: Some(due),
        last_review: Some(now),
    }
}

/// What FSRS says for each of the four ratings.
fn memory_after(
    card: &Schedule,
    today: NaiveDate,
    retention: f32,
    clock: &DayClock,
) -> [ItemState; 4] {
    let memory = card
        .stability
        .zip(card.difficulty)
        // FSRS refuses a memory that is not a number: the card has none then.
        .filter(|(stability, difficulty)| stability.is_finite() && difficulty.is_finite())
        .map(|(stability, difficulty)| MemoryState {
            stability,
            difficulty,
            // The second stability of FSRS-7; FSRS-6 has only the one.
            stability_fast: stability,
        });
    let days = card
        .last_review
        .map_or(0, |last| (today - clock.day_of(last)).num_days());
    // FSRS-6, as Anki schedules; the crate's own default is FSRS-7.
    let states = FSRS::new(&FSRS6_DEFAULT_PARAMETERS)
        .and_then(|fsrs| fsrs.next_states(memory, retention, days.try_into().unwrap_or(0)))
        .expect("FSRS takes its own parameters and the memory it made");
    [states.again, states.hard, states.good, states.easy]
}

/// Where a rating sends a card.
enum Next {
    /// Back in a moment, on a learning step.
    Step {
        state: State,
        step: usize,
        seconds: u32,
    },
    /// To review, this many study days from today.
    Days(u32),
}

impl Next {
    fn relearn(seconds: u32) -> Self {
        Next::Step {
            state: State::Relearning,
            step: 0,
            seconds,
        }
    }
}

/// A new or learning card on step `step`. `graduate` gives the days until its
/// first review.
fn learning(step: usize, rating: Rating, steps: &[u32], graduate: impl Fn() -> u32) -> Next {
    let seconds: Vec<u32> = steps.iter().map(|minutes| minutes * 60).collect();
    // The settings may have fewer steps than when the card got its step.
    let step = step.min(seconds.len().saturating_sub(1));
    let wait = |step, seconds| Next::Step {
        state: State::Learning,
        step,
        seconds,
    };
    let on_step = match rating {
        Rating::Again => seconds.first().map(|&first| wait(0, first)),
        Rating::Hard => match (step, seconds.as_slice()) {
            (0, [first, second, ..]) => Some(wait(0, (first + second) / 2)),
            (0, [only]) => Some(wait(0, only * 3 / 2)),
            _ => seconds.get(step).map(|&same| wait(step, same)),
        },
        Rating::Good => seconds.get(step + 1).map(|&later| wait(step + 1, later)),
        Rating::Easy => None,
    };
    on_step.unwrap_or_else(|| Next::Days(graduate()))
}

#[cfg(test)]
mod tests {
    use chrono_tz::Europe::Rome;

    use super::*;

    const RATINGS: [Rating; 4] = [Rating::Again, Rating::Hard, Rating::Good, Rating::Easy];

    fn clock() -> DayClock {
        DayClock {
            zone: Rome,
            start_hour: 4,
        }
    }

    fn params() -> Params {
        Params {
            retention: 0.90,
            learning_steps: vec![1, 10],
            relearning_step: 10,
            max_interval_days: 36500,
        }
    }

    fn now() -> DateTime<Utc> {
        "2026-12-14T10:00:00Z".parse().unwrap()
    }

    fn new_card() -> Schedule {
        Schedule {
            state: State::New,
            step: 0,
            stability: None,
            difficulty: None,
            due: None,
            last_review: None,
        }
    }

    /// A card in `state`, last rated `days` days ago.
    fn card(state: State, stability: f32, difficulty: f32, days: i64) -> Schedule {
        Schedule {
            state,
            step: 0,
            stability: Some(stability),
            difficulty: Some(difficulty),
            due: Some(now()),
            last_review: Some(now() - TimeDelta::days(days)),
        }
    }

    fn rate(card: &Schedule, rating: Rating) -> Schedule {
        next(card, rating, now(), &params(), &clock())
    }

    /// Seconds until the card comes back.
    fn wait(card: &Schedule) -> i64 {
        (card.due.unwrap() - now()).num_seconds()
    }

    /// Study days until the card comes back, at the start of that day.
    fn days(card: &Schedule) -> i64 {
        let due = card.due.unwrap();
        let day = clock().day_of(due);
        assert_eq!(clock().start_of(day), due, "not due at the start of a day");
        (day - clock().day_of(now())).num_days()
    }

    #[test]
    fn a_new_card_goes_through_the_learning_steps() {
        for (rating, seconds, step) in [
            (Rating::Again, 60, 0),
            (Rating::Hard, 330, 0),
            (Rating::Good, 600, 1),
        ] {
            let rated = rate(&new_card(), rating);
            assert_eq!(rated.state, State::Learning, "{rating:?}");
            assert_eq!((wait(&rated), rated.step), (seconds, step), "{rating:?}");
            assert!(rated.stability.is_some() && rated.difficulty.is_some());
            assert_eq!(rated.last_review, Some(now()));
        }
        let easy = rate(&new_card(), Rating::Easy);
        assert_eq!(easy.state, State::Review);
        assert!(days(&easy) >= 1);
    }

    #[test]
    fn a_later_step_is_repeated_by_hard_and_left_by_again() {
        let second = rate(&new_card(), Rating::Good);
        let hard = rate(&second, Rating::Hard);
        assert_eq!(
            (wait(&hard), hard.step, hard.state),
            (600, 1, State::Learning)
        );
        let again = rate(&second, Rating::Again);
        assert_eq!((wait(&again), again.step), (60, 0));
    }

    #[test]
    fn hard_on_an_only_step_waits_half_as_long_again() {
        let p = Params {
            learning_steps: vec![1],
            ..params()
        };
        let hard = next(&new_card(), Rating::Hard, now(), &p, &clock());
        assert_eq!(wait(&hard), 90);
        let good = next(&new_card(), Rating::Good, now(), &p, &clock());
        assert_eq!(good.state, State::Review);
    }

    #[test]
    fn a_step_that_the_settings_no_longer_have_counts_as_the_last() {
        let card = Schedule {
            step: 4,
            ..card(State::Learning, 2.0, 5.0, 0)
        };
        let hard = rate(&card, Rating::Hard);
        assert_eq!((wait(&hard), hard.step), (600, 1));
        assert_eq!(rate(&card, Rating::Good).state, State::Review);
    }

    #[test]
    fn good_on_the_last_step_graduates_sooner_than_easy() {
        let second = rate(&new_card(), Rating::Good);
        let good = rate(&second, Rating::Good);
        let easy = rate(&second, Rating::Easy);
        assert_eq!((good.state, good.step), (State::Review, 0));
        assert!(1 <= days(&good) && days(&good) < days(&easy));
    }

    #[test]
    fn easy_graduates_at_least_a_day_later_than_good() {
        // So little is remembered that the model gives both about no time.
        for state in [State::Learning, State::Relearning] {
            let card = Schedule {
                step: 1,
                ..card(state, 0.01, 10.0, 0)
            };
            let good = rate(&card, Rating::Good);
            let easy = rate(&card, Rating::Easy);
            assert_eq!((good.state, easy.state), (State::Review, State::Review));
            assert_eq!((days(&good), days(&easy)), (1, 2), "{state:?}");
        }
    }

    #[test]
    fn a_forgotten_review_card_is_relearned() {
        let card = card(State::Review, 10.0, 5.0, 10);
        let again = rate(&card, Rating::Again);
        assert_eq!((again.state, again.step), (State::Relearning, 0));
        assert_eq!(wait(&again), 600);
        assert!(again.stability.unwrap() < 10.0);
    }

    #[test]
    fn a_remembered_review_card_comes_back_later_the_easier_it_was() {
        // The second card is so weak that only the minimums keep them apart.
        for (stability, difficulty) in [(10.0, 5.0), (0.01, 10.0)] {
            let card = card(State::Review, stability, difficulty, 1);
            let [hard, good, easy] =
                [Rating::Hard, Rating::Good, Rating::Easy].map(|rating| rate(&card, rating));
            for rated in [&hard, &good, &easy] {
                assert_eq!(rated.state, State::Review);
            }
            let (hard, good, easy) = (days(&hard), days(&good), days(&easy));
            assert!(
                1 <= hard && hard < good && good < easy,
                "{hard} {good} {easy}"
            );
        }
    }

    #[test]
    fn a_relearning_card_returns_to_review() {
        let card = card(State::Relearning, 2.0, 7.0, 0);
        for (rating, seconds) in [(Rating::Again, 600), (Rating::Hard, 900)] {
            let rated = rate(&card, rating);
            assert_eq!((rated.state, rated.step), (State::Relearning, 0));
            assert_eq!(wait(&rated), seconds, "{rating:?}");
        }
        let good = rate(&card, Rating::Good);
        let easy = rate(&card, Rating::Easy);
        assert_eq!((good.state, easy.state), (State::Review, State::Review));
        assert!(1 <= days(&good) && days(&good) < days(&easy));
    }

    #[test]
    fn no_interval_is_longer_than_the_longest_allowed() {
        let p = Params {
            max_interval_days: 3,
            ..params()
        };
        let cards = [
            new_card(),
            card(State::Learning, 500.0, 2.0, 0),
            card(State::Review, 500.0, 2.0, 500),
            card(State::Relearning, 500.0, 2.0, 0),
        ];
        for card in &cards {
            for rating in RATINGS {
                let rated = next(card, rating, now(), &p, &clock());
                if rated.state == State::Review {
                    assert!(days(&rated) <= 3, "{:?} {rating:?}", card.state);
                }
            }
        }
    }

    #[test]
    fn a_memory_that_is_not_a_number_counts_as_none() {
        for (stability, difficulty) in [(f32::NAN, 5.0), (10.0, f32::INFINITY)] {
            let broken = card(State::Review, stability, difficulty, 1);
            let without = Schedule {
                stability: None,
                difficulty: None,
                ..broken.clone()
            };
            for rating in RATINGS {
                assert_eq!(rate(&broken, rating), rate(&without, rating));
            }
        }
    }

    #[test]
    fn a_day_has_passed_once_the_start_hour_has() {
        // 03:30 and 04:30 in Rome: two study days, an hour apart.
        let last: DateTime<Utc> = "2026-12-14T02:30:00Z".parse().unwrap();
        let card = Schedule {
            last_review: Some(last),
            ..card(State::Review, 10.0, 5.0, 0)
        };
        let stability = |hours| {
            let at = last + TimeDelta::minutes(hours);
            next(&card, Rating::Good, at, &params(), &clock()).stability
        };
        let same_day = stability(20);
        let next_day = stability(60);
        assert_ne!(same_day, next_day);
        // Later in that next day nothing differs.
        assert_eq!(next_day, stability(600));
    }
}
