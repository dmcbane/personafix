# Chummer 5 import: duplicate element and silently wrong values

**Symptom.** Importing any real `.chum5` file failed with ``duplicate field `priorityskills` ``.
With that fixed, characters imported with attributes too low and no priorities, and no error.

**Root cause.**
- Chummer5a writes `<priorityskills>` twice: the priority value (`B,3`), then the list of skills
  granted by the magic talent (`Character.cs`, save routine).
- `<base>` and `<karma>` are points bought *on top of* `<metatypemin>`; the importer ignored the minimum.
- Priorities are saved as `letter,value`; the importer matched only a bare letter.
- The only test using a real file was `#[ignore]`d and used a path relative to the wrong directory.

**Fix.** Both elements are read and the first non-empty value wins (needs quick-xml's
`overlapped-lists` feature). Attribute total is `metatypemin + base + karma`, checked against
Chummer's `<totalvalue>` for unaugmented attributes in its 34 test characters.

**Follow-up.** The `.chum5` *exporter* does not write `<metatypemin>`, and only the five core
metatypes are supported. Run `cargo test -- --include-ignored` whenever `vendor/` is present.
