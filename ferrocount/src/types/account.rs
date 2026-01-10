use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Account {
    pub components: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccountType {
    Assets,
    Liabilities,
    Equity,
    Income,
    Revenue,
    Expenses,
    Dividends,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BookingMethod {
    Strict,
    None,
    Average,
    Fifo,
    Lifo,
}

impl Account {
    pub fn new(components: Vec<String>) -> Self {
        Account { components }
    }

    pub fn account_type(&self) -> Option<AccountType> {
        if self.components.is_empty() {
            return None;
        }

        match self.components[0].as_str() {
            "Assets" => Some(AccountType::Assets),
            "Liabilities" => Some(AccountType::Liabilities),
            "Equity" => Some(AccountType::Equity),
            "Income" => Some(AccountType::Income),
            "Revenue" => Some(AccountType::Revenue),
            "Expenses" => Some(AccountType::Expenses),
            "Dividends" => Some(AccountType::Dividends),
            _ => None,
        }
    }

    pub fn parent(&self) -> Option<Account> {
        if self.components.len() <= 1 {
            return None;
        }

        Some(Account {
            components: self.components[..self.components.len() - 1].to_vec(),
        })
    }

    pub fn is_ancestor_of(&self, other: &Account) -> bool {
        if self.components.len() >= other.components.len() {
            return false;
        }

        self.components
            .iter()
            .zip(other.components.iter())
            .all(|(a, b)| a == b)
    }
}

impl fmt::Display for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.components.join(":"))
    }
}

impl fmt::Display for AccountType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AccountType::Assets => write!(f, "Assets"),
            AccountType::Liabilities => write!(f, "Liabilities"),
            AccountType::Equity => write!(f, "Equity"),
            AccountType::Income => write!(f, "Income"),
            AccountType::Revenue => write!(f, "Revenue"),
            AccountType::Expenses => write!(f, "Expenses"),
            AccountType::Dividends => write!(f, "Dividends"),
        }
    }
}

impl fmt::Display for BookingMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BookingMethod::Strict => write!(f, "STRICT"),
            BookingMethod::None => write!(f, "NONE"),
            BookingMethod::Average => write!(f, "AVERAGE"),
            BookingMethod::Fifo => write!(f, "FIFO"),
            BookingMethod::Lifo => write!(f, "LIFO"),
        }
    }
}
