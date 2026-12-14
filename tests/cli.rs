use std::process::Command;

#[test]
fn prints_balances_after_deposits() {
    let output = Command::new(env!("CARGO_BIN_EXE_payments-engine"))
        .arg("tests/data/deposits.csv")
        .output()
        .unwrap();

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "client,available,held,total,locked\n\
         1,1.1234,0.0000,1.1234,false\n\
         2,2.0000,0.0000,2.0000,false\n"
    );
}
