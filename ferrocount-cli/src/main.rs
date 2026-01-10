use clap::{Parser, Subcommand};
use ferrocount::load_ledger;
use std::path::PathBuf;
use std::process;

#[derive(Parser)]
#[command(name = "ferrocount")]
#[command(about = "A double-entry accounting tool for ferrocount files", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Validate file syntax and balance assertions
    Check {
        /// Path to the ferrocount file
        file: PathBuf,
    },
    /// Show account balances
    Balance {
        /// Path to the ferrocount file
        file: PathBuf,
        /// Filter by account pattern
        #[arg(short, long)]
        account: Option<String>,
    },
    /// Show trial balance
    Trial {
        /// Path to the ferrocount file
        file: PathBuf,
        /// Date for trial balance (YYYY-MM-DD)
        #[arg(short, long)]
        date: Option<String>,
    },
    /// List all accounts
    Accounts {
        /// Path to the ferrocount file
        file: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Check { file } => check_command(file),
        Commands::Balance { file, account } => balance_command(file, account),
        Commands::Trial { file, date } => trial_command(file, date),
        Commands::Accounts { file } => accounts_command(file),
    };

    if let Err(e) = result {
        eprintln!("Error: {}", e);
        process::exit(1);
    }
}

fn check_command(file: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    println!("Checking file: {}", file.display());

    match load_ledger(&file) {
        Ok(_ledger) => {
            println!("✓ File is valid");
            println!("✓ All balance assertions passed");
            Ok(())
        }
        Err(e) => {
            eprintln!("✗ Validation failed: {}", e);
            Err(Box::new(e))
        }
    }
}

fn balance_command(
    file: PathBuf,
    account_filter: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let ledger = load_ledger(&file)?;

    println!("Account Balances:");
    println!("{:-<80}", "");

    let mut accounts: Vec<_> = ledger.accounts().collect();
    accounts.sort();

    for account in accounts {
        // Apply filter if provided
        if let Some(ref filter) = account_filter {
            if !account.to_string().contains(filter) {
                continue;
            }
        }

        let balance = ledger.get_balance(account);
        if !balance.is_zero() {
            println!("{:50} {}", account.to_string(), balance);
        }
    }

    Ok(())
}

fn trial_command(file: PathBuf, date_str: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    use chrono::NaiveDate;

    let ledger = load_ledger(&file)?;

    let date = if let Some(d) = date_str {
        NaiveDate::parse_from_str(&d, "%Y-%m-%d")?
    } else {
        // Use today's date if not specified
        chrono::Local::now().date_naive()
    };

    println!("Trial Balance as of {}", date);
    println!("{:-<80}", "");

    let trial_balance = ledger.trial_balance(date);

    let mut accounts: Vec<_> = trial_balance.keys().collect();
    accounts.sort();

    for account in accounts {
        if let Some(balance) = trial_balance.get(account) {
            println!("{:50} {}", account.to_string(), balance);
        }
    }

    Ok(())
}

fn accounts_command(file: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let ledger = load_ledger(&file)?;

    println!("All Accounts:");
    println!("{:-<80}", "");

    let mut accounts: Vec<_> = ledger.accounts().collect();
    accounts.sort();

    for account in &accounts {
        println!("{}", account);
    }

    println!("\nTotal accounts: {}", accounts.len());

    Ok(())
}
