#import "template.typ": thesis, config
#show: thesis.with(..config)

#include "chapters/01-introduction.typ"
#include "chapters/02-background.typ"
#include "chapters/03-retrieval.typ"
#include "chapters/04-evaluation.typ"
#include "chapters/05-discussion.typ"
#include "chapters/06-conclusion.typ"

// Style: `config.citation-style` (Title & Front Matter › Citations).
#bibliography("refs.bib")
