// A template with Paper Writer markers (Issue 2b §B7–§B9): labelled field
// values, a metadata field pair, part labels and the front/back matter labels.
#let field(key, value) = [#box(value)#label("tw-field:" + key)]

#let thesis(config, body) = {
  set page(width: 300pt, height: 400pt, margin: 30pt)
  set text(size: 10pt)
  align(center, text(18pt, field("title", config.title)))
  v(1em)
  [Supervisor: ]
  field("supervisor", config.supervisor)
  linebreak()
  [First assessor: ]
  field("first-assessor", config.first-assessor)
  linebreak()
  [Second assessor: ]
  metadata("tw-field-start:second-assessor")
  config.second-assessor
  metadata("tw-field-end:second-assessor")
  pagebreak()
  [#heading(outlined: false)[Abstract] <tw-part:abstract>]
  [Short abstract words here.]
  pagebreak()
  [#metadata(none) <tw-front-matter-end>]
  body
  pagebreak()
  [#metadata(none) <tw-back-matter-start>]
  [#heading(outlined: false)[Declaration] <tw-part:declaration>]
  [I declare that I wrote this alone. Supervised by ]
  field("supervisor", config.supervisor)
}
