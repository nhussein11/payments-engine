//! Account rules. Amounts and balances count units of 0.0001.

use std::collections::BTreeMap;

pub struct Transaction {
    pub client: u16,
    pub action: Action,
}

pub enum Action {
    Deposit(u64),
}

#[derive(Default)]
pub struct Account {
    pub available: i128,
    pub held: i128,
    pub locked: bool,
}

impl Account {
    pub fn total(&self) -> i128 {
        self.available + self.held
    }
}

#[derive(Default)]
pub struct Engine {
    accounts: BTreeMap<u16, Account>,
}

impl Engine {
    pub fn apply(&mut self, transaction: Transaction) {
        let account = self.accounts.entry(transaction.client).or_default();
        match transaction.action {
            Action::Deposit(amount) => account.available += i128::from(amount),
        }
    }

    pub fn accounts(&self) -> &BTreeMap<u16, Account> {
        &self.accounts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deposits_add_up_per_client() {
        let mut engine = Engine::default();
        for (client, amount) in [(1, 10_000), (2, 20_000), (1, 5_000)] {
            engine.apply(Transaction {
                client,
                action: Action::Deposit(amount),
            });
        }

        assert_eq!(engine.accounts()[&1].available, 15_000);
        assert_eq!(engine.accounts()[&1].total(), 15_000);
        assert_eq!(engine.accounts()[&2].available, 20_000);
    }
}
