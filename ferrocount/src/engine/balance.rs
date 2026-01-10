use std::collections::HashMap;

use crate::types::{Account, AccountType, Balance, Date};

use super::Ledger;

#[derive(Debug, Clone, PartialEq)]
pub struct BalanceSheet {
    pub assets: Balance,
    pub liabilities: Balance,
    pub equity: Balance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IncomeStatement {
    pub income: Balance,
    pub expenses: Balance,
}

impl Ledger {
    pub fn balance_sheet(&self, date: Date) -> BalanceSheet {
        let mut assets = Balance::new();
        let mut liabilities = Balance::new();
        let mut equity = Balance::new();

        for (account, _) in self.accounts.iter() {
            let balance = self.get_balance_at_date(account, date);
            match account.account_type() {
                Some(AccountType::Assets) => {
                    assets = assets + balance;
                }
                Some(AccountType::Liabilities) => {
                    liabilities = liabilities + balance;
                }
                Some(AccountType::Equity) => {
                    equity = equity + balance;
                }
                _ => {}
            }
        }

        BalanceSheet {
            assets,
            liabilities,
            equity,
        }
    }

    pub fn income_statement(&self, start: Date, end: Date) -> IncomeStatement {
        let mut income = Balance::new();
        let mut expenses = Balance::new();

        for (account, _) in self.accounts.iter() {
            // Get balance at end and subtract balance at start
            let end_balance = self.get_balance_at_date(account, end);
            let start_balance = self.get_balance_at_date(account, start);
            let period_balance = end_balance - start_balance;

            match account.account_type() {
                Some(AccountType::Income) | Some(AccountType::Revenue) => {
                    income = income + period_balance;
                }
                Some(AccountType::Expenses) => {
                    expenses = expenses + period_balance;
                }
                _ => {}
            }
        }

        IncomeStatement { income, expenses }
    }

    pub fn trial_balance(&self, date: Date) -> HashMap<Account, Balance> {
        let mut result = HashMap::new();

        for (account, _) in self.accounts.iter() {
            let balance = self.get_balance_at_date(account, date);
            if !balance.is_zero() {
                result.insert(account.clone(), balance);
            }
        }

        result
    }
}
