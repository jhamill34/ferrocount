use std::collections::{HashMap, HashSet};

use super::{Date, MetadataValue, Posting};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransactionFlag {
    Complete,   // * or txn
    Incomplete, // !
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transaction {
    pub date: Date,
    pub flag: TransactionFlag,
    pub payee: Option<String>,
    pub narration: Option<String>,
    pub tags: HashSet<String>,
    pub links: HashSet<String>,
    pub postings: Vec<Posting>,
    pub metadata: HashMap<String, MetadataValue>,
}

impl Transaction {
    pub fn new(date: Date, flag: TransactionFlag) -> Self {
        Transaction {
            date,
            flag,
            payee: None,
            narration: None,
            tags: HashSet::new(),
            links: HashSet::new(),
            postings: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    pub fn with_payee(mut self, payee: impl Into<String>) -> Self {
        self.payee = Some(payee.into());
        self
    }

    pub fn with_narration(mut self, narration: impl Into<String>) -> Self {
        self.narration = Some(narration.into());
        self
    }

    pub fn add_posting(mut self, posting: Posting) -> Self {
        self.postings.push(posting);
        self
    }

    pub fn add_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.insert(tag.into());
        self
    }

    pub fn add_link(mut self, link: impl Into<String>) -> Self {
        self.links.insert(link.into());
        self
    }
}
