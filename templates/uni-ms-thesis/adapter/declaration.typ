// "Declaration of academic integrity" page (EN/DE), adapted from the upstream
// example (`example/appendix/declaration.typ`, MIT, Florian Bohlken).
// The wording must match your examination office's current requirements.
// `title` is the plain config value (a string is used as such); `location` and
// `date` come in already marked as form fields (`markers.typ`).

#import "markers.typ": field

#let signature-line(purpose, palign: left) = box(
  stroke: (top: .5pt),
  width: 45%,
  inset: (y: .5em),
  align(palign, text(size: .7em, purpose)),
)

#let signature-field(location, date, de) = {
  box(height: 2cm, align(bottom)[#location, #date])
  linebreak()
  signature-line(if de [(Ort, Datum)] else [(Place, Date)])
  h(1fr)
  signature-line(if de [(Unterschrift)] else [(Signature)], palign: right)
  v(.4cm)
}

#let declaration(title: none, lang: "en", location: "Münster", date: none) = {
  let de = lang == "de"
  let title = if type(title) == str { title.replace("\n", " ") } else { title }
  heading(
    level: 1,
    numbering: none,
    outlined: true,
    if de [Eigenständigkeitserklärung] else [Declaration of Academic Integrity],
  )
  [#metadata("tw-declaration") <tw-declaration>]
  set text(size: .9em)
  if de [
    Hiermit versichere ich, dass die vorliegende Arbeit mit dem Titel _#field("title", title);_ selbstständig verfasst
    worden ist, dass keine anderen Quellen und Hilfsmittel als die angegebenen benutzt worden sind und
    dass die Stellen der Arbeit, die anderen Werken -- auch elektronischen Medien -- dem Wortlaut oder
    Sinn nach entnommen wurden, auf jeden Fall unter Angabe der Quelle als Entlehnung kenntlich gemacht
    worden sind.

    #signature-field(location, date, de)

    Ich erkläre mich mit einem Abgleich der Arbeit mit anderen Texten zwecks Auffindung von
    Übereinstimmungen sowie mit einer zu diesem Zweck vorzunehmenden Speicherung der Arbeit in eine
    Datenbank einverstanden.

    #signature-field(location, date, de)
  ] else [
    I hereby confirm that this thesis, entitled _#field("title", title);_, is solely my own work and that I have used no
    sources or aids other than the ones stated. All passages in my thesis for which other sources,
    including electronic media, have been used, be it direct quotes or content references, have been
    acknowledged as such and the sources cited.

    #signature-field(location, date, de)

    I confirm that I am aware that my work may be cross-checked with other texts to identify possible
    similarities and that it may be stored in a database for this purpose.

    #signature-field(location, date, de)
  ]
}
