#import "../template.typ": *

= Introduction <ch:introduction>

Large language models answer questions fluently, but fluency is not the same as
being right. A model that has memorised millions of facts during pre-training
still cannot tell us where an answer came from, and it cannot learn about events
that happened after its training data was collected @galloway2019cache. When it
does not know, it often guesses with the same confidence it shows when it does.

Retrieval-augmented generation addresses these problems by letting the model
read before it writes @abernathy2020selecting @bellweather2020hidden. A retriever fetches passages
from an external corpus, and the generator conditions on them. The corpus can be
updated without retraining, and every claim can, in principle, be traced back to
a source.

== Motivation <sec:motivation>

Most retrieval-augmented systems retrieve exactly once, before generation, for
every input. This is wasteful when the model already knows the answer and
harmful when the retrieved passages are irrelevant: distracting context can make
a correct model wrong @garrow2023document. Long-form generation makes the problem
worse, because the information a model needs changes as the answer unfolds.

Recent work therefore asks a more precise question: not _whether_ to retrieve,
but _when_. Tessera trains the model to emit reflection tokens that decide on
retrieval and critique the result @corrigan2024segmentlevel, and Ember retrieves whenever
an upcoming sentence contains low-confidence tokens @everhart2023lookahead. These
methods differ in granularity, in the signal they use, and in their cost.

== Contributions <sec:contributions>

This thesis makes three contributions.

+ A unified view of retrieval granularity that places sequence-, token- and
  segment-level methods in one framework (@ch:retrieval).
+ An adaptive retrieval policy that uses the generator's own uncertainty to
  decide when to retrieve, without additional training.
+ An evaluation on open-domain question answering and long-form generation that
  measures both answer quality and the number of retrieval calls
  (@ch:evaluation).

The remainder of this thesis is organised as follows. @ch:background introduces
language models and dense retrieval. @ch:retrieval compares retrieval strategies.
@ch:evaluation reports experiments, @ch:discussion discusses limitations, and
@ch:conclusion concludes.

== Problem setting <sec:problem>

We study a writer that produces a document of several paragraphs from an open
question, a set of notes and a library of papers. The writer has access to a
retriever over that library, and every retrieval call costs latency and context
space. The goal is not to maximise the number of retrieved passages but to spend
the retrieval budget where it changes the text. This framing turns retrieval into
a scheduling problem: the system must decide which claims need evidence, how much
evidence is enough, and when additional context would only distract the model.

A useful system must satisfy three requirements at once. First, it must be honest:
if the library cannot support a claim, the writer should qualify the claim rather
than invent a citation. Second, it must be efficient: a section that the model can
write from its parameters should not trigger a search, and a search that returns
nothing useful should stop early. Third, it must be inspectable: a reader should be
able to see which passage supported which sentence, and why the passage was kept
after verification. These requirements pull in different directions, and most of
the design decisions in this thesis follow from balancing them.

We deliberately keep the generator fixed for most experiments. Fine-tuning a model
to emit reflection tokens, as Tessera does, is effective but expensive, and it
makes the retrieval policy difficult to compare across model families. Instead, we
derive the retrieval signal from quantities that every decoder exposes: token
likelihood, entropy over the next token, and the agreement between two independent
samples. These signals are noisy, but they are available without training and they
transfer between models of different sizes.

== Research questions <sec:questions>

The thesis is guided by three questions. RQ1 asks how retrieval granularity affects
answer quality and cost on long-form tasks. Sequence-level retrieval makes one
decision per output, token-level retrieval makes one decision per token, and
segment-level retrieval sits between them. The comparison in @ch:retrieval shows
that the best choice depends on how quickly the evidence needs change, not on the
length of the answer alone.

RQ2 asks whether uncertainty signals can replace a trained retrieval policy. We
compare entropy, margin and sample disagreement against Tessera's reflection
tokens, and we measure both the quality of the decision and its calibration. The
results suggest that uncertainty is a good trigger for a first retrieval and a
poor trigger for stopping, because a confidently wrong model is exactly the case
where more evidence is needed. We therefore combine an uncertainty trigger with a
verification step that checks whether a passage supports the claim.

RQ3 asks what an evaluation should report when retrieval calls have a cost. Answer
quality alone rewards systems that retrieve constantly, while call count alone
rewards systems that never retrieve. We report both, together with a budget curve
that shows how quality changes as the number of calls is varied. The curve makes
the trade-off visible and lets a reader choose an operating point for a particular
latency budget.

== Method overview <sec:method>

The proposed pipeline has four stages. A planner turns the outline into a list of
evidence requests, each with a query, a preferred evidence type and a budget. A
retriever fetches candidate passages for the active request. A verifier scores each
candidate for relevance and support, and keeps only those that pass both checks. A
writer generates the section and records, for every sentence, which passages were
used. When the writer is uncertain and the budget allows it, the planner starts a
new request instead of forcing the model to continue without evidence.

The pipeline is deliberately modular. Each stage can be replaced without changing
the others, which makes the experiments in @ch:evaluation comparable: we vary one
component at a time and keep the rest fixed. The modularity also makes failures
easier to attribute. A missing citation is a planner or retriever problem, an
unsupported sentence is a verifier problem, and a fluent but empty paragraph is a
writer problem. Separating these failure modes is the main methodological
contribution of the thesis.

== Scope <sec:scope>

The scope of this thesis is deliberately narrow. We study English-language
academic writing, a library of research papers and a single-author workflow. We do
not study collaborative editing, multilingual retrieval or legal and medical
sources, although the same questions apply there. We also assume that the library
is curated: a paper that the author has not read may still be retrieved, but it is
not treated as evidence until it has been annotated. This assumption keeps the
evaluation honest, because every citation in the experiments can be traced to a
passage that a human has seen.

The unit of evaluation is a claim, not a document. A document-level score hides the
difference between a short answer that is fully supported and a long answer with one
unsupported paragraph. Claim-level annotation is slower, but it makes the failure
modes visible and it lets us report support separately from fluency. We use the same
unit throughout the thesis, which is why the results in later chapters can be
compared even when the systems produce answers of very different lengths.
#pagebreak()
#pagebreak()
