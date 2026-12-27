// Blank Typst: Paper Writer's built-in one-page template (also the offline
// fallback embedded in the app). Same contract as every template
// (Issue 1 §6.1, overview §5.2): `#show: thesis.with(..config)`.
// A plain letter page: the title and byline at the top left, then the text.
// No title page, no table of contents, no document parts.

#let defaults = (
  lang: "en",
  title: none,
  author: none,
  submission: none,
  body-font: auto,
  body-size: auto,
  citation-style: "ieee",
)

#let months = (
  en: ("January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"),
  de: ("Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"),
)

#let format-date(d, lang) = {
  let d = if d == none or d == auto { datetime.today() } else { d }
  if type(d) != datetime { d } else if lang == "de" {
    str(d.day()) + ". " + months.de.at(d.month() - 1) + " " + str(d.year())
  } else {
    months.en.at(d.month() - 1) + " " + str(d.day()) + ", " + str(d.year())
  }
}

/// A rendered form value, labelled `<tw-field:KEY>`.
#let field(key, value) = if value == none or value == auto { value } else { [#value#label("tw-field:" + key)] }

#let thesis(..args) = {
  assert(args.pos().len() == 1, message: "use as `#show: thesis.with(..config)`")
  let body = args.pos().first()
  let c = defaults + args.named()
  let lang = if c.lang == "de" { "de" } else { "en" }
  let de = lang == "de"
  let review = sys.inputs.at("tw-mode", default: "final") == "review"
  let link-color = sys.inputs.at("tw-link-color", default: none)
  let title = if c.title in (none, "") { if de [Titel] else [Title] } else { c.title }
  let byline = {
    let author = if c.author in (none, "") { none } else { field("author", c.author) }
    let date = if c.submission in (none, "") { none } else { field("submission", format-date(c.submission, lang)) }
    if author != none and date != none {
      [#author · #date]
    } else if author != none {
      author
    } else {
      date
    }
  }

  set document(title: if type(title) == str { title } else { none }, author: if type(c.author) == str { c.author } else { () })
  set page(
    paper: "a4",
    margin: if review { (top: 2.5cm, bottom: 3cm, left: 2.5cm, right: 5cm) } else { (x: 2.5cm, top: 2.5cm, bottom: 3cm) },
    numbering: "1",
  )
  set text(
    font: if c.body-font in (auto, none) { ("Libertinus Serif", "New Computer Modern") } else if type(c.body-font) == str { (c.body-font, "Libertinus Serif") } else { c.body-font },
    size: if c.body-size in (auto, none) { 11pt } else if type(c.body-size) == length { c.body-size } else { c.body-size * 1pt },
    lang: lang,
  )
  set par(justify: true, leading: .75em, spacing: 1.2em)
  set heading(numbering: none)
  set bibliography(style: c.citation-style)
  // A bibliography without citations would print only its title.
  show bibliography: it => if query(cite).len() > 0 { it }
  show heading: set block(above: 1.8em, below: 1em)
  show link: it => if link-color in ("black", "print") { text(fill: black, it) } else if link-color in ("blue", "accent", "screen") { text(fill: rgb("#2F6BEB"), it) } else { it }
  set par.line(numbering: "1") if review

  // Plain letter heading: left aligned, no title page, no date on the right.
  block(below: 1.6em, width: 100%)[
    #text(size: 1.6em, weight: "bold", field("title", title))
    #if byline != none [
      #v(0.25em)
      #text(size: .9em, fill: rgb("#6E6E73"), style: "italic", byline)
    ]
  ]
  body
}
