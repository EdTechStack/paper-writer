#let thesis(config, body) = {
  align(center, text(22pt, config.title))
  v(2em)
  align(center, config.author)
  pagebreak()
  body
}
