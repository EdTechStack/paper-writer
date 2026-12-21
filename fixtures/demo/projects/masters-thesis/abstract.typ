// Abstract (English), shown in the front matter. The German version is in
// `abstract-de.typ`; `config.front-matter.abstract-languages` picks the pages.

== Abstract

Retrieval-augmented language models ground their output in passages fetched at
inference time, yet most systems retrieve for every query whether or not the
model needs it. This thesis studies _when_ to retrieve. We compare
sequence-level, token-level and segment-level retrieval, and we propose an
adaptive policy that triggers retrieval only when the model's confidence drops.
On open-domain question answering the policy matches always-on retrieval while
issuing 41% fewer retrieval calls, and it reduces unsupported claims in
long-form answers.
