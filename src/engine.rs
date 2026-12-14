//! Account rules. Amounts and balances count units of 0.0001.

use std::collections::BTreeMap;
use std::fmt;

pub struct Transaction {
    pub client: u16,
    pub action: Action,
}

pub enum Action {
    Deposit(u64),
    Withdrawal(u64),
}

#[derive(Debug, PartialEq)]
pub enum Rejection {
    InsufficientFunds,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::InsufficientFunds => "insufficient funds",
        })
    }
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
    pub fn apply(&mut self, transaction: Transaction) -> Result<(), Rejection> {
        let account = self.accounts.entry(transaction.client).or_default();
        match transaction.action {
            Action::Deposit(amount) => account.available += i128::from(amount),
            Action::Withdrawal(amount) => {
                let amount = i128::from(amount);
                if amount > account.available {
                    return Err(Rejection::InsufficientFunds);
                }
                account.available -= amount;
            }
        }
        Ok(())
    }

    pub fn accounts(&self) -> &BTreeMap<u16, Account> {
        &self.accounts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deposit(client: u16, amount: u64) -> Transaction {
        Transaction {
            client,
            action: Action::Deposit(amount),
        }
    }

    fn withdrawal(client: u16, amount: u64) -> Transaction {
        Transaction {
            client,
            action: Action::Withdrawal(amount),
        }
    }

    #[test]
    fn deposits_add_up_per_client() {
        let mut engine = Engine::default();
        engine.apply(deposit(1, 10_000)).unwrap();
        engine.apply(deposit(2, 20_000)).unwrap();
        engine.apply(deposit(1, 5_000)).unwrap();

        assert_eq!(engine.accounts()[&1].available, 15_000);
        assert_eq!(engine.accounts()[&2].available, 20_000);
    }

    #[test]
    fn withdrawal_can_empty_the_account_but_not_exceed_it() {
        let mut engine = Engine::default();
        engine.apply(deposit(1, 50_000)).unwrap();

        let rejected = engine.apply(withdrawal(1, 50_001));
        assert_eq!(rejected, Err(Rejection::InsufficientFunds));
        assert_eq!(engine.accounts()[&1].available, 50_000);

        engine.apply(withdrawal(1, 50_000)).unwrap();
        assert_eq!(engine.accounts()[&1].available, 0);
    }

    #[test]
    fn rejected_withdrawal_creates_an_empty_account() {
        let mut engine = Engine::default();
        let rejected = engine.apply(withdrawal(9, 1));

        assert_eq!(rejected, Err(Rejection::InsufficientFunds));
        assert_eq!(engine.accounts()[&9].total(), 0);
    }
}
