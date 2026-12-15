use std::fs;
use std::process::{Command, Output};

fn run(path: impl AsRef<std::ffi::OsStr>) -> Output {
    Command::new(env!("CARGO_BIN_EXE_payments-engine"))
        .arg(path)
        .output()
        .unwrap()
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap()
}

/// Each folder in tests/data/cases holds an input.csv and the expected.csv written by hand.
#[test]
fn every_case_prints_its_expected_balances() {
    let mut cases = 0;
    for entry in fs::read_dir("tests/data/cases").unwrap() {
        let case = entry.unwrap().path();
        let output = run(case.join("input.csv"));
        let expected = fs::read_to_string(case.join("expected.csv")).unwrap();

        assert!(output.status.success(), "{}", case.display());
        assert_eq!(text(output.stdout), expected, "{}", case.display());
        cases += 1;
    }
    assert!(cases > 0);
}

#[test]
fn reports_each_rejection() {
    let output = run("tests/data/cases/mixed/input.csv");

    assert_eq!(
        text(output.stderr),
        "row 5 rejected: transaction 5: insufficient funds\n\
         row 8 rejected: transaction 2: the client has no deposit with this ID\n\
         row 11 rejected: transaction 6: the account is locked\n"
    );
}

#[test]
fn reports_each_skipped_row() {
    let output = run("tests/data/cases/bad_rows/input.csv");

    let stderr = text(output.stderr);
    for row in 2..=7 {
        assert!(stderr.contains(&format!("row {row} skipped")), "{stderr}");
    }
    assert_eq!(stderr.lines().count(), 6, "{stderr}");
}

#[test]
fn wrong_header_fails_without_output() {
    let output = run("tests/data/wrong_header.csv");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        text(output.stderr),
        "error: the header must be type,client,tx,amount\n"
    );
}

#[test]
fn missing_file_fails_without_output() {
    let output = run("tests/data/missing.csv");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(text(output.stderr).starts_with("error: "));
}
