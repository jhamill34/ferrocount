use std::collections::HashMap;
use std::fmt;
use std::ops::{Add, Sub};

use super::{Date, Number};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Currency(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amount {
    pub number: Number,
    pub currency: Currency,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostSpec {
    pub amount: Option<Amount>,
    pub date: Option<Date>,
    pub label: Option<String>,
    pub total: bool, // true for {{...}}, false for {...}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceAnnotation {
    pub amount: Amount,
    pub total: bool, // true for @@, false for @
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Balance {
    amounts: HashMap<Currency, Number>,
}

impl Currency {
    pub fn new(s: impl Into<String>) -> Self {
        Currency(s.into())
    }
}

impl Amount {
    pub fn new(number: Number, currency: Currency) -> Self {
        Amount { number, currency }
    }

    pub fn zero(currency: Currency) -> Self {
        Amount {
            number: Number::ZERO,
            currency,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.number.is_zero()
    }

    pub fn is_positive(&self) -> bool {
        self.number.is_sign_positive() && !self.number.is_zero()
    }

    pub fn is_negative(&self) -> bool {
        self.number.is_sign_negative()
    }

    pub fn abs(&self) -> Amount {
        Amount {
            number: self.number.abs(),
            currency: self.currency.clone(),
        }
    }
}

impl Balance {
    pub fn new() -> Self {
        Balance {
            amounts: HashMap::new(),
        }
    }

    pub fn add(&mut self, amount: &Amount) {
        let entry = self.amounts.entry(amount.currency.clone()).or_insert(Number::ZERO);
        *entry += amount.number;
    }

    pub fn subtract(&mut self, amount: &Amount) {
        let entry = self.amounts.entry(amount.currency.clone()).or_insert(Number::ZERO);
        *entry -= amount.number;
    }

    pub fn is_zero(&self) -> bool {
        self.amounts.values().all(|n| n.is_zero())
    }

    pub fn get(&self, currency: &Currency) -> Option<&Number> {
        self.amounts.get(currency)
    }

    pub fn currencies(&self) -> impl Iterator<Item = &Currency> {
        self.amounts.keys()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Currency, &Number)> {
        self.amounts.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.amounts.is_empty()
    }

    pub fn len(&self) -> usize {
        self.amounts.len()
    }
}

impl Add for Balance {
    type Output = Balance;

    fn add(mut self, other: Balance) -> Balance {
        for (currency, amount) in other.amounts {
            let entry = self.amounts.entry(currency).or_insert(Number::ZERO);
            *entry += amount;
        }
        self
    }
}

impl Sub for Balance {
    type Output = Balance;

    fn sub(mut self, other: Balance) -> Balance {
        for (currency, amount) in other.amounts {
            let entry = self.amounts.entry(currency).or_insert(Number::ZERO);
            *entry -= amount;
        }
        self
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.number, self.currency)
    }
}

impl fmt::Display for Balance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.amounts.is_empty() {
            write!(f, "0")?;
        } else {
            let mut first = true;
            for (currency, amount) in &self.amounts {
                if !first {
                    write!(f, ", ")?;
                }
                write!(f, "{} {}", amount, currency)?;
                first = false;
            }
        }
        Ok(())
    }
}
