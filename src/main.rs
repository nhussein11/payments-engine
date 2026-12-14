mod engine;

use std::error::Error;
use std::{env, io};

use rust_decimal::Decimal;
use serde::Deserialize;

use engine::{Action, Engine, Transaction};

const DECIMAL_PLACES: u32 = 4;

#[derive(Deserialize)]
struct Row {
    #[serde(rename = "type")]
    kind: Kind,
    client: u16,
    tx: u32,
    // Text, because the csv crate passes decimals through f64 and loses digits.
    amount: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Deposit,
    Withdrawal,
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = env::args_os()
        .nth(1)
        .ok_or("usage: payments-engine <transactions.csv>")?;
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)?;

    let mut engine = Engine::default();
    for row in reader.deserialize() {
        let row: Row = row?;
        let tx = row.tx;
        if let Err(rejection) = engine.apply(to_transaction(row)?) {
            eprintln!("transaction {tx} rejected: {rejection}");
        }
    }

    write_accounts(&engine, io::stdout())?;
    Ok(())
}

fn to_transaction(row: Row) -> Result<Transaction, &'static str> {
    let amount = row.amount.as_deref().and_then(parse_amount);
    let action = match row.kind {
        Kind::Deposit => Action::Deposit(amount.ok_or("invalid amount")?),
        Kind::Withdrawal => Action::Withdrawal(amount.ok_or("invalid amount")?),
    };
    Ok(Transaction {
        client: row.client,
        action,
    })
}

fn parse_amount(text: &str) -> Option<u64> {
    let amount = Decimal::from_str_exact(text).ok()?.normalize();
    let missing_places = DECIMAL_PLACES.checked_sub(amount.scale())?;
    u64::try_from(amount.mantissa() * 10_i128.pow(missing_places)).ok()
}

fn write_accounts(engine: &Engine, output: impl io::Write) -> csv::Result<()> {
    let decimal = |units| Decimal::from_i128_with_scale(units, DECIMAL_PLACES);
    let mut writer = csv::Writer::from_writer(output);
    writer.write_record(["client", "available", "held", "total", "locked"])?;
    for (client, account) in engine.accounts() {
        writer.serialize((
            client,
            decimal(account.available),
            decimal(account.held),
            decimal(account.total()),
            account.locked,
        ))?;
    }
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_amounts_exactly() {
        assert_eq!(parse_amount("1.5"), Some(15_000));
        assert_eq!(parse_amount("0.0001"), Some(1));
        assert_eq!(
            parse_amount("9007199254740.9931"),
            Some(90_071_992_547_409_931)
        );
        assert_eq!(parse_amount("1844674407370955.1615"), Some(u64::MAX));
    }

    #[test]
    fn rejects_invalid_amounts() {
        for text in ["", "abc", "-5", "1.23456", "1844674407370955.1616"] {
            assert_eq!(parse_amount(text), None, "{text}");
        }
    }
}
