use std::collections::HashMap;

use crate::error::{ExecutionError, ValidationError};
use crate::types::*;

use super::ledger::{AccountInfo, Ledger, Lot, LotConsumption, LotSelectionResult};
use rust_decimal::Decimal;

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
            // Calculate the sum of all other postings (using price/cost-converted values when available)
            let mut balance = Balance::new();
            for (i, posting) in postings.iter().enumerate() {
                if i != idx {
                    if let Some(ref amount) = posting.amount {
                        // Determine what value to use for balancing (same logic as validate_transaction_balance)
                        let balance_amount = if let Some(ref cost_spec) = posting.cost {
                            // Cost specification ({}) - use cost for balancing
                            if let Some(ref cost_amount) = cost_spec.amount {
                                if cost_spec.total {
                                    // Total cost {{}}
                                    cost_amount.clone()
                                } else {
                                    // Per-unit cost {}
                                    Amount::new(
                                        amount.number * cost_amount.number,
                                        cost_amount.currency.clone(),
                                    )
                                }
                            } else {
                                // Cost spec without amount - use original amount
                                amount.clone()
                            }
                        } else if let Some(ref price_spec) = posting.price {
                            // Price annotation (@) - use price for balancing
                            if price_spec.total {
                                // Total price (@@)
                                price_spec.amount.clone()
                            } else {
                                // Per-unit price (@)
                                Amount::new(
                                    amount.number * price_spec.amount.number,
                                    price_spec.amount.currency.clone(),
                                )
                            }
                        } else {
                            // No cost or price annotation, use the amount directly
                            amount.clone()
                        };

                        balance.add(&balance_amount);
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
                // Determine what value to use for balancing
                let balance_amount = if let Some(ref cost_spec) = posting.cost {
                    // Cost specification ({}) - use cost for balancing
                    if let Some(ref cost_amount) = cost_spec.amount {
                        if cost_spec.total {
                            // Total cost {{}}
                            cost_amount.clone()
                        } else {
                            // Per-unit cost {}
                            Amount::new(
                                amount.number * cost_amount.number,
                                cost_amount.currency.clone(),
                            )
                        }
                    } else {
                        // Cost spec without amount - use original amount
                        amount.clone()
                    }
                } else if let Some(ref price_spec) = posting.price {
                    // Price annotation (@) - use price for balancing
                    if price_spec.total {
                        // Total price (@@)
                        price_spec.amount.clone()
                    } else {
                        // Per-unit price (@)
                        Amount::new(
                            amount.number * price_spec.amount.number,
                            price_spec.amount.currency.clone(),
                        )
                    }
                } else {
                    // No cost or price annotation, use the amount directly
                    amount.clone()
                };

                balance.add(&balance_amount);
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
        // Get account's booking method (default to STRICT if not specified)
        let booking_method = self
            .ledger
            .accounts
            .get(account)
            .map(|info| info.booking_method.clone())
            .unwrap_or(BookingMethod::Strict);

        // Skip inventory tracking for NONE method
        if booking_method == BookingMethod::None {
            return Ok(());
        }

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
            // Selling - remove from inventory using lot selection
            let sell_amount = Amount::new(amount.number.abs(), amount.currency.clone());

            // Get current inventory for this account
            let lots = self
                .ledger
                .inventory
                .get_mut(account)
                .ok_or_else(|| ExecutionError::InsufficientInventory {
                    account: account.to_string(),
                    currency: amount.currency.clone(),
                    needed: sell_amount.number,
                    available: Decimal::ZERO,
                })?;

            // Select lots based on booking method
            let selection = match booking_method {
                BookingMethod::Fifo => Self::select_lots_fifo(lots, &sell_amount, account)?,
                BookingMethod::Lifo => Self::select_lots_lifo(lots, &sell_amount, account)?,
                BookingMethod::Average => Self::select_lots_average(lots, &sell_amount, account)?,
                BookingMethod::Strict => {
                    Self::select_lots_strict(lots, &sell_amount, cost_spec, account)?
                }
                BookingMethod::None => unreachable!(), // Already handled above
            };

            // Apply the lot consumption (inlined to avoid borrow issues)
            let mut consumptions = selection.consumptions;
            consumptions.sort_by_key(|c| std::cmp::Reverse(c.lot_index));
            let epsilon = Decimal::new(1, 10); // 0.0000000001

            for consumption in consumptions {
                if consumption.lot_index < lots.len() {
                    lots[consumption.lot_index].amount -= consumption.amount_consumed;

                    // Remove lots that are fully consumed (within rounding tolerance)
                    if lots[consumption.lot_index].amount < epsilon {
                        lots.remove(consumption.lot_index);
                    }
                }
            }
        }

        Ok(())
    }

    /// Select lots using FIFO (First-In-First-Out) method
    fn select_lots_fifo(
        lots: &[Lot],
        sell_amount: &Amount,
        account: &Account,
    ) -> Result<LotSelectionResult, ExecutionError> {
        // Filter lots for matching currency
        let mut matching_lots: Vec<_> = lots
            .iter()
            .enumerate()
            .filter(|(_, lot)| lot.currency == sell_amount.currency)
            .collect();

        // Check if we have enough inventory
        let total_available: Decimal = matching_lots
            .iter()
            .map(|(_, lot)| lot.amount)
            .sum();

        if total_available < sell_amount.number {
            return Err(ExecutionError::InsufficientInventory {
                account: account.to_string(),
                currency: sell_amount.currency.clone(),
                needed: sell_amount.number,
                available: total_available,
            });
        }

        // Sort by acquisition date (FIFO - oldest first)
        matching_lots.sort_by_key(|(_, lot)| lot.acquisition_date);

        // Consume lots
        let mut consumptions = Vec::new();
        let mut remaining = sell_amount.number;
        let mut total_cost = Decimal::ZERO;

        for (idx, lot) in matching_lots {
            if remaining.is_zero() {
                break;
            }

            let consume_amount = remaining.min(lot.amount);
            let cost_for_this = consume_amount * lot.cost.number;

            consumptions.push(LotConsumption {
                lot_index: idx,
                amount_consumed: consume_amount,
                cost_basis: Amount::new(cost_for_this, lot.cost.currency.clone()),
            });

            remaining -= consume_amount;
            total_cost += cost_for_this;
        }

        Ok(LotSelectionResult {
            consumptions,
            total_cost_basis: Amount::new(total_cost, sell_amount.currency.clone()),
        })
    }

    /// Select lots using LIFO (Last-In-First-Out) method
    fn select_lots_lifo(
        lots: &[Lot],
        sell_amount: &Amount,
        account: &Account,
    ) -> Result<LotSelectionResult, ExecutionError> {
        // Filter lots for matching currency
        let mut matching_lots: Vec<_> = lots
            .iter()
            .enumerate()
            .filter(|(_, lot)| lot.currency == sell_amount.currency)
            .collect();

        // Check if we have enough inventory
        let total_available: Decimal = matching_lots
            .iter()
            .map(|(_, lot)| lot.amount)
            .sum();

        if total_available < sell_amount.number {
            return Err(ExecutionError::InsufficientInventory {
                account: account.to_string(),
                currency: sell_amount.currency.clone(),
                needed: sell_amount.number,
                available: total_available,
            });
        }

        // Sort by acquisition date (LIFO - newest first)
        matching_lots.sort_by_key(|(_, lot)| std::cmp::Reverse(lot.acquisition_date));

        // Consume lots
        let mut consumptions = Vec::new();
        let mut remaining = sell_amount.number;
        let mut total_cost = Decimal::ZERO;

        for (idx, lot) in matching_lots {
            if remaining.is_zero() {
                break;
            }

            let consume_amount = remaining.min(lot.amount);
            let cost_for_this = consume_amount * lot.cost.number;

            consumptions.push(LotConsumption {
                lot_index: idx,
                amount_consumed: consume_amount,
                cost_basis: Amount::new(cost_for_this, lot.cost.currency.clone()),
            });

            remaining -= consume_amount;
            total_cost += cost_for_this;
        }

        Ok(LotSelectionResult {
            consumptions,
            total_cost_basis: Amount::new(total_cost, sell_amount.currency.clone()),
        })
    }

    /// Select lots using STRICT method (requires exact cost specification)
    fn select_lots_strict(
        lots: &[Lot],
        sell_amount: &Amount,
        cost_spec: &CostSpec,
        account: &Account,
    ) -> Result<LotSelectionResult, ExecutionError> {
        // STRICT mode requires cost specification
        let required_cost = cost_spec.amount.as_ref().ok_or_else(|| {
            ExecutionError::StrictRequiresCost {
                account: account.to_string(),
            }
        })?;

        // Calculate per-unit cost from spec
        let per_unit_cost = if cost_spec.total {
            required_cost.number / sell_amount.number
        } else {
            required_cost.number
        };

        // Tolerance for decimal comparison (1e-10)
        let epsilon = Decimal::new(1, 10); // 0.0000000001

        // Filter lots for matching currency and cost
        let mut matching_lots: Vec<_> = lots
            .iter()
            .enumerate()
            .filter(|(_, lot)| {
                lot.currency == sell_amount.currency
                    && (lot.cost.number - per_unit_cost).abs() < epsilon
                    && lot.cost.currency == required_cost.currency
            })
            .collect();

        // Further filter by label if specified
        if let Some(ref label) = cost_spec.label {
            matching_lots.retain(|(_, lot)| lot.label.as_ref() == Some(label));
        }

        // Further filter by date if specified
        if let Some(date) = cost_spec.date {
            matching_lots.retain(|(_, lot)| lot.acquisition_date == date);
        }

        // Check for matches
        if matching_lots.is_empty() {
            return Err(ExecutionError::NoMatchingLots {
                account: account.to_string(),
                cost: required_cost.clone(),
            });
        }

        // Check total available in matching lots
        let total_available: Decimal = matching_lots
            .iter()
            .map(|(_, lot)| lot.amount)
            .sum();

        if total_available < sell_amount.number {
            return Err(ExecutionError::InsufficientInventory {
                account: account.to_string(),
                currency: sell_amount.currency.clone(),
                needed: sell_amount.number,
                available: total_available,
            });
        }

        // Use FIFO as tiebreaker for multiple matching lots
        matching_lots.sort_by_key(|(_, lot)| lot.acquisition_date);

        // Consume lots
        let mut consumptions = Vec::new();
        let mut remaining = sell_amount.number;
        let mut total_cost = Decimal::ZERO;

        for (idx, lot) in matching_lots {
            if remaining.is_zero() {
                break;
            }

            let consume_amount = remaining.min(lot.amount);
            let cost_for_this = consume_amount * lot.cost.number;

            consumptions.push(LotConsumption {
                lot_index: idx,
                amount_consumed: consume_amount,
                cost_basis: Amount::new(cost_for_this, lot.cost.currency.clone()),
            });

            remaining -= consume_amount;
            total_cost += cost_for_this;
        }

        Ok(LotSelectionResult {
            consumptions,
            total_cost_basis: Amount::new(total_cost, required_cost.currency.clone()),
        })
    }

    /// Select lots using AVERAGE cost method
    fn select_lots_average(
        lots: &[Lot],
        sell_amount: &Amount,
        account: &Account,
    ) -> Result<LotSelectionResult, ExecutionError> {
        // Filter lots for matching currency
        let matching_lots: Vec<_> = lots
            .iter()
            .enumerate()
            .filter(|(_, lot)| lot.currency == sell_amount.currency)
            .collect();

        if matching_lots.is_empty() {
            return Err(ExecutionError::InsufficientInventory {
                account: account.to_string(),
                currency: sell_amount.currency.clone(),
                needed: sell_amount.number,
                available: Decimal::ZERO,
            });
        }

        // Calculate total amount and weighted average cost
        let total_amount: Decimal = matching_lots
            .iter()
            .map(|(_, lot)| lot.amount)
            .sum();

        if total_amount < sell_amount.number {
            return Err(ExecutionError::InsufficientInventory {
                account: account.to_string(),
                currency: sell_amount.currency.clone(),
                needed: sell_amount.number,
                available: total_amount,
            });
        }

        let total_cost: Decimal = matching_lots
            .iter()
            .map(|(_, lot)| lot.amount * lot.cost.number)
            .sum();

        let avg_cost = total_cost / total_amount;

        // Create proportional consumptions from all lots
        let mut consumptions = Vec::new();
        let mut total_consumed = Decimal::ZERO;

        for (i, (idx, lot)) in matching_lots.iter().enumerate() {
            let proportion = lot.amount / total_amount;
            let consume_amount = if i == matching_lots.len() - 1 {
                // Last lot gets any remainder to avoid rounding issues
                sell_amount.number - total_consumed
            } else {
                sell_amount.number * proportion
            };

            if consume_amount > Decimal::ZERO {
                consumptions.push(LotConsumption {
                    lot_index: *idx,
                    amount_consumed: consume_amount,
                    cost_basis: Amount::new(
                        consume_amount * avg_cost,
                        lot.cost.currency.clone(),
                    ),
                });
                total_consumed += consume_amount;
            }
        }

        Ok(LotSelectionResult {
            consumptions,
            total_cost_basis: Amount::new(
                sell_amount.number * avg_cost,
                sell_amount.currency.clone(),
            ),
        })
    }
}
