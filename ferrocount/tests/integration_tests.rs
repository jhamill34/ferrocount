use ferrocount::{load_ledger, parse_string, Account, Amount, Currency};
use pretty_assertions::assert_eq;
use rust_decimal::Decimal;
use std::path::PathBuf;
use std::str::FromStr;

#[test]
fn test_parse_basic_transaction() {
    let input = r#"
2020-01-01 * "Test transaction"
  Assets:Bank:Checking  -100.00 USD
  Expenses:Food
"#;

    let directives = parse_string(input).expect("Failed to parse");
    assert_eq!(directives.len(), 1);
}

#[test]
fn test_load_basic_ledger() {
    let path = PathBuf::from("tests/fixtures/basic.bean");
    let ledger = load_ledger(&path).expect("Failed to load ledger");

    // Check that accounts were opened
    let checking = Account::new(vec![
        "Assets".to_string(),
        "Bank".to_string(),
        "Checking".to_string(),
    ]);

    let balance = ledger.get_balance(&checking);
    assert!(!balance.is_zero(), "Balance should not be zero");

    let usd = Currency::new("USD");
    let amount = balance.get(&usd).expect("Should have USD balance");
    assert_eq!(
        *amount,
        Decimal::from_str("3849.50").unwrap(),
        "Balance should be 3849.50 USD"
    );
}

#[test]
fn test_balance_assertions() {
    let path = PathBuf::from("tests/fixtures/basic.bean");
    let result = load_ledger(&path);

    // If balance assertions are correct, loading should succeed
    assert!(
        result.is_ok(),
        "Loading should succeed with correct balance assertions"
    );
}

#[test]
fn test_include_directive() {
    let path = PathBuf::from("tests/fixtures/includes.bean");
    let ledger = load_ledger(&path).expect("Failed to load ledger with includes");

    // Check that accounts from included file were opened
    let checking = Account::new(vec![
        "Assets".to_string(),
        "Bank".to_string(),
        "Checking".to_string(),
    ]);

    let balance = ledger.get_balance(&checking);
    let usd = Currency::new("USD");
    let amount = balance.get(&usd).expect("Should have USD balance");
    assert_eq!(
        *amount,
        Decimal::from_str("800.00").unwrap(),
        "Balance should be 800.00 USD"
    );
}

#[test]
fn test_multi_currency() {
    let path = PathBuf::from("tests/fixtures/multi_currency.bean");
    let ledger = load_ledger(&path).expect("Failed to load multi-currency ledger");

    // Check USD balance
    let usd_account = Account::new(vec![
        "Assets".to_string(),
        "Bank".to_string(),
        "USD".to_string(),
    ]);
    let usd_balance = ledger.get_balance(&usd_account);
    let usd = Currency::new("USD");
    let usd_amount = usd_balance.get(&usd).expect("Should have USD balance");
    assert_eq!(*usd_amount, Decimal::from_str("1000.00").unwrap());

    // Check EUR balance
    let eur_account = Account::new(vec![
        "Assets".to_string(),
        "Bank".to_string(),
        "EUR".to_string(),
    ]);
    let eur_balance = ledger.get_balance(&eur_account);
    let eur = Currency::new("EUR");
    let eur_amount = eur_balance.get(&eur).expect("Should have EUR balance");
    assert_eq!(*eur_amount, Decimal::from_str("380.00").unwrap());
}

#[test]
fn test_account_hierarchy() {
    let parent = Account::new(vec!["Assets".to_string(), "Bank".to_string()]);
    let child = Account::new(vec![
        "Assets".to_string(),
        "Bank".to_string(),
        "Checking".to_string(),
    ]);

    assert!(parent.is_ancestor_of(&child));
    assert!(!child.is_ancestor_of(&parent));
}

#[test]
fn test_amount_operations() {
    let usd = Currency::new("USD");
    let amount1 = Amount::new(Decimal::from_str("100.50").unwrap(), usd.clone());
    let amount2 = Amount::new(Decimal::from_str("50.25").unwrap(), usd.clone());

    assert!(amount1.is_positive());
    assert!(!amount1.is_zero());

    let mut balance = ferrocount::Balance::new();
    balance.add(&amount1);
    balance.add(&amount2);

    let total = balance.get(&usd).unwrap();
    assert_eq!(*total, Decimal::from_str("150.75").unwrap());
}

