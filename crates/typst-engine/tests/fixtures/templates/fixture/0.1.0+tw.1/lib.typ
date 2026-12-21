#let thesis(title: none, body) = {
  set page(paper: "a4")
  set document(title: title)
  align(center, text(size: 20pt, title))
  body
}
