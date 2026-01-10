use std::collections::HashMap;

use super::{Account, Amount, CostSpec, MetadataValue, PriceAnnotation};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PostingFlag {
    Complete,   // *
    Incomplete, // !
}

#[derive(Debug, Clone, PartialEq)]
pub struct Posting {
    pub flag: Option<PostingFlag>,
    pub account: Account,
    pub amount: Option<Amount>,
    pub cost: Option<CostSpec>,
    pub price: Option<PriceAnnotation>,
    pub metadata: HashMap<String, MetadataValue>,
}

impl Posting {
    pub fn new(account: Account) -> Self {
        Posting {
            flag: None,
            account,
            amount: None,
            cost: None,
            price: None,
            metadata: HashMap::new(),
        }
    }

    pub fn with_amount(mut self, amount: Amount) -> Self {
        self.amount = Some(amount);
        self
    }

    pub fn with_flag(mut self, flag: PostingFlag) -> Self {
        self.flag = Some(flag);
        self
    }

    pub fn with_cost(mut self, cost: CostSpec) -> Self {
        self.cost = Some(cost);
        self
    }

    pub fn with_price(mut self, price: PriceAnnotation) -> Self {
        self.price = Some(price);
        self
    }
}
