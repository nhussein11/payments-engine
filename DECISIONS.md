# Decisions

| Decision | Alternatives | Reason |
|---|---|---|
| Two files: `engine.rs` holds the rules and does no I/O; `main.rs` reads CSV, reports, and writes. | Everything in `main.rs`. | Each rule is tested directly with a few transactions, without files or a process. |
| One pass that stores every deposit. | Two passes: find disputed IDs first, then store only those deposits. | Two passes cannot read a stream, and they count a duplicate deposit twice when nobody disputes it. |
| Amounts are `u64` units of 0.0001; balances are `i128`. The amount is read as text. | `f64`; `rust_decimal` everywhere; deserializing straight into a decimal. | Exact arithmetic, no negative amounts by type, no overflow (see README). The csv crate passed decimals through `f64`: `9007199254740.9931` became `9007199254740.992`. |
| Only deposits can be disputed. | The literal rules on withdrawals; reversing the withdrawal. | The literal rules take the money from the client twice. A reversal needs a second set of rules that the assignment does not describe. |
| A locked account rejects everything. | Still process open disputes. | "Immediately frozen" has no exceptions, and a person must review the account. Cost: other open disputes stay held. A person would unlock the account through a separate operation, which must not resolve deposits that were charged back. |
| A dispute can make `available` negative. | Reject it; hold only what is left. | The negative balance records the debt. The other options lose it. |
| Bad rows are skipped with a message, exit code 0. A failed read or a wrong header prints no balances, exit code 1. | Stop at the first bad row; print partial balances; ignore letter case in the header. | One bad row should not hide the rest of the file. Partial balances look like final ones. A file that cannot be read at all should fail loudly. |
| A deposit's dispute state is a `bool`. | Normal, disputed, charged back. | The lock already rejects any row that could touch a charged-back deposit. |

## Limits

- Memory grows with the number of deposits: 10 million deposits used 841 MB. Rows are streamed: the same file with 3 clients used 1.9 MB before deposits were stored.
- Time grows linearly with the number of rows. On a laptop, 40 million rows (1.27 GB) took 15.7 s, about 2.5 million rows per second.

## Scaling to many concurrent streams

The engine has no I/O, so a server would call the same `apply` method. Accounts are independent, so the state can be split by client: each worker owns a set of clients and their deposits, and receives their transactions in order through a channel. Rows for one client must go through one worker, or two streams could change one balance at the same time. Order between streams is still undefined: a dispute that arrives before its deposit on another stream is rejected. Deposits would move to a disk-backed store, keyed by client and transaction ID.

## With more time

- Store deposits on disk, or drop deposits that can no longer be disputed, if the partner defines a dispute window.
- Add a property test: for random transaction sequences, `total` equals the deposits minus the withdrawals and chargebacks.
