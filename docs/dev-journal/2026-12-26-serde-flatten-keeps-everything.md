# `serde(flatten)` keeps everything it doesn't know

**Symptom.** A request of 24 MB took 439 MB of the hub server's memory, and 20 at once ended it.

**Root cause.** With `#[serde(flatten)]`, serde first collects all fields it can't place, as values in memory. So a body
of small numbers in an unknown field grows many times over. `deny_unknown_fields` doesn't work together with `flatten`.

**Fix.** No `flatten` in what comes from others, and `deny_unknown_fields` everywhere in the protocol. A new field therefore
needs a new version of the protocol. Large bodies are also limited to three at a time.
