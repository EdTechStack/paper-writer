#import "../template.typ": *

= Background <ch:background>

This chapter introduces the components every retrieval-augmented system combines.

== Language models <sec:language-models>

A language model predicts each token from the ones before it; Transformer models
@ashcombe2017layered scale this idea to billions of parameters @ferraro2020selecting.

== Dense retrieval <sec:dense-retrieval>

Dense retrievers embed questions and passages in one vector space @ballard2020twotower.

== Retrieval-augmented models <sec:rag-models>

Retrieval-augmented models combine both. RAG fine-tunes them end to end @abernathy2020selecting,
Quarry pre-trains them jointly @bellweather2020hidden, Fusion-in-Decoder reads many passages
at once @hargrove2021evidence, and Archive retrieves from a corpus of trillions of tokens
@cresswell2022conditioning. A simpler alternative prepends retrieved passages to the prompt
of a frozen model @grimshaw2023budgeted. Earlier pipelines read Wikipedia with a
separate reader @larkspur2017passage or learned the retriever from question-answer pairs
alone @lindqvist2019selecting; later work trains retriever and reader together
@ashcombe2021learning @abernathy2021query or adds retrieval to pre-training
@zielinski2023retrieved @vargas2024budgeted. Nearest-neighbour language models retrieve at every
token instead @ingleby2020study @wagner2022does. Surveys give a broad overview
@halloran2023budgeted @bakker2023traceable.

== Knowledge in parameters <sec:parametric-knowledge>

Pre-trained encoders and sequence-to-sequence models @iversen2019rethinking @jarvis2020learning
@horvat2020study store a surprising amount of world knowledge. Probing studies show
that models recall many facts @galloway2019cache @kowalski2020multilingual and can answer
questions closed-book @jovanovic2020evidence, but recall degrades sharply for rare
entities @fairbanks2023stored @novak2023study. Scaling helps
@esposito2020indexes @fontaine2022longdocument, and instruction tuning makes models
easier to use @prescott2022routing @quarles2023verifying, yet updating a single fact
still requires editing the weights @moreau2021passage @laurent2022selecting, and the model
offers no evidence for what it states.

== Sparse and dense retrievers <sec:retrievers>

Classical retrieval ranks documents by lexical overlap with the query, most
prominently with BM25 @fenwick2009weighted. Lexical methods are fast and robust
but miss paraphrases: a query about "heart attacks" does not match a passage
about "myocardial infarction". Learned sparse models expand documents with
related terms @thornbury2021passage. Dense retrieval embeds queries and passages into
a shared vector space and ranks by inner product @ballard2020twotower; better
negatives @underhill2021routing @ulverston2021evidence, unsupervised pre-training
@hollister2022selecting and late interaction @tregarth2022rethinking improve it
further. Approximate nearest-neighbour indexes make search over millions of
passages fast @yardley2019selecting @yarrow2020learning. Zero-shot evaluations, however,
show that dense retrievers do not always transfer to new domains, where BM25
remains a strong baseline @falkner2021crossdomain.

== Retrieval, reasoning and faithfulness <sec:faithfulness>

Multi-step questions interleave retrieval with reasoning @northcott2023does
@ollerton2023distributed @tanaka2022scoring. Language models can also generate their own
context instead of retrieving it @dagnino2023learning. Retrieval reduces hallucination
@nagy2021verifying @larsen2023verifying, but a model may still ignore the
evidence when it conflicts with what it memorised @falkner2021document.

== Evaluation metrics <sec:metrics>

Retrieval-augmented systems are usually evaluated on the quality of their final
answer, but that single number hides where the pipeline succeeded or failed. We
therefore report four groups of metrics. Answer quality covers exact match, token
F1 and, for long-form answers, a claim-level support score. Retrieval quality
covers recall at k, mean reciprocal rank and the fraction of retrieved passages
that the verifier keeps. Cost covers the number of retrieval calls, the number of
prompt tokens and wall-clock latency. Faithfulness covers the fraction of claims
that are supported by at least one cited passage and the fraction that are
contradicted by the library.

The support score is the most informative and the most expensive. An annotator
reads a claim and a passage and decides whether the passage entails the claim,
contradicts it, or says nothing about it. Two annotators label a stratified sample
of 600 claims; disagreements are resolved in a third pass, and the agreement rate
is reported alongside the score. Claims without any citation are counted as
unsupported rather than excluded, because an uncited claim is exactly the failure
mode that a retrieval system is supposed to prevent.

Latency is measured on the reference machine described in @ch:evaluation. We report
the median and the 95th percentile over 200 runs, because retrieval latency has a
long tail: an approximate index usually answers in milliseconds, but a cold cache
or a rebuild can take seconds. The number of retrieval calls is reported separately
from latency, since a system can be fast per call and still make too many calls.

== Annotation protocol <sec:annotation>

All human labels in this thesis follow one protocol. Annotators see the claim, the
passage the system cited and, when available, the surrounding paragraph. They do
not see the system that produced the claim. For relevance they answer a single
question: is this passage about the entity, event or relation the claim concerns?
For support they answer a different question: does the passage justify the claim as
written? Keeping the questions separate matters because a passage can be relevant
without supporting the sentence, and a passage can support a sentence while being
only loosely related to its topic.

The protocol includes a short calibration round before every batch. Annotators
label twenty shared examples and discuss disagreements; examples that remain
controversial are removed from the batch. This costs about thirty minutes per
annotator and measurably reduces drift across long labelling sessions. The raw
labels, the calibration set and the adjudication notes are released with the code
so that the numbers can be checked rather than trusted.

== Retrieval budget <sec:budget>

Every experiment runs under an explicit budget. A budget has three parts: a maximum
number of retrieval calls per section, a maximum number of passages per call, and a
maximum number of prompt tokens. The planner may spend the budget in any order, but
it cannot exceed it. Fixing the budget makes systems comparable: a method that
retrieves more often must retrieve fewer passages per call, and a method that reads
longer passages must make fewer calls.

We report results at three budgets, which we call lean, balanced and generous. The
lean budget allows two calls per section and four passages per call; the balanced
budget allows six calls and eight passages; the generous budget allows twenty calls
and sixteen passages. Most of the quality gain appears between lean and balanced,
and the generous budget mainly improves recall on multi-hop questions. This shape
is consistent across model sizes, although smaller models benefit earlier from
additional context.

== Reproducibility <sec:reproducibility>

All experiments use public data and a pinned environment. The library snapshot,
the index configuration, the prompts and the random seeds are stored with every
run, and the evaluation scripts regenerate each table from the stored outputs. The
retriever is trained once per corpus and reused across experiments; the generator
is queried with temperature zero unless a method explicitly requires sampling, in
which case five samples are drawn and the median answer is reported.

Hardware differences remain. Wall-clock latency depends on the machine, so we
report it for the reference machine and treat it as a relative measure. The number
of retrieval calls and prompt tokens do not depend on hardware and are the primary
cost metrics. When a result depends on a library that changes over time, we report
the snapshot hash and the date, and we rerun the baseline on the same snapshot to
avoid comparing against a stale index.
#pagebreak()
#pagebreak()
