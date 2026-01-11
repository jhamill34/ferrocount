use std::path::PathBuf;
use thiserror::Error;

use crate::types::{Amount, Currency};
use rust_decimal::Decimal;

#[derive(Error, Debug)]
pub enum ParseError {
    #[error("Tree-sitter parsing failed")]
    TreeSitterError,

    #[error("Invalid date format: {0}")]
    InvalidDate(String),

    #[error("Invalid number format: {0}")]
    InvalidNumber(String),

    #[error("Invalid account: {0}")]
    InvalidAccount(String),

    #[error("Node type mismatch: expected {expected}, got {actual}")]
    NodeTypeMismatch { expected: String, actual: String },

    #[error("Missing required field: {0}")]
    MissingField(String),

    #[error("Invalid node: {0}")]
    InvalidNode(String),
}

#[derive(Error, Debug)]
pub enum LoadError {
    #[error("File not found: {0}")]
    FileNotFound(PathBuf),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Parse error: {0}")]
    Parse(#[from] ParseError),

    #[error("Execution error: {0}")]
    Execution(#[from] ExecutionError),

    #[error("Circular include detected: {0}")]
    CircularInclude(PathBuf),
}

#[derive(Error, Debug)]
pub enum ValidationError {
    #[error("Account {0} is not open")]
    AccountNotOpen(String),

    #[error("Account {0} is already closed")]
    AccountClosed(String),

    #[error("Account {0} already exists")]
    DuplicateAccount(String),

    #[error("Currency {0} not allowed for account {1}")]
    InvalidCurrency(String, String),

    #[error("Cannot perform operation on account {0} after close date {1}")]
    AccountClosedAtDate(String, String),
}

#[derive(Error, Debug)]
pub enum ExecutionError {
    #[error("Validation error: {0}")]
    Validation(#[from] ValidationError),

    #[error("Transaction does not balance")]
    UnbalancedTransaction,

    #[error("Balance assertion failed for account {account}: expected {expected}, got {actual}")]
    BalanceAssertionFailed {
        account: String,
        expected: Amount,
        actual: Amount,
    },

    #[error("Too many postings without amounts (can only infer one)")]
    TooManyInferredPostings,

    #[error("Cannot infer amount for posting with cost or price annotation")]
    CannotInferComplexPosting,

    #[error("Pad directive requires exactly two accounts")]
    InvalidPadAccounts,

    #[error("Cannot pad account {0}: no balance to pad")]
    NoPadBalance(String),

    #[error("Missing price for currency {0}")]
    MissingPrice(Currency),

    #[error("Insufficient inventory for {account}: need {needed} {currency}, have {available}")]
    InsufficientInventory {
        account: String,
        currency: Currency,
        needed: Decimal,
        available: Decimal,
    },

    #[error("STRICT booking requires cost specification for {account}")]
    StrictRequiresCost { account: String },

    #[error("No matching lots found for {account} with specified cost {cost}")]
    NoMatchingLots { account: String, cost: Amount },

    #[error("Ambiguous lot selection for {account}: {count} lots match the specified criteria")]
    AmbiguousLots {
        account: String,
        count: usize,
    },
}
