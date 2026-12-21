// Paper Writer adapter for the unofficial University of Münster thesis
// template by Florian Bohlken (MIT, https://github.com/Flibbo/uni-ms-tt).
//
// A project's `template.typ` holds ONE `config` dictionary and `main.typ` does
// `#show: thesis.with(..config)` (Issue 1 §6.1). This file maps our config
// keys onto the (patched, see `patches/`) upstream `document-setup`, adds the
// extra document parts and implements the Paper Writer hooks:
//
// - `config.front-matter`: on/off flag per document part, `toc-depth`,
//   `abstract-languages`.
// - `config.parts-before` / `config.parts-after`: part keys in reading order
//   before / after the main text (Document Settings › Document Parts).
//   Abstract and table of contents are always first (before), the
//   bibliography (`#bibliography(…)` in main.typ) always starts the parts
//   after; the appendix is after; acknowledgements, lists of figures/tables
//   and the declaration go on either side. Parts missing from both arrays use
//   their default side. Without both arrays (Issue 2 projects) the movable
//   parts follow the key order of `front-matter`, and the declaration goes to
//   the end while it is the last of them.
// - `config.abstract`: content (in `lang`) or a dictionary `(en: …, de: …)`;
//   one page per language in `abstract-languages` order.
// - `config.appendix`: content (`include "appendix.typ"`), numbered A, B, …
// - `config.body-font` / `body-size` / `citation-style`
// - `sys.inputs.tw-mode`: "final" (default) | "review" (line numbers, wider
//   right margin for comments)
// - `sys.inputs.tw-link-color`: "black" (print) | "accent"/"blue" (screen) | "#rrggbb"
// - `sys.inputs.tw-front-numbering`: "roman" (default, I, II, …; the main part
//   restarts at 1) | "arabic" (one running count)
// - labels (`markers.typ`): `<tw-front-matter-end>` on the first page of the
//   main part, `<tw-back-matter-start>` on the first page after it,
//   `<tw-part:KEY>` on the first page of every part, `<tw-field:KEY>` on every
//   rendered form value.
//
// Unknown config keys are ignored, so newer projects keep compiling.

#import "src/common.typ": code-header, cut-out, document-setup, hline
#import "src/styles.typ": hexa-counter, text-fonts
#import "declaration.typ": declaration
#import "markers.typ": back-matter-start, field, page-break, part-start

#let defaults = (
  variant: "master",
  lang: "en",
  title: none,
  author: none,
  email: none,
  matric: none,
  degree: auto,
  supervisor: none,
  first-assessor: none,
  second-assessor: none,
  university: "University of Münster",
  location: "Münster",
  submission: none,
  logo: auto,
  abstract: none,
  acknowledgements: none,
  appendix: none,
  front-matter: (:),
  parts-before: none,
  parts-after: none,
  body-font: auto,
  body-size: auto,
  citation-style: "ieee",
)

#let front-matter-defaults(variant) = (
  abstract: variant != "expose",
  abstract-languages: auto,
  toc: variant != "expose",
  toc-depth: 2,
  acknowledgements: false,
  list-of-figures: false,
  list-of-tables: false,
  bibliography: true,
  appendix: false,
  declaration: variant != "expose",
)

/// Parts that can go before or after the main text (`placement = "either"`).
#let either-parts = ("acknowledgements", "list-of-figures", "list-of-tables", "declaration")
/// Parts that can only go after it (and be reordered there).
#let after-parts = ("appendix",)
/// Movable parts that default to the side after the main text.
#let default-after = ("appendix", "declaration")

/// Issue 2 order: movable pages in the order of their keys in
/// `config.front-matter`, then the ones not mentioned there in default order.
#let front-matter-order(user) = {
  let order = user.keys().filter(k => k in either-parts)
  order + either-parts.filter(k => k not in order)
}

#let as-keys(v) = if v == none or v == auto { () } else if type(v) == str { (v,) } else { v }

