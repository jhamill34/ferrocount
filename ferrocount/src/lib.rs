pub mod types;
pub mod parser;
pub mod loader;
pub mod engine;
pub mod error;

pub use types::{Account, Amount, Balance, Currency, Directive, Transaction};
pub use error::{ParseError, LoadError, ExecutionError};
pub use engine::Ledger;
pub use loader::FileLoader;

use std::path::Path;

/// Main entry point for loading and executing a ledger file
pub fn load_ledger(path: impl AsRef<Path>) -> Result<Ledger, LoadError> {
    let path = path.as_ref();
    let base_path = path.parent().unwrap_or(Path::new("."));
    let filename = path.file_name().unwrap_or(path.as_os_str());

    let mut loader = FileLoader::new(base_path);
    let directives = loader.load_file(filename)?;

    let mut ledger = Ledger::new();
    for directive in directives {
        ledger.add_directive(directive)?;
    }

    Ok(ledger)
}

/// Parse a string containing ferrocount syntax
pub fn parse_string(content: &str) -> Result<Vec<Directive>, ParseError> {
    parser::parse_file(content)
}
