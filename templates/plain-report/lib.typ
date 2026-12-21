// Plain Report: Paper Writer's built-in template (also the offline fallback
// embedded in the app). Same contract as every template (Issue 1 §6.1,
// overview §5.2): `#show: thesis.with(..config)`, `sys.inputs.tw-mode`
// final/review, `sys.inputs.tw-link-color` black/accent,
// `sys.inputs.tw-front-numbering` roman/arabic.
// `abstract` is content or a dictionary per language (`(en: …, de: …)`,
// pages in `front-matter.abstract-languages` order).
//
// Document parts: `front-matter.<key>` switches a part on/off;
// `parts-before` / `parts-after` order them around the main text. Abstract
// and table of contents are always first; the lists of figures/tables go on
// either side; the bibliography (`#bibliography(…)` in main.typ) always starts
// the parts after; the appendix (`config.appendix`, numbered A, B, …) is after.
//
// Labels: `<tw-front-matter-end>` right before the main text,
// `<tw-back-matter-start>` on the first page after it, `<tw-part:KEY>` on the
// first page of every part, `<tw-field:KEY>` on every rendered form value
// (on the value itself, so the layout doesn't change).

#let defaults = (
  kind: "Report",
  lang: "en",
  title: none,
  subtitle: none,
  author: none,
  email: none,
  university: none,
  submission: none,
  abstract: none,
  appendix: none,
  front-matter: (:),
  parts-before: none,
  parts-after: none,
  body-font: auto,
  body-size: auto,
  citation-style: "ieee",
)

#let front-matter-defaults = (
  abstract: true,
  abstract-languages: auto,
  toc: true,
  toc-depth: 2,
  list-of-figures: false,
  list-of-tables: false,
  bibliography: true,
  appendix: false,
)

/// Parts that can go before or after the main text.
#let either-parts = ("list-of-figures", "list-of-tables")
/// Parts that can only go after it.
#let after-parts = ("appendix",)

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

/// The first page of a document part, labelled `<tw-part:KEY>`.
#let part-start(key) = {
  pagebreak(weak: true)
  [#metadata(key)#label("tw-part:" + key)]
}

#let back-matter-start() = [#metadata("tw-back-matter-start") <tw-back-matter-start>]

#let as-keys(v) = if v == none or v == auto { () } else if type(v) == str { (v,) } else { v }

/// `(before, after)`: the movable parts on each side, in reading order.
#let part-order(c) = {
  let before = as-keys(c.parts-before).filter(k => k in either-parts).dedup()
  let after = as-keys(c.parts-after).filter(k => k in either-parts + after-parts and k not in before).dedup()
  for k in either-parts + after-parts {
    if k not in before and k not in after {
      if k in after-parts { after.push(k) } else { before.push(k) }
    }
  }
  (before, after)
}

