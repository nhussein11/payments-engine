mod engine;

use std::error::Error;
use std::process::ExitCode;
use std::{env, io};

use csv::StringRecord;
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
        // Disputes and resolves may omit the empty amount and its comma.
        .flexible(true)
        .from_path(path)?;
    let headers = reader.headers()?.clone();

    let mut engine = Engine::default();
    for (index, record) in reader.records().enumerate() {
        let row = index + 1;
        let record = match record {
            Ok(record) => record,
            Err(error) if error.is_io_error() => return Err(error.into()),
            Err(error) => {
                eprintln!("row {row} skipped: {error}");
                continue;
            }
        };
        match parse_transaction(&record, &headers) {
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

fn parse_transaction(
    record: &StringRecord,
    headers: &StringRecord,
) -> Result<Transaction, Box<dyn Error>> {
    if record.len() > headers.len() {
        return Err("too many fields".into());
    }
    let row: Row = record.deserialize(Some(headers))?;
    let amount = || {
        let text = row.amount.as_deref();
        text.and_then(parse_amount).ok_or("invalid amount")
    };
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
        let headers = StringRecord::from(vec!["type", "client", "tx", "amount"]);
        let is_valid = |fields| parse_transaction(&StringRecord::from(fields), &headers).is_ok();

        assert!(is_valid(vec!["dispute", "1", "1"]));
        assert!(is_valid(vec!["dispute", "1", "1", ""]));
        assert!(!is_valid(vec!["deposit", "1", "1"]));
        assert!(!is_valid(vec!["deposit", "1", "1", "1", "000"]));
    }
}