/// `(before, after)`: the movable parts on each side, in reading order.
#let part-order(c, user-fm) = {
  if c.parts-before == none and c.parts-after == none {
    // Issue 2 projects: the declaration is at the end while it is last.
    let order = front-matter-order(user-fm)
    if order.last() == "declaration" {
      return (order.slice(0, -1), ("appendix", "declaration"))
    }
    return (order, ("appendix",))
  }
  let before = as-keys(c.parts-before).filter(k => k in either-parts).dedup()
  let after = as-keys(c.parts-after).filter(k => k in either-parts + after-parts and k not in before).dedup()
  for k in either-parts + after-parts {
    if k not in before and k not in after {
      if k in default-after { after.push(k) } else { before.push(k) }
    }
  }
  (before, after)
}

#let months = (
  en: ("January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"),
  de: ("Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"),
)

/// "February 14, 2027" / "14. Februar 2027". Strings and content pass through.
#let format-date(date, lang) = {
  let d = if date == none or date == auto { datetime.today() } else { date }
  if type(d) != datetime {
    d
  } else if lang == "de" {
    str(d.day()) + ". " + months.de.at(d.month() - 1) + " " + str(d.year())
  } else {
    months.en.at(d.month() - 1) + " " + str(d.day()) + ", " + str(d.year())
  }
}

#let default-degree(variant) = if variant == "bachelor" { "Bachelor of Science" } else { "Master of Science" }

/// The degree statement under the title.
#let type-statement(variant, degree, lang) = {
  let de = lang == "de"
  let bachelor-level = variant == "bachelor" or (variant == "expose" and degree.starts-with("Bachelor"))
  let kind = if bachelor-level {
    if de { "Bachelorarbeit" } else { "Bachelor's Thesis" }
  } else {
    if de { "Masterarbeit" } else { "Master's Thesis" }
  }
  if variant == "expose" {
    if de [#smallcaps[Exposé] \ zur #kind] else [#smallcaps[Exposé] \ for a #kind]
  } else if de {
    [#smallcaps(kind) \ zur Erlangung des akademischen Grades \ #smallcaps(field("degree", degree))]
  } else {
    [#smallcaps(kind) \ in partial fulfilment of the requirements for the degree of \ #smallcaps(field("degree", degree))]
  }
}

/// `auto` = the logo installed with this template (`extras/logo.svg`: the
/// official logo downloaded at install time, or a neutral placeholder).
/// Strings are paths inside this package; a project file comes in as content
/// (`image("figures/logo.svg")`, written by Title & Front Matter) and is
/// scaled to the logo width unless it sets its own.
#let resolve-logo(logo) = {
  if logo == auto {
    image("extras/logo.svg", width: 6cm)
  } else if logo == none {
    none
  } else if type(logo) == str or type(logo) == bytes {
    image(logo, width: 6cm)
  } else {
    block(width: 6cm, {
      set image(width: 100%)
      logo
    })
  }
}

#let link-fill(value) = {
  if value == none or value == "" or value == "default" {
    none
  } else if value == "black" or value == "print" {
    black
  } else if value == "blue" or value == "accent" or value == "screen" {
    rgb("#2F6BEB")
  } else if value.starts-with("#") {
    rgb(value)
  } else {
    none
  }
}

/// Abstract pages: `none`, one content, or an array (one page per language).
#let resolve-abstracts(abstract, languages, lang) = {
  if abstract == none {
    return none
  }
  if type(abstract) != dictionary {
    return abstract
  }
  let langs = if languages == auto or languages == none {
    (lang,)
  } else if type(languages) == str {
    (languages,)
  } else {
    languages
  }
  let pages = langs.filter(l => l in abstract and abstract.at(l) != none).map(l => text(lang: l, abstract.at(l)))
  if pages.len() == 0 { none } else { pages }
}

