use super::{Account, Amount, Currency, Date, Number};

#[derive(Debug, Clone, PartialEq)]
pub enum MetadataValue {
    String(String),
    Account(Account),
    Currency(Currency),
    Date(Date),
    Tag(String),
    Number(Number),
    Amount(Amount),
    Bool(bool),
}
