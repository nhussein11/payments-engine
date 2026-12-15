# Decisions

## Design

- **The rules are separate from input and output.** `engine.rs` holds the account rules and never reads or prints anything. `main.rs` reads the CSV, reports problems, and writes the result.
  - Why: each rule can be tested with a few transactions, without files.
  - Considered: one file. Every test would then need a CSV file and a process.
- **The input is read once, and every deposit is stored.** A dispute gives no amount, so the program must keep each deposit's client and amount.
  - Considered: reading the file twice, to store only the deposits that are disputed later. That cannot work on a stream.
- **Money is exact.** Amounts are whole numbers of 0.0001 units (`u64`), and balances are `i128`.
  - Why: no rounding errors, a negative amount cannot reach the rules, and a balance cannot overflow (see the README).
  - The amount is read as text first. The csv crate converts decimals through `f64`, which changed `9007199254740.9931` to `9007199254740.992`.

## Cases the assignment leaves open

- **Only deposits can be disputed.** A dispute holds money that came in. On a withdrawal, the same rules would take the money from the client a second time.
- **A dispute can make `available` negative.** Example: deposit 5, withdraw 3, then dispute the deposit. The result is `available` −3 and `held` 5. The negative balance records what the client owes. Rejecting the dispute would lose that information.
- **A chargeback locks the account, and a locked account rejects every later transaction,** including resolves and chargebacks of other open disputes. The assignment says "immediately frozen", with no exceptions.
  - Cost: money in those disputes stays held until a person reviews the account.
- **A resolved deposit can be disputed again.** A resolve makes the deposit normal again. Disputes only move money between `available` and `held`, so they cannot create money.
- **A client cannot dispute, resolve, or charge back another client's deposit.** Otherwise, one client could lock another client's account.
- **Every valid row creates the client's account,** even when the transaction is rejected. The assignment says to create a record when a client does not exist.
- **A deposit that reuses the ID of an earlier accepted deposit is rejected.**
- **A deposit is either disputed or not.** A third state, "charged back", is not needed: the lock already rejects every row that could refer to that deposit.

## Errors

- **A bad row is skipped** with a message on stderr, and the program continues with exit code 0. One bad row should not hide the rest of the file.
- **A missing file, a failed read, or a wrong header stops the program** with a message, no balances, and exit code 1. Partial balances would look like final ones.

## Limits

- Memory grows with the number of deposits: 10 million deposits used 841 MB. Without storing deposits, the same file used 1.9 MB, because the rows are streamed.
- Time grows in a straight line with the number of rows: 40 million rows (1.27 GB) took 15.7 s on a laptop, about 2.5 million rows per second.

## Scaling to many concurrent streams

- The rules in `engine.rs` would stay the same. Only the place where deposits are stored would change: a disk-backed store, keyed by client and transaction ID.
- Clients would be split across workers. Each worker would own the accounts and deposits of its clients, and receive their transactions in order through a channel. Two streams could then never change one balance at the same time.
- Order between streams would still be undefined: a dispute that arrives before its deposit, on another stream, would be rejected.

## With more time

- Store deposits on disk, or forget deposits that can no longer be disputed, if disputes had a time limit.
