use std::process::{Command, Output};

fn run(path: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_payments-engine"))
        .arg(path)
        .output()
        .unwrap()
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap()
}

#[test]
fn prints_final_balances_and_reports_rejections() {
    let output = run("tests/data/transactions.csv");

    assert!(output.status.success());
    assert_eq!(
        text(output.stdout),
        "client,available,held,total,locked\n\
         1,0.6234,0.0000,0.6234,false\n\
         2,0.0000,0.0000,0.0000,true\n"
    );
    assert_eq!(
        text(output.stderr),
        "row 5 rejected: transaction 5: insufficient funds\n\
         row 8 rejected: transaction 2: the client has no deposit with this ID\n\
         row 11 rejected: transaction 6: the account is locked\n"
    );
}

#[test]
fn skips_bad_rows_and_reports_each_one() {
    let output = run("tests/data/bad_rows.csv");

    assert!(output.status.success());
    assert_eq!(
        text(output.stdout),
        "client,available,held,total,locked\n\
         1,7.5000,0.0000,7.5000,false\n"
    );
    let stderr = text(output.stderr);
    for row in 2..=7 {
        assert!(stderr.contains(&format!("row {row} skipped")), "{stderr}");
    }
    assert_eq!(stderr.lines().count(), 6, "{stderr}");
}

#[test]
fn missing_file_fails_without_output() {
    let output = run("tests/data/missing.csv");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(text(output.stderr).starts_with("error: "));
}
