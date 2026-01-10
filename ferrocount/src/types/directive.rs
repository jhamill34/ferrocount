use std::collections::{HashMap, HashSet};

use super::{Account, Amount, BookingMethod, Currency, Date, MetadataValue, Number, Transaction};

#[derive(Debug, Clone, PartialEq)]
pub enum Directive {
    Transaction(Transaction),
    Open {
        date: Date,
        account: Account,
        currencies: Vec<Currency>,
        booking_method: Option<BookingMethod>,
        metadata: HashMap<String, MetadataValue>,
    },
    Close {
        date: Date,
        account: Account,
        metadata: HashMap<String, MetadataValue>,
    },
    Balance {
        date: Date,
        account: Account,
        amount: Amount,
        tolerance: Option<Number>,
        metadata: HashMap<String, MetadataValue>,
    },
    Pad {
        date: Date,
        account: Account,
        source_account: Account,
        metadata: HashMap<String, MetadataValue>,
    },
    Note {
        date: Date,
        account: Account,
        comment: String,
        metadata: HashMap<String, MetadataValue>,
    },
    Document {
        date: Date,
        account: Account,
        filename: String,
        tags: HashSet<String>,
        links: HashSet<String>,
        metadata: HashMap<String, MetadataValue>,
    },
    Price {
        date: Date,
        currency: Currency,
        amount: Amount,
        metadata: HashMap<String, MetadataValue>,
    },
    Commodity {
        date: Date,
        currency: Currency,
        metadata: HashMap<String, MetadataValue>,
    },
    Event {
        date: Date,
        event_type: String,
        description: String,
        metadata: HashMap<String, MetadataValue>,
    },
    Query {
        date: Date,
        name: String,
        query_string: String,
        metadata: HashMap<String, MetadataValue>,
    },
    Custom {
        date: Date,
        custom_type: String,
        values: Vec<CustomValue>,
        metadata: HashMap<String, MetadataValue>,
    },
    Option {
        key: String,
        value: String,
    },
    Plugin {
        name: String,
        config: Option<String>,
    },
    Include {
        filename: String,
    },
    PushTag {
        tag: String,
    },
    PopTag {
        tag: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum CustomValue {
    Account(Account),
    String(String),
    Date(Date),
    Number(Number),
    Amount(Amount),
    Currency(Currency),
    Bool(bool),
}

impl Directive {
    pub fn date(&self) -> Option<Date> {
        match self {
            Directive::Transaction(txn) => Some(txn.date),
            Directive::Open { date, .. } => Some(*date),
            Directive::Close { date, .. } => Some(*date),
            Directive::Balance { date, .. } => Some(*date),
            Directive::Pad { date, .. } => Some(*date),
            Directive::Note { date, .. } => Some(*date),
            Directive::Document { date, .. } => Some(*date),
            Directive::Price { date, .. } => Some(*date),
            Directive::Commodity { date, .. } => Some(*date),
            Directive::Event { date, .. } => Some(*date),
            Directive::Query { date, .. } => Some(*date),
            Directive::Custom { date, .. } => Some(*date),
            Directive::Option { .. } => None,
            Directive::Plugin { .. } => None,
            Directive::Include { .. } => None,
            Directive::PushTag { .. } => None,
            Directive::PopTag { .. } => None,
        }
    }
}
