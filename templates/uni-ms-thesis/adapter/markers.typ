// Paper Writer markers (Issue 2b §B7/§B8; overview §5.2). Shared by the
// adapter files; the engine reports their positions in `DocumentInfo.markers`.
//
// - `field(key, value)`: a rendered form value, labelled `<tw-field:KEY>`
//   (`KEY` = `[[fields]] key` in template.toml). The label sits on the value
//   itself (no box), so line breaking and spacing are exactly as without it.
//   Wrap at the place of rendering; code that needs the plain string (PDF
//   metadata, `str` functions) keeps using the unwrapped value.
// - `part-start(key)`: the first page of a document part, labelled
//   `<tw-part:KEY>` (`KEY` = `[[front_matter]] key`). Breaks to the next odd
//   page first, like a chapter heading does, so the label lands on the part's
//   first page (the heading's own weak break then does nothing).
// - `back-matter-start()`: `<tw-back-matter-start>` on the first page after
//   the main text (emitted once, right before the first part after it).

#let field(key, value) = {
  if value == none or value == auto {
    value
  } else {
    [#value#label("tw-field:" + key)]
  }
}

#let page-break = {
  set page(numbering: none)
  pagebreak(weak: true, to: "odd")
}

#let part-start(key) = {
  page-break
  [#metadata(key)#label("tw-part:" + key)]
}

#let back-matter-start() = [#metadata("tw-back-matter-start") <tw-back-matter-start>]
