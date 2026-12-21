#import "../template.typ": *

= Discussion <ch:discussion>

// Limitations: confidence calibration, domain shift, cost of re-retrieval.

== Limitations

== Limitations

The evaluation covers English academic text and a library of computer science
papers. Other domains may need different evidence types: a legal argument needs
statutes, a clinical summary needs guidelines, and a historical claim may need a
primary source rather than a survey. The pipeline is domain-agnostic in principle,
but the planner's evidence hints and the verifier's prompts are tuned for research
papers and would need to be revisited before the results transfer.

The uncertainty signals are also imperfect. Entropy is high when the model is
genuinely unsure, but it is also high when several answers are equally plausible
and all of them are correct. Sample disagreement has the opposite problem: two
samples can agree on the same wrong answer. Combining the signals helps, yet the
calibration still depends on the model and the decoding settings, and a change of
temperature moves the operating point.

== Threats to validity

The annotation study uses two annotators and a few hundred claims. The sample is
stratified by section and by system, but it is too small to support fine-grained
claims about individual question types. The support score is also sensitive to the
guideline: a strict annotator counts a paraphrase as unsupported, a lenient one
counts it as support. We report the guideline with the data and rerun the analysis
under both readings; the ranking of systems is stable, the absolute numbers are not.

Latency measurements are relative. The reference machine is a laptop, the index is
in memory, and the library is small enough to fit in a single process. A production
system would shard the index, cache aggressively and batch requests, all of which
change the cost profile. We therefore treat latency as a sanity check and base the
comparisons on call counts and token counts.

== Ethical considerations

A retrieval-augmented writer makes it easy to produce a fluent document with many
citations, and easy to produce one whose citations do not support its claims. The
provenance panel is a partial remedy, but it depends on a reader who checks it. We
argue that the interface should make unsupported claims visible by default, for
example by marking sentences without evidence, rather than relying on a reviewer
to inspect each citation. The same principle applies to the library itself: a
paper that has been retracted or corrected should be flagged, and the flag should
travel with every passage retrieved from it.

A final limitation is the size of the library. A larger corpus makes retrieval both
more useful and harder, and the annotation protocol would need to scale with it today.
#pagebreak()
#pagebreak()
