mod engine;

use std::error::Error;
use std::process::ExitCode;
use std::{env, io};

use csv::StringRecord;
use rust_decimal::Decimal;
use serde::Deserialize;

use engine::{Action, Engine, Transaction};

const DECIMAL_PLACES: u32 = 4;
const HEADER: [&str; 4] = ["type", "client", "tx", "amount"];

#[derive(Deserialize)]
struct Row<'a> {
    #[serde(rename = "type")]
    kind: Kind,
    client: u16,
    tx: u32,
    // Text, because the csv crate passes decimals through f64 and loses digits.
    // Default, because disputes, resolves, and chargebacks may omit the amount and its comma.
    #[serde(default)]
    amount: Option<&'a str>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Deposit,
    Withdrawal,
    Dispute,
    Resolve,
    Chargeback,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Skips bad rows, but stops on a failed read: partial balances would look final.
fn run() -> Result<(), Box<dyn Error>> {
    let path = env::args_os()
        .nth(1)
        .ok_or("usage: payments-engine <transactions.csv>")?;
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        // Allows rows with three fields: see `Row::amount`.
        .flexible(true)
        .from_path(path)?;
    if !reader.headers()?.iter().eq(HEADER) {
        return Err(format!("the header must be {}", HEADER.join(",")).into());
    }

    let mut engine = Engine::default();
    let mut record = StringRecord::new();
    for row in 1_u64.. {
        match reader.read_record(&mut record) {
            Ok(true) => {}
            Ok(false) => break,
            Err(error) if error.is_io_error() => return Err(error.into()),
            Err(error) => {
                eprintln!("row {row} skipped: {error}");
                continue;
            }
        }
        match parse_transaction(&record) {
            Err(error) => eprintln!("row {row} skipped: {error}"),
            Ok(transaction) => {
                let tx = transaction.tx;
                if let Err(rejection) = engine.apply(transaction) {
                    eprintln!("row {row} rejected: transaction {tx}: {rejection}");
                }
            }
        }
    }

    write_accounts(&engine, io::stdout())?;
    Ok(())
}

fn parse_transaction(record: &StringRecord) -> Result<Transaction, Box<dyn Error>> {
    if record.len() > HEADER.len() {
        return Err("too many fields".into());
    }
    let row: Row = record.deserialize(None)?;
    let amount = || row.amount.and_then(parse_amount).ok_or("invalid amount");
    let action = match row.kind {
        Kind::Deposit => Action::Deposit(amount()?),
        Kind::Withdrawal => Action::Withdrawal(amount()?),
        Kind::Dispute => Action::Dispute,
        Kind::Resolve => Action::Resolve,
        Kind::Chargeback => Action::Chargeback,
    };
    Ok(Transaction {
        client: row.client,
        tx: row.tx,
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
        assert_eq!(parse_amount("1.23450"), Some(12_345));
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

    #[test]
    fn checks_the_number_of_fields() {
        let is_valid = |fields| parse_transaction(&StringRecord::from(fields)).is_ok();

        assert!(is_valid(vec!["dispute", "1", "1"]));
        assert!(is_valid(vec!["dispute", "1", "1", ""]));
        assert!(!is_valid(vec!["deposit", "1", "1"]));
        assert!(!is_valid(vec!["deposit", "1", "1", "1", "000"]));
    }
}
