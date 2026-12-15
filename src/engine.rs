//! Account rules. Amounts and balances count units of 0.0001.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

pub struct Transaction {
    pub client: u16,
    pub tx: u32,
    pub action: Action,
}

pub enum Action {
    Deposit(u64),
    Withdrawal(u64),
    Dispute,
    Resolve,
    Chargeback,
}

#[derive(Debug, PartialEq)]
pub enum Rejection {
    AccountLocked,
    DuplicateDeposit,
    InsufficientFunds,
    UnknownDeposit,
    AlreadyDisputed,
    NotDisputed,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::AccountLocked => "the account is locked",
            Self::DuplicateDeposit => "a deposit with this ID already exists",
            Self::InsufficientFunds => "insufficient funds",
            Self::UnknownDeposit => "the client has no deposit with this ID",
            Self::AlreadyDisputed => "the deposit is already disputed",
            Self::NotDisputed => "the deposit is not disputed",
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

struct Deposit {
    client: u16,
    amount: u64,
    disputed: bool,
}

#[derive(Default)]
pub struct Engine {
    accounts: BTreeMap<u16, Account>,
    deposits: HashMap<u32, Deposit>,
}

impl Engine {
    pub fn apply(&mut self, transaction: Transaction) -> Result<(), Rejection> {
        let Transaction { client, tx, action } = transaction;
        let account = self.accounts.entry(client).or_default();
        if account.locked {
            return Err(Rejection::AccountLocked);
        }
        let deposit = self.deposits.get_mut(&tx);

        match action {
            Action::Deposit(amount) => {
                if deposit.is_some() {
                    return Err(Rejection::DuplicateDeposit);
                }
                account.available += i128::from(amount);
                self.deposits.insert(
                    tx,
                    Deposit {
                        client,
                        amount,
                        disputed: false,
                    },
                );
            }
            Action::Withdrawal(amount) => {
                let amount = i128::from(amount);
                if amount > account.available {
                    return Err(Rejection::InsufficientFunds);
                }
                account.available -= amount;
            }
            Action::Dispute => {
                let deposit = owned_by(client, deposit)?;
                if deposit.disputed {
                    return Err(Rejection::AlreadyDisputed);
                }
                deposit.disputed = true;
                account.available -= i128::from(deposit.amount);
                account.held += i128::from(deposit.amount);
            }
            Action::Resolve => {
                let deposit = owned_by(client, deposit)?;
                if !deposit.disputed {
                    return Err(Rejection::NotDisputed);
                }
                deposit.disputed = false;
                account.held -= i128::from(deposit.amount);
                account.available += i128::from(deposit.amount);
            }
            // The deposit stays disputed: the lock rejects anything that refers to it.
            Action::Chargeback => {
                let deposit = owned_by(client, deposit)?;
                if !deposit.disputed {
                    return Err(Rejection::NotDisputed);
                }
                account.held -= i128::from(deposit.amount);
                account.locked = true;
            }
        }
        Ok(())
    }

    pub fn accounts(&self) -> &BTreeMap<u16, Account> {
        &self.accounts
    }
}

fn owned_by(client: u16, deposit: Option<&mut Deposit>) -> Result<&mut Deposit, Rejection> {
    deposit
        .filter(|deposit| deposit.client == client)
        .ok_or(Rejection::UnknownDeposit)
}

#[cfg(test)]
mod tests {
    use super::Action::*;
    use super::*;

    fn apply(engine: &mut Engine, client: u16, tx: u32, action: Action) -> Result<(), Rejection> {
        engine.apply(Transaction { client, tx, action })
    }

    fn balances(engine: &Engine, client: u16) -> (i128, i128) {
        let account = &engine.accounts()[&client];
        (account.available, account.held)
    }

    #[test]
    fn deposits_add_up_per_client() {
        let mut engine = Engine::default();
        apply(&mut engine, 1, 1, Deposit(10_000)).unwrap();
        apply(&mut engine, 2, 2, Deposit(20_000)).unwrap();
        apply(&mut engine, 1, 3, Deposit(5_000)).unwrap();

        assert_eq!(balances(&engine, 1), (15_000, 0));
        assert_eq!(balances(&engine, 2), (20_000, 0));
    }

    #[test]
    fn duplicate_deposit_counts_once() {
        let mut engine = Engine::default();
        apply(&mut engine, 1, 1, Deposit(10_000)).unwrap();

        let rejected = apply(&mut engine, 1, 1, Deposit(10_000));
        assert_eq!(rejected, Err(Rejection::DuplicateDeposit));
        assert_eq!(balances(&engine, 1), (10_000, 0));
    }

