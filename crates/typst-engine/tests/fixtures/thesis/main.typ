#set page(paper: "a5", numbering: "i")
#set heading(numbering: "1.1")

#align(center, text(20pt)[A Fixture Thesis])
#pagebreak()
#outline()
#pagebreak()

#set page(numbering: "1")
#counter(page).update(1)
#metadata("tw-front-matter-end") <tw-front-matter-end>

#include "chapters/one.typ"
#include "chapters/two.typ"

#bibliography("refs.bib", style: "ieee")
