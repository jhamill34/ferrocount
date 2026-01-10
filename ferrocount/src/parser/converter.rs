use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use tree_sitter::Node;

use crate::error::ParseError;
use crate::types::*;

pub struct AstConverter<'a> {
    source: &'a str,
}

impl<'a> AstConverter<'a> {
    pub fn new(source: &'a str) -> Self {
        AstConverter { source }
    }

    fn extract_text(&self, node: Node) -> &'a str {
        &self.source[node.byte_range()]
    }

    fn extract_string_literal(&self, node: Node) -> Result<String, ParseError> {
        let text = self.extract_text(node);
        // Remove surrounding quotes and handle escape sequences
        if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
            let inner = &text[1..text.len() - 1];
            // Basic escape sequence handling
            let unescaped = inner
                .replace("\\n", "\n")
                .replace("\\t", "\t")
                .replace("\\\"", "\"")
                .replace("\\\\", "\\");
            Ok(unescaped)
        } else {
            Err(ParseError::InvalidNode(format!("Invalid string: {}", text)))
        }
    }

    pub fn convert_directive(&self, node: Node) -> Result<Directive, ParseError> {
        match node.kind() {
            "transaction" => {
                let txn = self.convert_transaction(node)?;
                Ok(Directive::Transaction(txn))
            }
            "open" => self.convert_open(node),
            "close" => self.convert_close(node),
            "balance" => self.convert_balance(node),
            "pad" => self.convert_pad(node),
            "note" => self.convert_note(node),
            "document" => self.convert_document(node),
            "price" => self.convert_price(node),
            "commodity" => self.convert_commodity(node),
            "event" => self.convert_event(node),
            "query" => self.convert_query(node),
            "custom" => self.convert_custom(node),
            "option" => self.convert_option(node),
            "plugin" => self.convert_plugin(node),
            "include" => self.convert_include(node),
            "pushtag" => self.convert_pushtag(node),
            "poptag" => self.convert_poptag(node),
            _ => Err(ParseError::NodeTypeMismatch {
                expected: "directive".to_string(),
                actual: node.kind().to_string(),
            }),
        }
    }

    fn convert_transaction(&self, node: Node) -> Result<Transaction, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let flag = self.convert_txn_flag(children[1])?;

        let mut payee = None;
        let mut narration = None;
        let mut tags = HashSet::new();
        let mut links = HashSet::new();
        let mut postings = Vec::new();
        let mut metadata = HashMap::new();

        // Parse optional payee and narration
        let mut idx = 2;
        while idx < children.len() {
            match children[idx].kind() {
                "txn_string" => {
                    let s = self.extract_string_literal(children[idx])?;
                    if payee.is_none() {
                        payee = Some(s);
                    } else if narration.is_none() {
                        narration = Some(s);
                    }
                    idx += 1;
                }
                "tags_and_links" => {
                    let (t, l) = self.convert_tags_and_links(children[idx])?;
                    tags = t;
                    links = l;
                    idx += 1;
                }
                "posting" => {
                    postings.push(self.convert_posting(children[idx])?);
                    idx += 1;
                }
                "metadata" => {
                    let (key, value) = self.convert_metadata(children[idx])?;
                    metadata.insert(key, value);
                    idx += 1;
                }
                _ => idx += 1,
            }
        }

        Ok(Transaction {
            date,
            flag,
            payee,
            narration,
            tags,
            links,
            postings,
            metadata,
        })
    }

    fn convert_open(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let account = self.convert_account(children[2])?;

        let mut currencies = Vec::new();
        let mut booking_method = None;
        let mut metadata = HashMap::new();

        for child in children.iter().skip(3) {
            match child.kind() {
                "currency_list" => {
                    currencies = self.convert_currency_list(*child)?;
                }
                "booking_method" => {
                    booking_method = Some(self.convert_booking_method(*child)?);
                }
                "metadata" => {
                    let (key, value) = self.convert_metadata(*child)?;
                    metadata.insert(key, value);
                }
                _ => {}
            }
        }

        Ok(Directive::Open {
            date,
            account,
            currencies,
            booking_method,
            metadata,
        })
    }

    fn convert_close(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let account = self.convert_account(children[2])?;

        let mut metadata = HashMap::new();
        for child in children.iter().skip(3) {
            if child.kind() == "metadata" {
                let (key, value) = self.convert_metadata(*child)?;
                metadata.insert(key, value);
            }
        }

        Ok(Directive::Close {
            date,
            account,
            metadata,
        })
    }

    fn convert_balance(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let account = self.convert_account(children[2])?;
        let amount = self.convert_amount(children[3])?;

        let mut tolerance = None;
        let mut metadata = HashMap::new();

        for child in children.iter().skip(4) {
            match child.kind() {
                "tolerance" => {
                    tolerance = Some(self.convert_tolerance(*child)?);
                }
                "metadata" => {
                    let (key, value) = self.convert_metadata(*child)?;
                    metadata.insert(key, value);
                }
                _ => {}
            }
        }

        Ok(Directive::Balance {
            date,
            account,
            amount,
            tolerance,
            metadata,
        })
    }

    fn convert_pad(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;

        // Find account and source using named fields
        let account = node
            .child_by_field_name("account")
            .ok_or(ParseError::MissingField("account".to_string()))
            .and_then(|n| self.convert_account(n))?;

        let source_account = node
            .child_by_field_name("source")
            .ok_or(ParseError::MissingField("source".to_string()))
            .and_then(|n| self.convert_account(n))?;

        let mut metadata = HashMap::new();
        for child in children.iter() {
            if child.kind() == "metadata" {
                let (key, value) = self.convert_metadata(*child)?;
                metadata.insert(key, value);
            }
        }

        Ok(Directive::Pad {
            date,
            account,
            source_account,
            metadata,
        })
    }

    fn convert_note(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let account = self.convert_account(children[2])?;
        let comment = self.extract_string_literal(children[3])?;

        let mut metadata = HashMap::new();
        for child in children.iter().skip(4) {
            if child.kind() == "metadata" {
                let (key, value) = self.convert_metadata(*child)?;
                metadata.insert(key, value);
            }
        }

        Ok(Directive::Note {
            date,
            account,
            comment,
            metadata,
        })
    }

    fn convert_document(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let account = self.convert_account(children[2])?;
        let filename = self.extract_string_literal(children[3])?;

        let mut tags = HashSet::new();
        let mut links = HashSet::new();
        let mut metadata = HashMap::new();

        for child in children.iter().skip(4) {
            match child.kind() {
                "tags_and_links" => {
                    let (t, l) = self.convert_tags_and_links(*child)?;
                    tags = t;
                    links = l;
                }
                "metadata" => {
                    let (key, value) = self.convert_metadata(*child)?;
                    metadata.insert(key, value);
                }
                _ => {}
            }
        }

        Ok(Directive::Document {
            date,
            account,
            filename,
            tags,
            links,
            metadata,
        })
    }

    fn convert_price(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let currency = self.convert_currency(children[2])?;
        let amount = self.convert_amount(children[3])?;

        let mut metadata = HashMap::new();
        for child in children.iter().skip(4) {
            if child.kind() == "metadata" {
                let (key, value) = self.convert_metadata(*child)?;
                metadata.insert(key, value);
            }
        }

        Ok(Directive::Price {
            date,
            currency,
            amount,
            metadata,
        })
    }

    fn convert_commodity(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let currency = self.convert_currency(children[2])?;

        let mut metadata = HashMap::new();
        for child in children.iter().skip(3) {
            if child.kind() == "metadata" {
                let (key, value) = self.convert_metadata(*child)?;
                metadata.insert(key, value);
            }
        }

        Ok(Directive::Commodity {
            date,
            currency,
            metadata,
        })
    }

    fn convert_event(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let event_type = self.extract_string_literal(children[2])?;
        let description = self.extract_string_literal(children[3])?;

        let mut metadata = HashMap::new();
        for child in children.iter().skip(4) {
            if child.kind() == "metadata" {
                let (key, value) = self.convert_metadata(*child)?;
                metadata.insert(key, value);
            }
        }

        Ok(Directive::Event {
            date,
            event_type,
            description,
            metadata,
        })
    }

    fn convert_query(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let name = self.extract_string_literal(children[2])?;
        let query_string = self.extract_string_literal(children[3])?;

        let mut metadata = HashMap::new();
        for child in children.iter().skip(4) {
            if child.kind() == "metadata" {
                let (key, value) = self.convert_metadata(*child)?;
                metadata.insert(key, value);
            }
        }

        Ok(Directive::Query {
            date,
            name,
            query_string,
            metadata,
        })
    }

    fn convert_custom(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let date = self.convert_date(children[0])?;
        let custom_type = self.extract_string_literal(children[2])?;

        let mut values = Vec::new();
        let mut metadata = HashMap::new();

        for child in children.iter().skip(3) {
            match child.kind() {
                "account" => values.push(CustomValue::Account(self.convert_account(*child)?)),
                "txn_string" => values.push(CustomValue::String(self.extract_string_literal(*child)?)),
                "date" => values.push(CustomValue::Date(self.convert_date(*child)?)),
                "number" => values.push(CustomValue::Number(self.convert_number(*child)?)),
                "amount" => values.push(CustomValue::Amount(self.convert_amount(*child)?)),
                "currency" => values.push(CustomValue::Currency(self.convert_currency(*child)?)),
                "metadata" => {
                    let (key, value) = self.convert_metadata(*child)?;
                    metadata.insert(key, value);
                }
                _ => {}
            }
        }

        Ok(Directive::Custom {
            date,
            custom_type,
            values,
            metadata,
        })
    }

    fn convert_option(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let key = self.extract_string_literal(children[1])?;
        let value = self.extract_string_literal(children[2])?;

        Ok(Directive::Option { key, value })
    }

    fn convert_plugin(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let name = self.extract_string_literal(children[1])?;
        let config = if children.len() > 2 && children[2].kind() == "txn_string" {
            Some(self.extract_string_literal(children[2])?)
        } else {
            None
        };

        Ok(Directive::Plugin { name, config })
    }

    fn convert_include(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let filename = self.extract_string_literal(children[1])?;

        Ok(Directive::Include { filename })
    }

    fn convert_pushtag(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let tag_text = self.extract_text(children[1]);
        let tag = tag_text.trim_start_matches('#').to_string();

        Ok(Directive::PushTag { tag })
    }

    fn convert_poptag(&self, node: Node) -> Result<Directive, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let tag_text = self.extract_text(children[1]);
        let tag = tag_text.trim_start_matches('#').to_string();

        Ok(Directive::PopTag { tag })
    }

    fn convert_posting(&self, node: Node) -> Result<Posting, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let mut flag = None;
        let mut account = None;
        let mut amount = None;
        let mut cost = None;
        let mut price = None;
        let mut metadata = HashMap::new();

        for child in children {
            match child.kind() {
                "posting_flag" => {
                    flag = Some(self.convert_posting_flag(child)?);
                }
                "account" => {
                    account = Some(self.convert_account(child)?);
                }
                "amount" => {
                    amount = Some(self.convert_amount(child)?);
                }
                "cost_spec" => {
                    cost = Some(self.convert_cost_spec(child)?);
                }
                "price_annotation" => {
                    price = Some(self.convert_price_annotation(child)?);
                }
                "metadata" => {
                    let (key, value) = self.convert_metadata(child)?;
                    metadata.insert(key, value);
                }
                _ => {}
            }
        }

        let account = account.ok_or(ParseError::MissingField("account".to_string()))?;

        Ok(Posting {
            flag,
            account,
            amount,
            cost,
            price,
            metadata,
        })
    }

    fn convert_account(&self, node: Node) -> Result<Account, ParseError> {
        let mut components = Vec::new();
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            match child.kind() {
                "account_root" | "account_component" => {
                    components.push(self.extract_text(child).to_string());
                }
                _ => {}
            }
        }

        if components.is_empty() {
            return Err(ParseError::InvalidAccount("Empty account".to_string()));
        }

        Ok(Account::new(components))
    }

    fn convert_amount(&self, node: Node) -> Result<Amount, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let number = self.convert_number(children[0])?;
        let currency = self.convert_currency(children[1])?;

        Ok(Amount::new(number, currency))
    }

    fn convert_date(&self, node: Node) -> Result<Date, ParseError> {
        let text = self.extract_text(node);
        // Support both YYYY-MM-DD and YYYY/MM/DD formats
        let normalized = text.replace('/', "-");
        NaiveDate::parse_from_str(&normalized, "%Y-%m-%d")
            .map_err(|_| ParseError::InvalidDate(text.to_string()))
    }

    fn convert_number(&self, node: Node) -> Result<Number, ParseError> {
        let text = self.extract_text(node);
        Decimal::from_str(text).map_err(|_| ParseError::InvalidNumber(text.to_string()))
    }

    fn convert_currency(&self, node: Node) -> Result<Currency, ParseError> {
        let text = self.extract_text(node);
        Ok(Currency::new(text))
    }

    fn convert_txn_flag(&self, node: Node) -> Result<TransactionFlag, ParseError> {
        let text = self.extract_text(node);
        match text {
            "*" | "txn" => Ok(TransactionFlag::Complete),
            "!" => Ok(TransactionFlag::Incomplete),
            _ => Err(ParseError::InvalidNode(format!(
                "Invalid transaction flag: {}",
                text
            ))),
        }
    }

    fn convert_posting_flag(&self, node: Node) -> Result<PostingFlag, ParseError> {
        let text = self.extract_text(node);
        match text {
            "*" => Ok(PostingFlag::Complete),
            "!" => Ok(PostingFlag::Incomplete),
            _ => Err(ParseError::InvalidNode(format!(
                "Invalid posting flag: {}",
                text
            ))),
        }
    }

    fn convert_tags_and_links(&self, node: Node) -> Result<(HashSet<String>, HashSet<String>), ParseError> {
        let mut tags = HashSet::new();
        let mut links = HashSet::new();
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            let text = self.extract_text(child);
            match child.kind() {
                "tag" => {
                    tags.insert(text.trim_start_matches('#').to_string());
                }
                "link" => {
                    links.insert(text.trim_start_matches('^').to_string());
                }
                _ => {}
            }
        }

        Ok((tags, links))
    }

    fn convert_metadata(&self, node: Node) -> Result<(String, MetadataValue), ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let key = self.extract_text(children[0]).to_string();
        let value_node = children[2]; // Skip the ':' token

        let value = match value_node.kind() {
            "txn_string" => MetadataValue::String(self.extract_string_literal(value_node)?),
            "account" => MetadataValue::Account(self.convert_account(value_node)?),
            "currency" => MetadataValue::Currency(self.convert_currency(value_node)?),
            "date" => MetadataValue::Date(self.convert_date(value_node)?),
            "tag" => {
                let text = self.extract_text(value_node);
                MetadataValue::Tag(text.trim_start_matches('#').to_string())
            }
            "number" => MetadataValue::Number(self.convert_number(value_node)?),
            "amount" => MetadataValue::Amount(self.convert_amount(value_node)?),
            "bool" => {
                let text = self.extract_text(value_node);
                MetadataValue::Bool(text == "TRUE")
            }
            _ => {
                return Err(ParseError::InvalidNode(format!(
                    "Invalid metadata value type: {}",
                    value_node.kind()
                )))
            }
        };

        Ok((key, value))
    }

    fn convert_cost_spec(&self, node: Node) -> Result<CostSpec, ParseError> {
        let text = self.extract_text(node);
        let total = text.starts_with("{{");

        let mut amount = None;
        let mut date = None;
        let mut label = None;

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "cost_comp_list" => {
                    let mut comp_cursor = child.walk();
                    for comp in child.children(&mut comp_cursor) {
                        match comp.kind() {
                            "cost_comp" => {
                                let mut inner_cursor = comp.walk();
                                if let Some(inner_child) = comp.children(&mut inner_cursor).next() {
                                    match inner_child.kind() {
                                        "amount" => amount = Some(self.convert_amount(inner_child)?),
                                        "date" => date = Some(self.convert_date(inner_child)?),
                                        "txn_string" => label = Some(self.extract_string_literal(inner_child)?),
                                        _ => {}
                                    }
                                };
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(CostSpec {
            amount,
            date,
            label,
            total,
        })
    }

    fn convert_price_annotation(&self, node: Node) -> Result<PriceAnnotation, ParseError> {
        let text = self.extract_text(node);
        let total = text.starts_with("@@");

        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        let amount = self.convert_amount(children[1])?;

        Ok(PriceAnnotation { amount, total })
    }

    fn convert_tolerance(&self, node: Node) -> Result<Number, ParseError> {
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        self.convert_number(children[1])
    }

    fn convert_currency_list(&self, node: Node) -> Result<Vec<Currency>, ParseError> {
        let mut currencies = Vec::new();
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            if child.kind() == "currency" {
                currencies.push(self.convert_currency(child)?);
            }
        }

        Ok(currencies)
    }

    fn convert_booking_method(&self, node: Node) -> Result<BookingMethod, ParseError> {
        let text = self.extract_text(node);
        match text {
            "\"STRICT\"" => Ok(BookingMethod::Strict),
            "\"NONE\"" => Ok(BookingMethod::None),
            "\"AVERAGE\"" => Ok(BookingMethod::Average),
            "\"FIFO\"" => Ok(BookingMethod::Fifo),
            "\"LIFO\"" => Ok(BookingMethod::Lifo),
            _ => Err(ParseError::InvalidNode(format!(
                "Invalid booking method: {}",
                text
            ))),
        }
    }
}
