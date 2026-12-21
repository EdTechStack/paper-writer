---
title: "Typst basics"
description: "The Typst markup you need for a thesis: headings, chapters, citations, figures and math."
readingTime: 4
---

# Typst basics

Typst is a modern typesetting language: short markup, fast compiles, no package manager to set up.
Paper Writer writes a normal Typst project — `main.typ` includes the chapter files and the template.

You do not need to know Typst to start. The template already sets the page, fonts and title page.
This page lists the markup you will reach for most often.

## Headings, text and lists

```typst
= Introduction          // level 1 heading (a chapter)
== Background           // level 2 heading
=== Related work        // level 3 heading

*Bold text*  _Italic text_  `inline code`

- first item
- second item
  - nested item

+ first numbered item
+ second numbered item
```

## Chapters and files

Each chapter is its own `.typ` file. `main.typ` includes them in order:

```typst
#include "chapters/01-introduction.typ"
#include "chapters/02-background.typ"
```

Create a chapter from the outline (**＋ New chapter**) instead of editing includes by hand.

## Citations

Every paper in the library has a cite key. Type `@` in the editor and pick a paper:

```typst
Retrieval-augmented generation combines a retriever with a generator @levi2024adaptive.
```

Several keys in one bracket: `@levi2024adaptive @okafor2023grounding`. The bibliography is generated
from `refs.bib`; the template places it.

## Figures and tables

```typst
#figure(
  image("figures/architecture.png", width: 80%),
  caption: [Overview of the pipeline.],
) <fig:architecture>

See @fig:architecture for the overview.

#figure(
  table(
    columns: (1fr, 1fr),
    [Setting], [Value],
    [Retriever], [Dense],
    [Top-k], [5],
  ),
  caption: [Retrieval settings.],
) <tab:settings>
```

Put the file in `figures/` (drag it into the folder pane) and keep a label such as
`<fig:architecture>` so you can reference it.

## Math, footnotes and references

```typst
Inline math $a^2 + b^2 = c^2$.

$ sum_(i=1)^n i = (n (n + 1)) / 2 $

A footnote#footnote[Checked against the 2024 edition.].
```

Labels and references work for headings and figures:

```typst
== Methods <sec:methods>

As described in @sec:methods, ...
```

## Page breaks and spacing

```typst
#pagebreak()
#v(1em)
#align(center)[Centered line]
```

## Comments

```typst
// This line is a comment and does not appear in the PDF.
```

## Where to learn more

The full reference is at [typst.app/docs](https://typst.app/docs/). The app's **Help › Typst
Basics** sheet has the same quick reference while you write.
