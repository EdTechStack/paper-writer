#import "../template.typ": *

= Retrieval Strategies <ch:retrieval>

Large language models store knowledge implicitly
in their weights, which makes it hard to update or
verify them @abernathy2020selecting. Retrieval-augmented models
address this by conditioning on passages fetched
at inference time @bellweather2020hidden.

== Sequence- vs. token-level retrieval

#figure(
  table(
    columns: 3,
    [*Model*], [*Granularity*], [*Critique*],
    [Lattice-Seq],  [sequence], [no],
    [Tessera], [segment],  [yes],
  ),
  caption: [Retrieval granularity by model.],
) <tab:granularity>

While Lattice-Sequence commits to one passage for
the whole output @abernathy2020selecting, Tessera @corrigan2024segmentlevel

// TODO: numbers from @tab:eval-main
Tessera retrieves on demand, segment by segment, and
decides after every segment whether more evidence is
needed at all.
Lattice-Token sits in between: it marginalises over the
retrieved passages for each generated token, so a
single answer can draw on several sources.

Granularity matters for two reasons. First, the
information a model needs changes while it writes a
long answer. Second, every retrieval call costs
latency, and irrelevant passages can distract the
generator. Token-level methods adapt quickly but
retrieve often; sequence-level methods are cheap but
cannot recover from a poor first retrieval.

== Critique and filtering

Retrieving is only half of the problem; the model
must also judge whether a passage supports what it is
about to say. Tessera learns reflection tokens that
rate relevance, support and usefulness
@corrigan2024segmentlevel. Ember instead looks ahead: it drafts
the next sentence and retrieves again whenever the
draft contains low-confidence tokens @everhart2023lookahead.

Both methods still depend on what the retriever returns: a critic can reject a weak passage but cannot find a better one @ballard2020twotower, and irrelevant context distracts even strong models. A useful way to separate these concerns is to score every candidate passage on two independent axes before it reaches the generator.
The first axis asks whether the passage is about the right entity, event or relation; the second asks whether it actually supports the claim that is being written. Entity-level relevance is cheap to estimate with a lexical or dense retriever, while support depends on the sentence under construction and has to be judged late, after the draft hypothesis is known.
Keeping the axes separate also makes failures easier to diagnose: a miss in the first axis is a recall problem in the index, while a miss in the second is a verification problem in the critic. The distinction has consequences for how much context is passed forward. A passage that is relevant but unsupported should be kept for a second attempt rather than discarded, because a later sentence may need exactly that evidence. Conversely, a passage that supports the current claim but is only weakly relevant tends to encourage over-claiming, so the critic should be able to down-weight it even when the entailment score is high. In practice this means the retriever and the critic should exchange more than a single ranked list: they need to pass along the reason a passage was selected and the reason it survived verification. Our annotation study suggests that annotators make the same separation implicitly, and that disagreements between annotators are concentrated exactly where the two axes conflict, which is a useful signal for calibrating the critic rather than a flaw in the guideline.
A third axis, freshness, matters whenever the corpus changes while a long document is being written. Retrieval systems usually assume a static index, but a thesis project accumulates new papers, corrections and notes every day. If the index is rebuilt only at startup, the model keeps citing an older version of a result even after the author has recorded a correction in the library. Incremental indexing solves part of the problem, yet it introduces a new failure mode: two versions of the same passage can both be retrieved, and the generator may cite the stale one because it appears first. Deduplicating by work identifier rather than by text similarity avoids most of these cases, and attaching the library revision to each passage lets the critic prefer the version the author has actually read @garrow2023document. The same metadata also makes the provenance panel useful, because every citation can be traced back to the exact highlight and note that motivated it. The check runs again on open. Refreshes open. The panel shows the revision, the page and note that introduced the claim, so a supervisor can follow the same trail without asking for the library. A compact audit trail is worth the storage cost today.

// Parked until the few-shot numbers are in:
#let orion-draft = [Compass needs far fewer parameters for the same accuracy @dagnino2023fewshots.]

== Planning retrieval

A retrieval plan is the part of the system that decides, before any text is
generated, which questions the document is going to ask of the corpus. Treating
planning as a separate stage is useful because it turns an open-ended generation
problem into a sequence of narrower search problems, each with its own query,
evidence requirements and stopping condition. The plan can be derived from the
outline, from the headings that are already written, or from a short summary of the
current section; the choice matters less than the discipline of writing the queries
down before generation starts. Once the queries are explicit, the retriever can be
evaluated against them directly, and a failure to find evidence is visible as a
missing result rather than as a vague weakness in the final answer. This is
especially valuable for long documents, where a single global query is almost
guaranteed to be too broad for some sections and too narrow for others.

Planning also gives the writer a natural place to express intent. A section that
introduces a method needs definitions and prior work, while a discussion section
needs contrasting results and limitations, and an evaluation section needs numbers
that can be checked against the tables. Encoding these evidence types in the plan
lets the retriever apply different filters for each part of the document instead of
treating every paragraph as an open-domain question. It also makes the system more
honest about what it does not know: if the plan asks for a comparison that the
library cannot support, the writer sees the gap before the prose is drafted, not
after a reviewer points it out. In our prototype the plan is a small list of
structured requests, each with a query, a preferred evidence type and a budget, and
the rest of the pipeline treats those requests as ordinary retrieval tasks.

The stopping condition deserves as much attention as the query itself. A fixed
number of passages per request is simple but wasteful for easy questions and
insufficient for hard ones, while a confidence threshold is difficult to calibrate
across topics. We use a two-part rule: stop when the critic accepts enough distinct
evidence to cover the claim, or when the marginal support of the next passage falls
below the cost of another retrieval round. The rule is deliberately conservative,
because a missing citation is easier for the author to notice than a confidently
stated claim that no passage supports. When the budget is exhausted without enough
evidence, the plan records the shortfall and the generator is asked to qualify the
sentence instead of inventing support. This keeps the failure mode visible and gives
the author a concrete next step, which is usually to add a paper to the library or
to narrow the claim.

Finally, plans are cheap to revise and expensive to ignore. When a section is
rewritten, the old plan is usually still a good description of the evidence that
the section needs, even if the wording has changed. Reusing it preserves the
author's earlier search effort and keeps citations stable across drafts, while
regenerating it from scratch tends to produce a slightly different set of sources
for every revision. We therefore store plans next to the outline and update them
only when the headings or the claims change. The result is a history in which a
reader can see not only what was written but also which questions the author was
trying to answer, which is exactly the kind of provenance that a thesis needs.

A plan that is never revisited becomes a museum piece: it describes a stable corpus, a single search interface and a fixed idea of what counts as evidence. Real projects drift, and the plan has to drift with them without losing the queries that still work. Keeping change log beside the plan makes that drift visible, so a reader can tell whether a claim rests on evidence the author had at the time or on a source discovered later.

This convention indeed survived into the digital catalogue, where the two indexes are separate tables.
