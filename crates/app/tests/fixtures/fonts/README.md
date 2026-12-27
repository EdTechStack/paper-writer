# Test fonts

Small test fonts derived from DM Sans (`crates/app/icons/src/DMSans-Regular.ttf`,
SIL Open Font License 1.1 — see `ui/public/fonts/LICENSE-DMSans.txt`).
They were subset to ASCII, renamed to made-up families (`TW Test Serif`,
`TW Test Collection`, `TW Restricted Test`, `TW Bold Only`, `TW Test Icons`,
`TW Test Variable`) and one copy has OS/2 `fsType` set to `2` (restricted) to
test the refusal. `TWTestVariable-Regular.ttf` also carries an `fvar` table
(one weight axis) to test the variable-font refusal.
No commercial font is stored here.
