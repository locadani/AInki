//! The price list, which turns what a call used into money. Money is whole
//! micros of a dollar, and every rounding is up.

use std::{collections::HashMap, path::Path};

use serde::Deserialize;

use super::{ModelId, Usage};
use crate::core::{Error, Result};

/// The most a text model may answer with, in tokens.
pub const MAX_OUTPUT_TOKENS: u64 = 1_500;

const MILLION: u128 = 1_000_000;

#[derive(Debug)]
pub struct Prices(HashMap<(String, String), Price>);

/// In micros: of a million tokens, of a minute, of a call.
#[derive(Debug)]
struct Price {
    input: Option<u64>,
    output: Option<u64>,
    minute: Option<u64>,
    max_per_call: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    price: Vec<Entry>,
}

/// An entry as written, in dollars.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    provider: String,
    model: String,
    input_per_million: Option<f64>,
    output_per_million: Option<f64>,
    per_minute: Option<f64>,
    max_per_call: Option<f64>,
}

impl Prices {
    pub fn load(path: impl AsRef<Path>) -> Result<Prices> {
        let path = path.as_ref();
        let failed = |why: String| Error::Internal(format!("price list {}: {why}", path.display()));
        let text = std::fs::read_to_string(path).map_err(|error| failed(error.to_string()))?;
        Prices::parse(&text).map_err(|error| match error {
            Error::Internal(why) => failed(why),
            other => other,
        })
    }

    pub fn parse(text: &str) -> Result<Prices> {
        let file: File =
            toml::from_str(text).map_err(|error| Error::Internal(error.to_string()))?;
        let mut prices = HashMap::new();
        for entry in file.price {
            let price = Price {
                input: micros(entry.input_per_million)?,
                output: micros(entry.output_per_million)?,
                minute: micros(entry.per_minute)?,
                max_per_call: micros(entry.max_per_call)?,
            };
            let name = format!("{} {}", entry.provider, entry.model);
            if prices
                .insert((entry.provider, entry.model), price)
                .is_some()
            {
                return Err(Error::Internal(format!("two prices for {name}")));
            }
        }
        Ok(Prices(prices))
    }

    /// What a call cost; `None` if the list has no price for what it used.
    pub fn cost_micros(&self, model: &ModelId, usage: &Usage) -> Option<i64> {
        let price = self.price(model)?;
        match *usage {
            Usage::Tokens { input, output } => tokens(price, input, output),
            Usage::Seconds(seconds) => {
                if !seconds.is_finite() || seconds < 0.0 {
                    return None;
                }
                // In millionths of a second, so that noise adds no micro.
                let time = (seconds * 1e6).round() as u128;
                Some(whole(
                    time.saturating_mul(price.minute?.into())
                        .div_ceil(60 * MILLION),
                ))
            }
        }
    }

    /// The most a call can cost: its own figure where the model has one, which
    /// only a speech model may, else a token for each byte sent and the longest
    /// answer.
    pub fn max_cost_micros(&self, model: &ModelId, prompt_bytes: usize) -> Option<i64> {
        let price = self.price(model)?;
        match price.max_per_call {
            Some(most) => Some(whole(most.into())),
            None => tokens(price, prompt_bytes as u64, MAX_OUTPUT_TOKENS),
        }
    }

    pub(super) fn check_text(&self, model: &ModelId) -> Result<()> {
        if self
            .price(model)
            .is_some_and(|price| price.max_per_call.is_some())
        {
            return Err(Error::Internal(format!(
                "{} {} is a text model: it takes no max_per_call",
                model.provider, model.model
            )));
        }
        let complete = self
            .price(model)
            .is_some_and(|price| price.input.is_some() && price.output.is_some());
        checked(model, complete)
    }

    pub(super) fn check_speech(&self, model: &ModelId) -> Result<()> {
        let complete = self.price(model).is_some_and(|price| {
            let by_use = price.minute.is_some() || price.input.is_some() && price.output.is_some();
            by_use && price.max_per_call.is_some()
        });
        checked(model, complete)
    }

    fn price(&self, model: &ModelId) -> Option<&Price> {
        self.0.get(&(model.provider.clone(), model.model.clone()))
    }
}

fn checked(model: &ModelId, complete: bool) -> Result<()> {
    if complete {
        return Ok(());
    }
    Err(Error::Internal(format!(
        "the price list has no full price for {} {}",
        model.provider, model.model
    )))
}

/// Dollars as micros, a fraction of one rounded up.
fn micros(dollars: Option<f64>) -> Result<Option<u64>> {
    let Some(dollars) = dollars else {
        return Ok(None);
    };
    if !dollars.is_finite() || dollars < 0.0 {
        return Err(Error::Internal(format!("{dollars} is no price")));
    }
    // What is left over of a binary fraction is not a fraction of a micro.
    Ok(Some((dollars * 1e6 - 1e-6).ceil() as u64))
}

/// Tokens times dollars per million tokens is micros.
fn tokens(price: &Price, input: u64, output: u64) -> Option<i64> {
    let input = u128::from(input) * u128::from(price.input?);
    let output = u128::from(output) * u128::from(price.output?);
    Some(whole(input.saturating_add(output).div_ceil(MILLION)))
}

fn whole(micros: u128) -> i64 {
    i64::try_from(micros).unwrap_or(i64::MAX)
}
