# Sheets had a page for each row of numbers

**Symptom:** the first PDF of a small character had 9 pages, that of a large one 57, with a few boxes
at the top of each.

**Cause:** in Typst, `height: 100%` inside a grid cell isn't the height of the row but of what is left
of the page, so each row of boxes filled one.

**Fix:** the border belongs to `grid.cell(stroke: …)`, which is as high as its row. See
`apps/desktop/src-tauri/src/pages/sheet.typ`.

**Also there:** rows must not be cut by the end of a page, but a row that is longer than a page has to
be. `layout.rs` marks rows with much text as `long`, and only those may be cut.
