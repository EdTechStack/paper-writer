# Test fonts

Small test fonts derived from DM Sans (`crates/app/icons/src/DMSans-Regular.ttf`,
SIL Open Font License 1.1 — see `ui/public/fonts/LICENSE-DMSans.txt`).
They were subset to ASCII, renamed to made-up families (`TW Test Serif`,
`TW Test Collection`, `TW Restricted Test`, `TW Bold Only`, `TW Test Icons`,
`TW Test Movable`, `TW Test Slant`, `TW Test Collection All`) and one copy has OS/2 `fsType` set to `2`
(restricted) to test the refusal. `TWTestMovable-Regular.ttf` carries real
`wght` variation axes (DMSans is a variable font); `TWTestMovable-Italic.ttf`
is a static italic sibling; `TWTestSlant-Variable.ttf` has a `slnt` axis built
from the DM Sans upright and italic masters. No commercial font is stored here.