#let thesis(..args) = {
  assert(args.pos().len() == 1, message: "use as `#show: thesis.with(..config)`")
  let body = args.pos().first()
  let c = defaults + args.named()
  let fm = front-matter-defaults + c.front-matter
  let lang = if c.lang == "de" { "de" } else { "en" }
  let de = lang == "de"
  let review = sys.inputs.at("tw-mode", default: "final") == "review"
  let link-color = sys.inputs.at("tw-link-color", default: none)
  let arabic-front = sys.inputs.at("tw-front-numbering", default: "roman") == "arabic"
  let abstract-langs = if fm.abstract-languages in (auto, none) { (lang,) } else if type(fm.abstract-languages) == str { (fm.abstract-languages,) } else { fm.abstract-languages }
  let abstracts = if c.abstract == none { () } else if type(c.abstract) == dictionary {
    abstract-langs.filter(l => l in c.abstract and c.abstract.at(l) != none).map(l => (l, c.abstract.at(l)))
  } else { ((lang, c.abstract),) }
  let title = if c.title in (none, "") { if de [Titel] else [Title] } else { c.title }
  let (before, after) = part-order(c)

  let shown(key) = if key == "appendix" { fm.appendix == true and c.appendix != none } else { fm.at(key, default: false) == true }
  let part(key) = {
    if key == "list-of-figures" {
      part-start(key)
      outline(title: if de [Abbildungsverzeichnis] else [List of Figures], target: figure.where(kind: image))
      pagebreak(weak: true)
    } else if key == "list-of-tables" {
      part-start(key)
      outline(title: if de [Tabellenverzeichnis] else [List of Tables], target: figure.where(kind: table))
      pagebreak(weak: true)
    } else if key == "appendix" {
      part-start(key)
      counter(heading).update(0)
      set heading(numbering: "A.1")
      c.appendix
    }
  }

  set document(title: if type(title) == str { title } else { none }, author: if type(c.author) == str { c.author } else { () })
  set page(
    paper: "a4",
    margin: if review { (top: 2.5cm, bottom: 3cm, left: 2.5cm, right: 5cm) } else { (x: 2.5cm, top: 2.5cm, bottom: 3cm) },
  )
  set text(
    font: if c.body-font in (auto, none) { ("Libertinus Serif", "New Computer Modern") } else if type(c.body-font) == str { (c.body-font, "Libertinus Serif") } else { c.body-font },
    size: if c.body-size in (auto, none) { 11pt } else if type(c.body-size) == length { c.body-size } else { c.body-size * 1pt },
    lang: lang,
  )
  set par(justify: true, leading: .75em, spacing: 1.2em)
  set heading(numbering: none)
  set bibliography(style: c.citation-style)
  show heading.where(level: 1): set text(size: 1.4em)
  show heading: set block(above: 1.8em, below: 1em)
  show raw: set text(font: ("FreeMono", "New Computer Modern Mono"))
  show link: it => if link-color in ("black", "print") { text(fill: black, it) } else if link-color in ("blue", "accent", "screen") { text(fill: rgb("#2F6BEB"), it) } else { it }

  // Title page
  page(numbering: none, align(center + horizon)[
    #text(size: 1.1em, smallcaps(c.kind))
    #v(1.5em)
    #text(size: 2em, weight: "bold", field("title", title))
    #if c.subtitle not in (none, "") { v(.6em); text(size: 1.3em, field("subtitle", c.subtitle)) }
    #v(3em)
    #text(size: 1.2em, field("author", if c.author in (none, "") [Author] else { c.author }))
    #if c.email not in (none, "") { linebreak(); field("email", raw(c.email)) }
    #v(2em)
    #if c.university not in (none, "") { field("university", c.university); linebreak() }
    #field("submission", format-date(c.submission, lang))
  ])

  set page(numbering: if arabic-front { "1" } else { "i" })
  counter(page).update(if arabic-front { 2 } else { 1 })
  if fm.abstract and abstracts.len() > 0 {
    part-start("abstract")
    for (l, a) in abstracts {
      set text(lang: l)
      heading(level: 1, outlined: false, if l == "de" [Zusammenfassung] else [Abstract])
      a
      pagebreak(weak: true)
    }
  }
  if fm.toc {
    part-start("toc")
    outline(depth: fm.toc-depth)
    pagebreak(weak: true)
  }
  for key in before.filter(shown) { part(key) }

  pagebreak(weak: true)
  set page(numbering: "1")
  if not arabic-front { counter(page).update(1) }
  set heading(numbering: "1.1")
  set par.line(numbering: "1") if review
  [#metadata("tw-front-matter-end") <tw-front-matter-end>]
  {
    // The bibliography is hidden while `front-matter.bibliography` is off. It
    // follows the last chapter without a page break (its labels mark the page
    // where it starts).
    show bibliography: it => if fm.bibliography == true {
      back-matter-start()
      [#metadata("bibliography") <tw-part:bibliography>]
      it
    }
    body
  }
  for (i, key) in after.filter(shown).enumerate() {
    if i == 0 {
      pagebreak(weak: true)
      context if not (fm.bibliography == true and query(bibliography).len() > 0) { back-matter-start() }
    }
    part(key)
  }
}
