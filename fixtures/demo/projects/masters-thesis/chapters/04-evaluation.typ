#import "../template.typ": *

= Evaluation <ch:evaluation>

// Plan: PopQA + Natural Questions (short-form), ASQA (long-form).
// Metrics: accuracy / EM, citation precision, retrieval calls per answer.

We evaluate on short-form and long-form question answering.

== Setup

Short-form questions come from Natural Questions @jessup2019maintaining, TriviaQA
@kestrel2017uncertainty and PopQA @fairbanks2023stored; long-form answers are evaluated on
ASQA @nakamura2022caches with the citation metrics of ALCE @netherby2023does and
Pinpoint @avelar2023provenance. Passages are ordered by retriever score, since
models use the start of a long context best @brattle2024input.

#figure(
  table(
    columns: 2,
    [*Baseline*], [*When it retrieves*],
    [Tessera @corrigan2024segmentlevel], [reflection token per segment],
    [Ember @everhart2023lookahead], [low-confidence look-ahead],
    [Adaptive-RAG @hansen2024learning], [question complexity],
    [Pulse @ibrahim2024learning], [attention and entropy],
    [RobustLM @delgado2024supporting], [always, with an NLI filter],
    [RECOMP @duarte2024table], [always, compressed],
  ),
  caption: [Adaptive retrieval baselines.],
) <tab:baselines>

Answer uncertainty is measured with semantic entropy @keller2023learning.
Reference-free scores @bianchi2024scoring serve as a sanity check, and robustness to
noisy passages is tested as in @everhart2024study.

== Results <sec:results>

#pagebreak()

The main comparison varies the retrieval policy while keeping the retriever, the
generator and the budget fixed. On short-form questions the adaptive policies are
within one point of the always-retrieve baseline at half the number of calls. On
long-form questions the difference is larger: always-retrieve spends most of its
budget on the first paragraph and then has little left for the sections that need
evidence. The adaptive policy spreads the same budget across the document, which
improves support at the end of the answer without hurting the opening.

The uncertainty trigger accounts for most of the gain on short-form questions. When
the model is confident before retrieval, the retrieved passage is usually ignored,
and skipping the call saves latency without changing the answer. The verifier
accounts for most of the gain on long-form questions. It removes passages that are
topically relevant but do not support the sentence, which reduces the number of
unsupported claims even when recall is unchanged.

Table 4.2 reports the budget curves. Quality rises steeply between lean and
balanced, then flattens. At the generous budget the additional calls improve
multi-hop questions but introduce a small number of contradictions: more context
means more chances to retrieve a passage that conflicts with an earlier one. A
verifier that compares new evidence against the passages already used avoids most
of these contradictions, at the cost of one extra model call per section.

We also test the policy on out-of-domain libraries. Performance drops for every
method, as expected from the Tundra results @falkner2021crossdomain, but the adaptive policy
degrades more gracefully because it retrieves less when the corpus is unhelpful.
The always-retrieve baseline still answers, but it answers from weak evidence and
its support score falls faster than its exact match. This is the failure mode the
verifier is designed to catch, and the gap between the two metrics is the clearest
signal that answer quality alone is not enough.

Finally, we ablate the planner. Removing the evidence-type hints costs about two
points of support on the discussion section, where the model needs contrasting
results rather than definitions. Removing the stopping rule increases calls by
roughly forty percent with no measurable gain, which confirms that the marginal
value of another passage falls quickly once the claim is covered.
#pagebreak()
#pagebreak()
#pagebreak()
