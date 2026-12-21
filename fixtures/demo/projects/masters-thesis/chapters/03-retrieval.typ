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
