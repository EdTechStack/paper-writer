// Template settings for this project: one `config` dictionary.
// Edited by Title & Front Matter (or by hand); `main.typ` applies it.
// Template: Uni Münster 0.1.0+tw.1 (unofficial community template by Florian Bohlken, MIT)
#import "@tw/uni-ms-thesis:0.1.0": thesis

#let config = (
  variant: "master",
  lang: "en",
  title: "When to Retrieve: Adaptive Retrieval for Grounded Language Generation",
  author: "Lena Hoffmann",
  email: "l.hoffmann@uni-muenster.de",
  matric: "512347",
  degree: "Master of Science",
  supervisor: "Prof. Dr. Anna Weber",
  first-assessor: "Prof. Dr. Anna Weber",
  second-assessor: "Dr. Jonas Brandt",
  university: "University of Münster",
  location: "Münster",
  submission: datetime(year: 2027, month: 2, day: 14),
  logo: auto,
  abstract: (en: include "abstract.typ", de: include "abstract-de.typ"),
  acknowledgements: include "acknowledgements.typ",
  front-matter: (
    abstract: true,
    abstract-languages: ("en", "de"),
    toc: true,
    toc-depth: 2,
    // Movable pages, in this order (the declaration stays at the end while it is last).
    acknowledgements: true,
    list-of-figures: true,
    list-of-tables: false,
    declaration: true,
  ),
  body-font: "New Computer Modern",
  body-size: 11,
  citation-style: "ieee",
)
