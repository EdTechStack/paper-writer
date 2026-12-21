// Paper Writer change marks (rendered diff, supervisor review). Injected by the
// app next to the project's own files; never part of the project. Values: Paper 05A.
#let tw-ins-color = rgb("#248A3D")
#let tw-del-color = rgb("#FF3B30").transparentize(15%)
#let tw-bar-color = rgb("#34C759")
#let tw-tag-fill = rgb("#E8F6EC")

/// Inserted words: green text, thin underline 2pt below the baseline.
#let tw-ins(body) = underline(stroke: 0.75pt + tw-ins-color, offset: 2pt, text(fill: tw-ins-color, body))

/// Deleted words (re-inserted from the base): red strikethrough.
#let tw-del(body) = strike(stroke: 0.75pt + tw-del-color, text(fill: tw-del-color, body))

#let tw-tag(label, fill: tw-tag-fill, color: tw-ins-color) = box(
  fill: fill,
  radius: 2.6pt,
  inset: (x: 3.4pt, y: 1.7pt),
  text(font: ("Geist Mono", "DejaVu Sans Mono"), size: 6.75pt, tracking: 0.06em, fill: color, weight: "regular", label),
)

/// A new or changed block (table, figure, equation, code): green bar in the left
/// margin and a "NEW" tag in the right margin.
#let tw-changed(body) = block(
  width: 100%,
  stroke: (left: (paint: tw-bar-color, thickness: 2.25pt, cap: "round")),
  outset: (left: 10pt, y: 4pt),
  {
    place(top + left, dx: 100% + 12pt, tw-tag[NEW])
    body
  },
)

/// A block that no longer exists in the target ("Table removed: …").
#let tw-removed-block(description) = block(
  width: 100%,
  stroke: (left: (paint: tw-del-color, thickness: 2.25pt, cap: "round")),
  outset: (left: 10pt, y: 3pt),
  {
    place(top + left, dx: 100% + 12pt, tw-tag(fill: rgb("#FDECEA"), color: tw-del-color)[REMOVED])
    text(size: 0.85em, style: "italic", fill: tw-del-color, description)
  },
)