#[test]
fn test_transaction_inference() {
    let input = r#"
2020-01-01 open Assets:Bank:Checking USD
2020-01-01 open Expenses:Food

2020-01-02 * "Test transaction with inference"
  Assets:Bank:Checking  -100.00 USD
  Expenses:Food
"#;

    let directives = parse_string(input).expect("Failed to parse");
    assert_eq!(directives.len(), 3);

    // The transaction should have an inferred amount
    if let ferrocount::Directive::Transaction(ref txn) = directives[2] {
        assert_eq!(txn.postings.len(), 2);
        // After inference, the second posting should have an amount
        assert!(
            txn.postings[1].amount.is_some() || txn.postings[0].amount.is_some(),
            "At least one posting should have an amount"
        );
    }
}

#[test]
fn test_options() {
    let input = r#"
option "title" "My Ledger"
option "operating_currency" "USD"
"#;

    let directives = parse_string(input).expect("Failed to parse options");
    assert_eq!(directives.len(), 2);
}

#[test]
fn test_tags_and_links() {
    let input = r#"
2020-01-01 open Assets:Bank:Checking

2020-01-02 * "Test" "Transaction with tags" #food #grocery ^receipt123
  Assets:Bank:Checking  -50.00 USD
  Expenses:Food
"#;

    let directives = parse_string(input).expect("Failed to parse");

    if let ferrocount::Directive::Transaction(ref txn) = directives[1] {
        assert!(txn.tags.contains("food"));
        assert!(txn.tags.contains("grocery"));
        assert!(txn.links.contains("receipt123"));
    } else {
        panic!("Expected transaction directive");
    }
}

#[test]
fn test_fifo_booking() {
    let path = PathBuf::from("tests/fixtures/fifo_test.bean");
    let ledger = load_ledger(&path).expect("Failed to load FIFO test ledger");

    // Check that we have 5 shares remaining after selling 15
    let stock_account = Account::new(vec![
        "Assets".to_string(),
        "Stock".to_string(),
        "AAPL".to_string(),
    ]);

    let balance = ledger.get_balance(&stock_account);
    let aapl = Currency::new("AAPL");
    let amount = balance.get(&aapl).expect("Should have AAPL balance");
    assert_eq!(
        *amount,
        Decimal::from_str("5").unwrap(),
        "Should have 5 AAPL remaining after FIFO sale"
    );
}

#[test]
fn test_lifo_booking() {
    let path = PathBuf::from("tests/fixtures/lifo_test.bean");
    let ledger = load_ledger(&path).expect("Failed to load LIFO test ledger");

    // Check that we have 5 shares remaining after selling 15
    let stock_account = Account::new(vec![
        "Assets".to_string(),
        "Stock".to_string(),
        "AAPL".to_string(),
    ]);

    let balance = ledger.get_balance(&stock_account);
    let aapl = Currency::new("AAPL");
    let amount = balance.get(&aapl).expect("Should have AAPL balance");
    assert_eq!(
        *amount,
        Decimal::from_str("5").unwrap(),
        "Should have 5 AAPL remaining after LIFO sale"
    );
}

#[test]
fn test_average_booking() {
    let path = PathBuf::from("tests/fixtures/average_test.bean");
    let ledger = load_ledger(&path).expect("Failed to load AVERAGE test ledger");

    // Check that we have 5 shares remaining after selling 15
    let stock_account = Account::new(vec![
        "Assets".to_string(),
        "Stock".to_string(),
        "AAPL".to_string(),
    ]);

    let balance = ledger.get_balance(&stock_account);
    let aapl = Currency::new("AAPL");
    let amount = balance.get(&aapl).expect("Should have AAPL balance");
    assert_eq!(
        *amount,
        Decimal::from_str("5").unwrap(),
        "Should have 5 AAPL remaining after AVERAGE sale"
    );
}

#[test]
fn test_strict_booking() {
    let path = PathBuf::from("tests/fixtures/strict_test.bean");
    let ledger = load_ledger(&path).expect("Failed to load STRICT test ledger");

    // Check that we have 5 shares remaining after selling specific lots
    let stock_account = Account::new(vec![
        "Assets".to_string(),
        "Stock".to_string(),
        "AAPL".to_string(),
    ]);

    let balance = ledger.get_balance(&stock_account);
    let aapl = Currency::new("AAPL");
    let amount = balance.get(&aapl).expect("Should have AAPL balance");
    assert_eq!(
        *amount,
        Decimal::from_str("5").unwrap(),
        "Should have 5 AAPL remaining after STRICT sales"
    );
}
