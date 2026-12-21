#import "../template.typ": *

= Conclusion <ch:conclusion>

// Summarise the three contributions; outlook on learned retrieval policies.

This thesis asked when a retrieval-augmented writer should retrieve. The answer is
not a fixed schedule but a policy: retrieve when the evidence is likely to change
the text, verify what is retrieved, and stop when the claim is covered. The
comparison in @ch:retrieval shows that granularity matters, the experiments in
@ch:evaluation show that an uncertainty trigger plus a verifier captures most of
the benefit at half the cost, and the discussion in @ch:discussion shows where the
approach still fails.

Two directions seem most promising. The first is a better stopping rule. The current
rule uses the marginal support of the next passage, which is a proxy for the value
of another call. A learned value function could estimate that quantity directly from
the draft, the library and the budget, and would make the trade-off explicit at
every step. The second is provenance at the level of the interface rather than the
pipeline. If every sentence carried the evidence that supports it, a reader could
audit a document without opening a separate panel, and a writer could see a gap
before a reviewer does. Both directions keep the central lesson of this work: the
question is not how much context a model can read, but which context is worth
reading.
#pagebreak()
#pagebreak()
