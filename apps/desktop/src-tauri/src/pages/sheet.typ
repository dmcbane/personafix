// How sheets look on paper. All text comes from data.json, and is never read as Typst.
#let data = json("data.json")
#let dim = luma(95)
#let line-color = luma(190)
#let accent = rgb("#1d5c4b")

#set document(title: data.documents.at(0).title)
#set text(font: data.fonts, size: 8.5pt, lang: data.language.split("-").at(0), hyphenate: false)
#set par(leading: 0.5em, spacing: 0.7em)

#let small(it) = text(size: 7pt, fill: dim, it)

#let width(column) = if "points" in column.width { column.width.points * 1pt } else { column.width.share * 1fr }

#let place-of(column) = if column.number { right } else { left }

// Each row is a cell of its own, so that a page never ends inside one.
#let rows(it, title: "") = {
  let widths = it.columns.map(width)
  let line(cells, ..args) = grid(columns: widths, column-gutter: 0pt, inset: (x: 3pt), ..args, ..cells)
  let entry(row) = {
    line(row.cells.enumerate().map(((i, cell)) => {
      let inside = if i == 0 { h(row.depth * 8pt) + cell } else { cell }
      align(place-of(it.columns.at(i)), inside)
    }))
    if row.details.len() > 0 {
      v(-0.35em)
      pad(left: 8pt + row.depth * 8pt, right: 2pt, small(row.details.join("\n")))
    }
  }
  table(
    columns: 1fr,
    stroke: none,
    inset: (x: 0pt, y: 2.2pt),
    table.header(
      repeat: true,
      if title != "" { text(weight: "bold", title) + v(0.1em) } + block(stroke: (bottom: 0.6pt + accent), inset: (bottom: 2pt), line(
        it.columns.map(c => align(place-of(c) + bottom, text(size: 7pt, weight: "bold", fill: accent, c.label))),
      )),
    ),
    ..it.rows.enumerate().map(((i, row)) => table.cell(
      fill: if calc.odd(i) { luma(245) },
      block(width: 100%, breakable: row.long, entry(row)),
    )),
  )
}

#let stats(it) = grid(
  columns: (1fr,) * it.columns,
  gutter: 3pt,
  inset: 3pt,
  ..it.stats.map(s => grid.cell(
    stroke: 0.4pt + line-color,
    x: s.x,
    y: s.y,
    colspan: s.columns,
    block(width: 100%, breakable: s.long, {
      small(s.label)
      linebreak()
      text(weight: "bold", size: 9.5pt, s.value)
      if s.note != "" { h(3pt) + small("(" + s.note + ")") }
    }),
  )),
)

#let monitor(m) = block(breakable: m.boxes > 60, width: 100%, {
  text(weight: "bold", m.label)
  if m.note != "" { h(4pt) + small(m.note) }
  linebreak()
  for start in range(0, m.boxes, step: m.line) {
    let end = calc.min(start + m.line, m.boxes)
    for n in range(start, end) {
      box(width: 11pt, height: 11pt, stroke: 0.5pt, fill: if n < m.filled { luma(120) }, baseline: 2pt)
      h(1.5pt)
    }
    h(5pt, weak: false)
  }
})

#let picture(p, height: 45mm) = block(breakable: false, {
  image("pictures/" + str(p.portrait), height: height, width: 100%, fit: "contain")
  if p.caption != "" { align(center, small(p.caption)) }
})

#let show-block(it) = {
  if it.kind == "stats" { stats(it) }
  else if it.kind == "table" { rows(it, title: it.at("title", default: "")) }
  else if it.kind == "halves" {
    if it.title != "" { block(sticky: true, text(weight: "bold", it.title)) }
    for (left, right) in it.pieces {
      grid(columns: (1fr, 1fr), column-gutter: 12pt, rows(left), if right.rows.len() > 0 { rows(right) })
    }
  }
  else if it.kind == "text" {
    if it.title != "" { block(sticky: true, above: 1em, below: 0.5em, text(weight: "bold", it.title)) }
    block(it.text)
  }
  else if it.kind == "monitors" { grid(columns: (1fr, 1fr), gutter: 8pt, ..it.all.map(monitor)) }
  else if it.kind == "pictures" { grid(columns: (1fr,) * 4, gutter: 8pt, ..it.all.map(p => picture(p, height: 38mm))) }
  else if it.kind == "group" {
    block(sticky: true, above: 1.1em, below: 0.6em, text(size: 9.5pt, weight: "bold", it.title))
    block(stroke: (left: 1.2pt + line-color), inset: (left: 6pt), width: 100%, {
      for inside in it.blocks { show-block(inside) }
    })
  }
}

#let heading-of(title) = block(sticky: true, above: 1.3em, below: 0.6em, width: 100%, fill: accent, inset: (x: 4pt, y: 3pt), text(fill: white, weight: "bold", size: 9pt, title))

#let sheet(doc) = {
  block(text(size: 17pt, weight: "bold", doc.title))
  v(0.1em)
  text(fill: dim, doc.subtitle)
  let portrait = none
  for section in doc.sections {
    if section.id == "portrait" {
      portrait = section.blocks.at(0).all.at(0)
      continue
    }
    if section.title != "" { heading-of(section.title) }
    let blocks = section.blocks
    if portrait != none and blocks.len() > 0 {
      grid(columns: (1fr, 36mm), column-gutter: 8pt, show-block(blocks.at(0)), picture(portrait))
      portrait = none
      blocks = blocks.slice(1)
    }
    for it in blocks { show-block(it) }
  }
  if portrait != none { picture(portrait, height: 80mm) }
}

#for (i, doc) in data.documents.enumerate() {
  if i > 0 { counter(page).update(0) }
  page(
    paper: data.paper,
    margin: (x: 14mm, top: 12mm, bottom: 14mm),
    footer: context small(grid(columns: (1fr, auto), doc.short, counter(page).display())),
    sheet(doc),
  )
}
