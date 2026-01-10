use std::collections::HashMap;

use crate::error::{ExecutionError, ValidationError};
use crate::types::*;

use super::ledger::{AccountInfo, Ledger, Lot};

pub struct DirectiveExecutor<'a> {
    ledger: &'a mut Ledger,
}

impl<'a> DirectiveExecutor<'a> {
    pub fn new(ledger: &'a mut Ledger) -> Self {
        DirectiveExecutor { ledger }
    }

    pub fn execute(&mut self, directive: Directive) -> Result<(), ExecutionError> {
        match &directive {
            Directive::Transaction(_) => {
                if let Directive::Transaction(txn) = directive.clone() {
                    self.execute_transaction(txn)?;
                }
                self.ledger.directives.push(directive);
            }
            Directive::Open { .. } => {
                self.execute_open(&directive)?;
                self.ledger.directives.push(directive);
            }
            Directive::Close { .. } => {
                self.execute_close(&directive)?;
                self.ledger.directives.push(directive);
            }
            Directive::Balance { .. } => {
                self.execute_balance(&directive)?;
                self.ledger.directives.push(directive);
            }
            Directive::Pad { .. } => {
                self.execute_pad(&directive)?;
                self.ledger.directives.push(directive);
            }
            Directive::Price { .. } => {
                self.execute_price(&directive)?;
                self.ledger.directives.push(directive);
            }
            Directive::Option { key, value } => {
                self.ledger.options.insert(key.clone(), value.clone());
                self.ledger.directives.push(directive);
            }
            Directive::PushTag { tag } => {
                self.ledger.tag_stack.push(tag.clone());
                self.ledger.directives.push(directive);
            }
            Directive::PopTag { tag } => {
                if let Some(last_tag) = self.ledger.tag_stack.last() {
                    if last_tag == tag {
                        self.ledger.tag_stack.pop();
                    }
                }
                self.ledger.directives.push(directive);
            }
            _ => {
                // For other directives (note, document, commodity, event, query, custom, plugin),
                // just store them without special processing
                self.ledger.directives.push(directive);
            }
        }

        Ok(())
    }

    fn execute_transaction(&mut self, mut txn: Transaction) -> Result<(), ExecutionError> {
        // Add active tags from tag stack
        for tag in &self.ledger.tag_stack {
            txn.tags.insert(tag.clone());
        }

        // Validate all accounts are open
        for posting in &txn.postings {
            if !self.ledger.accounts.is_open(&posting.account, txn.date) {
                return Err(ExecutionError::Validation(
                    ValidationError::AccountNotOpen(posting.account.to_string()),
                ));
            }
        }

        // Infer missing amounts
        self.infer_missing_amounts(&mut txn.postings)?;

        // Validate transaction balance
        self.validate_transaction_balance(&txn.postings)?;

        // Update balances and inventory
        for posting in &txn.postings {
            if let Some(ref amount) = posting.amount {
                // Update account balance
                let balance = self
                    .ledger
                    .balances
                    .entry(posting.account.clone())
                    .or_insert_with(Balance::new);
                balance.add(amount);

                // Handle cost basis tracking
                if let Some(ref cost_spec) = posting.cost {
                    self.update_inventory(&posting.account, amount, cost_spec, txn.date)?;
                }
            }
        }

        Ok(())
    }

    fn execute_open(&mut self, directive: &Directive) -> Result<(), ExecutionError> {
        if let Directive::Open {
            date,
            account,
            currencies,
            booking_method,
            ..
        } = directive
        {
            let info = AccountInfo {
                account: account.clone(),
                opened_on: *date,
                closed_on: None,
                currencies: currencies.clone(),
                booking_method: booking_method.unwrap_or(BookingMethod::Strict),
            };
            self.ledger.accounts.open_account(info)?;
        }
        Ok(())
    }

    fn execute_close(&mut self, directive: &Directive) -> Result<(), ExecutionError> {
        if let Directive::Close { date, account, .. } = directive {
            self.ledger.accounts.close_account(account, *date)?;
        }
        Ok(())
    }

    fn execute_balance(&mut self, directive: &Directive) -> Result<(), ExecutionError> {
        if let Directive::Balance {
            date,
            account,
            amount,
            tolerance,
            ..
        } = directive
        {
            let actual_balance = self.ledger.get_balance_at_date(account, *date);
            let expected_amount = amount;

            if let Some(actual_amount) = actual_balance.get(&expected_amount.currency) {
                let diff = (actual_amount - expected_amount.number).abs();

                let within_tolerance = if let Some(tol) = tolerance {
                    diff <= *tol
                } else {
                    diff.is_zero()
                };

                if !within_tolerance {
                    return Err(ExecutionError::BalanceAssertionFailed {
                        account: account.to_string(),
                        expected: expected_amount.clone(),
                        actual: Amount::new(*actual_amount, expected_amount.currency.clone()),
                    });
                }
            } else if !expected_amount.is_zero() {
                return Err(ExecutionError::BalanceAssertionFailed {
                    account: account.to_string(),
                    expected: expected_amount.clone(),
                    actual: Amount::zero(expected_amount.currency.clone()),
                });
            }
        }
        Ok(())
    }

