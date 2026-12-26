// Page text fixture (Issue 2b §B1): a justified paragraph with an italic
// word, two columns and a table.
#set page(width: 300pt, height: 400pt, margin: 20pt)
#set text(size: 10pt, hyphenate: false, font: "DM Sans")
#set par(justify: true)

Hello world. The quick brown fox jumps over the _lazy_ dog, and keeps running across the whole line until it wraps onto the next one.

#columns(2)[
  Left column alpha beta gamma delta epsilon zeta eta theta.
  #colbreak()
  Right column one two three four five six seven eight.
]

#table(columns: 2, [Cell A1], [Cell B1], [Cell A2], [Cell B2])
