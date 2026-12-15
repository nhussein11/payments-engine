use std::process::Command;

#[test]
fn prints_final_balances_and_reports_rejections() {
    let output = Command::new(env!("CARGO_BIN_EXE_payments-engine"))
        .arg("tests/data/transactions.csv")
        .output()
        .unwrap();

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "client,available,held,total,locked\n\
         1,0.6234,0.0000,0.6234,false\n\
         2,0.0000,0.0000,0.0000,true\n"
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "transaction 5 rejected: insufficient funds\n\
         transaction 2 rejected: the client has no deposit with this ID\n\
         transaction 6 rejected: the account is locked\n"
    );
}