    fn execute_pad(&mut self, directive: &Directive) -> Result<(), ExecutionError> {
        if let Directive::Pad {
            date,
            account,
            source_account,
            ..
        } = directive
        {
            let actual_balance = self.ledger.get_balance_at_date(account, *date);

            // For each currency in the balance, create a posting to zero it out
            for (currency, amount) in actual_balance.iter() {
                if !amount.is_zero() {
                    // Create a transaction to pad the account
                    let pad_amount = Amount::new(-amount, currency.clone());

                    let mut txn = Transaction::new(*date, TransactionFlag::Complete);
                    txn.narration = Some(format!(
                        "Padding {} from {}",
                        account, source_account
                    ));

                    txn.postings.push(Posting {
                        flag: None,
                        account: account.clone(),
                        amount: Some(pad_amount.clone()),
                        cost: None,
                        price: None,
                        metadata: HashMap::new(),
                    });

                    txn.postings.push(Posting {
                        flag: None,
                        account: source_account.clone(),
                        amount: Some(Amount::new(-pad_amount.number, pad_amount.currency)),
                        cost: None,
                        price: None,
                        metadata: HashMap::new(),
                    });

                    self.execute_transaction(txn)?;
                }
            }
        }
        Ok(())
    }

    fn execute_price(&mut self, directive: &Directive) -> Result<(), ExecutionError> {
        if let Directive::Price {
            date,
            currency,
            amount,
            ..
        } = directive
        {
            self.ledger
                .prices
                .insert((*date, currency.clone()), amount.clone());
        }
        Ok(())
    }

    fn infer_missing_amounts(&self, postings: &mut [Posting]) -> Result<(), ExecutionError> {
        let mut missing_idx = None;
        let mut count = 0;

        for (idx, posting) in postings.iter().enumerate() {
            if posting.amount.is_none() {
                if posting.cost.is_some() || posting.price.is_some() {
                    return Err(ExecutionError::CannotInferComplexPosting);
                }
                missing_idx = Some(idx);
                count += 1;
            }
        }

        if count > 1 {
            return Err(ExecutionError::TooManyInferredPostings);
        }

        if let Some(idx) = missing_idx {
            // Calculate the sum of all other postings
            let mut balance = Balance::new();
            for (i, posting) in postings.iter().enumerate() {
                if i != idx {
                    if let Some(ref amount) = posting.amount {
                        balance.add(amount);
                    }
                }
            }

            // The missing amount should make the balance zero
            // So we need the negative of the current balance
            if balance.len() == 1 {
                let (currency, amount) = balance.iter().next().unwrap();
                postings[idx].amount = Some(Amount::new(-amount, currency.clone()));
            } else if !balance.is_zero() {
                // If there are multiple currencies, we can't infer
                return Err(ExecutionError::TooManyInferredPostings);
            }
        }

        Ok(())
    }

    fn validate_transaction_balance(&self, postings: &[Posting]) -> Result<(), ExecutionError> {
        let mut balance = Balance::new();

        for posting in postings {
            if let Some(ref amount) = posting.amount {
                balance.add(amount);
            }
        }

        if !balance.is_zero() {
            return Err(ExecutionError::UnbalancedTransaction);
        }

        Ok(())
    }

    fn update_inventory(
        &mut self,
        account: &Account,
        amount: &Amount,
        cost_spec: &CostSpec,
        date: Date,
    ) -> Result<(), ExecutionError> {
        if amount.is_positive() {
            // Buying - add to inventory
            if let Some(ref cost_amount) = cost_spec.amount {
                let lot = Lot {
                    currency: amount.currency.clone(),
                    amount: amount.number,
                    cost: if cost_spec.total {
                        // Total cost - divide by quantity
                        Amount::new(
                            cost_amount.number / amount.number,
                            cost_amount.currency.clone(),
                        )
                    } else {
                        // Per-unit cost
                        cost_amount.clone()
                    },
                    acquisition_date: cost_spec.date.unwrap_or(date),
                    label: cost_spec.label.clone(),
                };

                self.ledger
                    .inventory
                    .entry(account.clone())
                    .or_insert_with(Vec::new)
                    .push(lot);
            }
        } else {
            // Selling - remove from inventory
            // This would require implementing lot selection based on booking method
            // For now, we'll skip the detailed lot tracking for sales
        }

        Ok(())
    }
}
