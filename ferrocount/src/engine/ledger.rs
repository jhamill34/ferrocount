use std::collections::HashMap;

use crate::error::{ExecutionError, ValidationError};
use crate::types::*;

use super::executor::DirectiveExecutor;

#[derive(Debug, Clone, PartialEq)]
pub struct AccountInfo {
    pub account: Account,
    pub opened_on: Date,
    pub closed_on: Option<Date>,
    pub currencies: Vec<Currency>,
    pub booking_method: BookingMethod,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lot {
    pub currency: Currency,
    pub amount: Number,
    pub cost: Amount,
    pub acquisition_date: Date,
    pub label: Option<String>,
}

/// Helper structure to track consumption of a specific lot
#[derive(Debug, Clone)]
pub(crate) struct LotConsumption {
    pub lot_index: usize,
    pub amount_consumed: Number,
    pub cost_basis: Amount,
}

/// Result of lot selection algorithm
#[derive(Debug, Clone)]
pub(crate) struct LotSelectionResult {
    pub consumptions: Vec<LotConsumption>,
    pub total_cost_basis: Amount,
}

pub struct AccountRegistry {
    accounts: HashMap<Account, AccountInfo>,
}

impl AccountRegistry {
    pub fn new() -> Self {
        AccountRegistry {
            accounts: HashMap::new(),
        }
    }

    pub fn open_account(&mut self, info: AccountInfo) -> Result<(), ValidationError> {
        if self.accounts.contains_key(&info.account) {
            return Err(ValidationError::DuplicateAccount(info.account.to_string()));
        }
        self.accounts.insert(info.account.clone(), info);
        Ok(())
    }

    pub fn close_account(&mut self, account: &Account, date: Date) -> Result<(), ValidationError> {
        let info = self
            .accounts
            .get_mut(account)
            .ok_or_else(|| ValidationError::AccountNotOpen(account.to_string()))?;

        if info.closed_on.is_some() {
            return Err(ValidationError::AccountClosed(account.to_string()));
        }

        info.closed_on = Some(date);
        Ok(())
    }

    pub fn is_open(&self, account: &Account, date: Date) -> bool {
        if let Some(info) = self.accounts.get(account) {
            info.opened_on <= date && info.closed_on.map_or(true, |closed| date < closed)
        } else {
            false
        }
    }

    pub fn get(&self, account: &Account) -> Option<&AccountInfo> {
        self.accounts.get(account)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Account, &AccountInfo)> {
        self.accounts.iter()
    }
}

pub struct Ledger {
    // Account registry
    pub(crate) accounts: AccountRegistry,

    // All processed directives in chronological order
    pub(crate) directives: Vec<Directive>,

    // Current balances for each account
    pub(crate) balances: HashMap<Account, Balance>,

    // Price database: (date, currency) -> price in another currency
    pub(crate) prices: HashMap<(Date, Currency), Amount>,

    // Cost basis tracking for inventory accounting
    pub(crate) inventory: HashMap<Account, Vec<Lot>>,

    // Options
    pub(crate) options: HashMap<String, String>,

    // Active tag stack
    pub(crate) tag_stack: Vec<String>,
}

impl Ledger {
    pub fn new() -> Self {
        Ledger {
            accounts: AccountRegistry::new(),
            directives: Vec::new(),
            balances: HashMap::new(),
            prices: HashMap::new(),
            inventory: HashMap::new(),
            options: HashMap::new(),
            tag_stack: Vec::new(),
        }
    }

    pub fn add_directive(&mut self, directive: Directive) -> Result<(), ExecutionError> {
        let mut executor = DirectiveExecutor::new(self);
        executor.execute(directive)
    }

    pub fn get_balance(&self, account: &Account) -> Balance {
        self.balances.get(account).cloned().unwrap_or_default()
    }

    pub fn get_balance_at_date(&self, account: &Account, target_date: Date) -> Balance {
        let mut balance = Balance::new();

        for directive in &self.directives {
            if let Some(date) = directive.date() {
                if date > target_date {
                    break;
                }
            }

            if let Directive::Transaction(txn) = directive {
                if txn.date > target_date {
                    break;
                }

                for posting in &txn.postings {
                    if &posting.account == account {
                        if let Some(ref amt) = posting.amount {
                            balance.add(amt);
                        }
                    }
                }
            }
        }

        balance
    }

    pub fn get_price(&self, currency: &Currency, date: Date) -> Option<&Amount> {
        self.prices.get(&(date, currency.clone()))
    }

    pub fn accounts(&self) -> impl Iterator<Item = &Account> {
        self.accounts.iter().map(|(acc, _)| acc)
    }

    pub fn transactions(&self) -> impl Iterator<Item = &Transaction> {
        self.directives.iter().filter_map(|d| {
            if let Directive::Transaction(txn) = d {
                Some(txn)
            } else {
                None
            }
        })
    }

    pub fn directives(&self) -> &[Directive] {
        &self.directives
    }

    pub fn options(&self) -> &HashMap<String, String> {
        &self.options
    }
}

impl Default for Ledger {
    fn default() -> Self {
        Self::new()
    }
}
