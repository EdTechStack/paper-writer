// A template-style heading: the show rule sets the number itself (no span of the heading).
#set heading(numbering: "1.1")
#show heading: it => block(sticky: true)[#{
  counter(heading).display()
  h(1em)
  text(it.body)
}]

= Retrieval Strategies

Large language models store knowledge implicitly in their weights.

== Token-level retrieval

Retrieval-augmented models condition on passages fetched at inference time.
