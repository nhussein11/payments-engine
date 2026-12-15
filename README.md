# payments-engine

A toy payments engine. It reads transactions from a CSV file, applies them to client accounts, and writes the final balances as CSV to stdout.

Design decisions, limits, and scaling are in [DECISIONS.md](DECISIONS.md).

## Build, run, test

```bash
cargo build --release
cargo run -- transactions.csv > accounts.csv
cargo test
```

Messages about skipped rows and rejected transactions go to stderr, so stdout holds only the CSV. Errors that stop the program (a missing file, a failed read, a header other than `type,client,tx,amount`) print `error: ...`, print no balances, and exit with code 1.

## Assumptions

- Only deposits can be disputed. A dispute on a withdrawal is rejected.
- A dispute holds the full deposit amount, even if the client already spent it. `available` (the money the client can withdraw) can then be negative: the client owes that money.
- A dispute, resolve, or chargeback is rejected if the deposit does not exist, belongs to another client, is already disputed (for a dispute), or is not disputed (for a resolve or chargeback). A resolved deposit can be disputed again.
- A chargeback locks the account. A locked account rejects every later transaction, including resolves and chargebacks of other open disputes.
- A deposit that reuses the ID of a stored deposit is rejected. Withdrawal IDs are not stored, so duplicates among them are not detected.
- Rows with a parse error, a missing or negative amount, a non-zero digit after the fourth decimal place, or too many fields are skipped. The amount column of a dispute, resolve, or chargeback is ignored.
- Every valid row creates the client's account, even if the transaction is rejected.
- The header must be `type,client,tx,amount`, and transaction types are lowercase.

## How I know it is correct

- Unit tests in `src/engine.rs` apply short transaction sequences to the engine and check balances and rejections: double disputes, disputes from another client, disputes on withdrawals, negative balances, and locked accounts.
- Unit tests in `src/main.rs` cover amount parsing and the number of fields.
- `tests/cli.rs` runs the binary on each case in `tests/data/cases/` and compares stdout with its `expected.csv`. The small cases' expected outputs are written by hand. Other tests check stderr and the exit code.
- I added 12 deliberate bugs to the rules, one at a time. The unit tests and the cases each caught all 12.
- Five larger cases (`many_*`, 600 to 1,000 rows each) have expected outputs from an independent reference model that I wrote in Python. It is not part of this crate.
- Amounts are integers in units of 0.0001, so arithmetic is exact. Amounts are `u64`, so a negative amount cannot reach the engine. Balances are `i128`, and they cannot overflow: at most 2^32 unique deposits of less than 2^64 units each sum to less than 2^96.

## AI disclosure

I built this with Claude Code (Claude Opus 5.5, and Claude Fable 5.2 for the final cleanup). Claude explained the problem, questioned my decisions, and wrote the code one requirement at a time. I made each decision first, and explained each part of the code back before the next one. Claude and OpenAI Codex reviewed the design and the final code in read-only mode. Gemini, through the agy CLI, reviewed the wording of this README and `DECISIONS.md`. The transcript of the main session is provided separately.