    #[test]
    fn withdrawal_can_empty_the_account_but_not_exceed_it() {
        let mut engine = Engine::default();
        apply(&mut engine, 1, 1, Deposit(50_000)).unwrap();

        let rejected = apply(&mut engine, 1, 2, Withdrawal(50_001));
        assert_eq!(rejected, Err(Rejection::InsufficientFunds));
        assert_eq!(balances(&engine, 1), (50_000, 0));

        apply(&mut engine, 1, 3, Withdrawal(50_000)).unwrap();
        assert_eq!(balances(&engine, 1), (0, 0));
    }

    #[test]
    fn held_funds_cannot_be_withdrawn() {
        let mut engine = Engine::default();
        apply(&mut engine, 1, 1, Deposit(10)).unwrap();
        apply(&mut engine, 1, 1, Dispute).unwrap();

        let rejected = apply(&mut engine, 1, 2, Withdrawal(1));
        assert_eq!(rejected, Err(Rejection::InsufficientFunds));
        assert_eq!(balances(&engine, 1), (0, 10));
    }

    #[test]
    fn rejected_withdrawal_creates_an_empty_account() {
        let mut engine = Engine::default();
        let rejected = apply(&mut engine, 9, 1, Withdrawal(1));

        assert_eq!(rejected, Err(Rejection::InsufficientFunds));
        assert_eq!(balances(&engine, 9), (0, 0));
    }

    #[test]
    fn dispute_holds_funds_once_until_resolved() {
        let mut engine = Engine::default();
        apply(&mut engine, 1, 1, Deposit(10)).unwrap();

        apply(&mut engine, 1, 1, Dispute).unwrap();
        assert_eq!(balances(&engine, 1), (0, 10));

        let rejected = apply(&mut engine, 1, 1, Dispute);
        assert_eq!(rejected, Err(Rejection::AlreadyDisputed));
        assert_eq!(balances(&engine, 1), (0, 10));

        apply(&mut engine, 1, 1, Resolve).unwrap();
        assert_eq!(balances(&engine, 1), (10, 0));

        let rejected = apply(&mut engine, 1, 1, Resolve);
        assert_eq!(rejected, Err(Rejection::NotDisputed));
        assert_eq!(balances(&engine, 1), (10, 0));

        apply(&mut engine, 1, 1, Dispute).unwrap();
        assert_eq!(balances(&engine, 1), (0, 10));
    }

    #[test]
    fn disputing_withdrawn_funds_makes_available_negative() {
        let mut engine = Engine::default();
        apply(&mut engine, 1, 1, Deposit(5)).unwrap();
        apply(&mut engine, 1, 2, Withdrawal(3)).unwrap();
        apply(&mut engine, 1, 1, Dispute).unwrap();

        assert_eq!(balances(&engine, 1), (-3, 5));
    }

    #[test]
    fn only_the_owner_can_dispute_and_only_deposits() {
        let mut engine = Engine::default();
        apply(&mut engine, 1, 1, Deposit(10)).unwrap();
        apply(&mut engine, 1, 2, Withdrawal(4)).unwrap();

        for (client, tx) in [(3, 1), (1, 2), (1, 99)] {
            let rejected = apply(&mut engine, client, tx, Dispute);
            assert_eq!(rejected, Err(Rejection::UnknownDeposit));
        }
        assert_eq!(balances(&engine, 1), (6, 0));
    }

    #[test]
    fn chargeback_needs_a_dispute_then_removes_held_funds_and_locks() {
        let mut engine = Engine::default();
        apply(&mut engine, 1, 1, Deposit(10)).unwrap();

        let rejected = apply(&mut engine, 1, 1, Chargeback);
        assert_eq!(rejected, Err(Rejection::NotDisputed));

        apply(&mut engine, 1, 1, Dispute).unwrap();
        apply(&mut engine, 1, 1, Chargeback).unwrap();
        assert_eq!(balances(&engine, 1), (0, 0));
        assert!(engine.accounts()[&1].locked);
    }

    #[test]
    fn locked_account_rejects_every_transaction() {
        let mut engine = Engine::default();
        apply(&mut engine, 1, 1, Deposit(10)).unwrap();
        apply(&mut engine, 1, 2, Deposit(7)).unwrap();
        apply(&mut engine, 1, 1, Dispute).unwrap();
        apply(&mut engine, 1, 2, Dispute).unwrap();
        apply(&mut engine, 1, 1, Chargeback).unwrap();

        let actions = [
            (3, Deposit(5)),
            (4, Withdrawal(1)),
            (2, Resolve),
            (2, Chargeback),
            (1, Dispute),
        ];
        for (tx, action) in actions {
            let rejected = apply(&mut engine, 1, tx, action);
            assert_eq!(rejected, Err(Rejection::AccountLocked));
        }
        assert_eq!(balances(&engine, 1), (0, 7));
    }
}
