# Taking back an entry undid only half of it

**Symptom.** Taking back a bribe returned the nuyen, but the heat stayed lowered. Taking back a
rebuilt lifestyle left the character without one.

**Cause.** One action was written as two events, and only the last event of the ledger can be taken
back. The ledger doesn't know which events belong together.

**Fix.** An action that can be taken back is one event: `ReputationChanged` carries what it cost and
who helped, and `ItemAcquired` with a known id takes the place of that item.

**Follow-up.** Before sending several events for one action, check `stands_alone` in
`crates/core/src/ledger/accounts.rs`: if it accepts the last of them, the action can be halved.