#let thesis(..args) = {
  assert(args.pos().len() == 1, message: "use as `#show: thesis.with(..config)`")
  let body = args.pos().first()
  let c = defaults + args.named()
  let variant = c.variant
  assert(variant in ("master", "bachelor", "expose"), message: "unknown variant: " + repr(variant))
  let lang = if c.lang == "de" { "de" } else { "en" }
  let de = lang == "de"
  let user-fm = if type(c.front-matter) == dictionary { c.front-matter } else { (:) }
  let fm = front-matter-defaults(variant) + user-fm
  let (before, after) = part-order(c, user-fm)
  let degree = if c.degree == auto or c.degree == none { default-degree(variant) } else { c.degree }
  let title = if c.title == none or c.title == "" { if de [Titel der Arbeit] else [Title of the thesis] } else { c.title }
  let author = if c.author == none or c.author == "" { if de [Name] else [Your Name] } else { c.author }
  let date = format-date(c.submission, lang)

  let mode = sys.inputs.at("tw-mode", default: "final")
  let review = mode == "review"
  let fill = link-fill(sys.inputs.at("tw-link-color", default: none))
  let front-numbering = if sys.inputs.at("tw-front-numbering", default: "roman") == "arabic" { "1" } else { "I" }
  let body-font = if c.body-font == auto or c.body-font == none {
    auto
  } else if type(c.body-font) == str {
    (c.body-font,) + text-fonts
  } else {
    c.body-font
  }
  let body-size = if c.body-size == auto or c.body-size == none {
    11pt
  } else if type(c.body-size) == length {
    c.body-size
  } else {
    c.body-size * 1pt
  }

  /// Whether a movable part renders at all.
  let shown(key) = {
    if key == "acknowledgements" { fm.acknowledgements and c.acknowledgements != none }
    else if key == "appendix" { fm.appendix and c.appendix != none }
    else { fm.at(key, default: false) == true }
  }

  /// One movable part, starting on a fresh odd page labelled `<tw-part:KEY>`.
  let part(key) = {
    if key == "acknowledgements" {
      part-start(key)
      heading(level: 1, numbering: none, outlined: false, if de [Danksagung] else [Acknowledgements])
      c.acknowledgements
    } else if key == "list-of-figures" {
      part-start(key)
      outline(title: if de [Abbildungsverzeichnis] else [List of Figures], target: figure.where(kind: image))
    } else if key == "list-of-tables" {
      part-start(key)
      outline(title: if de [Tabellenverzeichnis] else [List of Tables], target: figure.where(kind: table))
    } else if key == "declaration" {
      part-start(key)
      declaration(
        title: title,
        lang: lang,
        location: field("location", c.location),
        date: field("submission", date),
      )
    } else if key == "appendix" {
      part-start(key)
      counter(heading).update(0)
      set heading(numbering: (..n) => if n.pos().len() <= 2 { numbering("A.1", ..n) })
      c.appendix
    }
  }

  let extra-front-matter = {
    for key in before.filter(shown) { part(key) }
  }

  // The bibliography (`#bibliography(…)` in main.typ) is the first part after
  // the main text; it is hidden while `front-matter.bibliography` is off
  // (citations keep their numbers).
  let bibliography-shown = fm.bibliography == true
  let back-matter = {
    let keys = after.filter(shown)
    for (i, key) in keys.enumerate() {
      if i == 0 {
        // `<tw-back-matter-start>` goes with the bibliography when there is one.
        page-break
        context if not (bibliography-shown and query(bibliography).len() > 0) { back-matter-start() }
      }
      part(key)
    }
  }

  let main-part = {
    set par.line(numbering: "1") if review
    set page(margin: (top: 3cm, bottom: 4cm, left: 3cm, right: 5.5cm)) if review
    [#metadata("tw-front-matter-end") <tw-front-matter-end>]
    {
      show bibliography: it => if bibliography-shown {
        page-break
        back-matter-start()
        part-start("bibliography")
        it
      }
      body
    }
    back-matter
  }

  set document(title: if type(title) == str { title } else { none }, author: if type(author) == str { author } else { () })
  set bibliography(style: c.citation-style)
  show link: it => if fill == none { it } else { text(fill: fill, it) }
  show: document-setup.with(
    draw-title-page: true,
    draw-outline: fm.toc,
    draw-header: variant == "expose",
    outline-depth: fm.toc-depth,
    title: field("title", title),
    type: type-statement(variant, degree, lang),
    author: field("author", author),
    email: c.email,
    matric: field("matric", c.matric),
    supervisor: field("supervisor", c.supervisor),
    first-assesor: field("first-assessor", c.first-assessor),
    second-assesor: field("second-assessor", c.second-assessor),
    lang: lang,
    abstract: if fm.abstract { resolve-abstracts(c.abstract, fm.abstract-languages, lang) } else { none },
    location: field("location", c.location),
    date: field("submission", date),
    logo: field("logo", resolve-logo(c.logo)),
    front-matter: extra-front-matter,
    front-numbering: front-numbering,
    body-font: body-font,
    body-size: body-size,
  )
  main-part
}
