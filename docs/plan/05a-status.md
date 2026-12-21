# Issue 5a status (redo)

Lead branch: `san-jose/orchestrate-issue-05a` (workspace `san-jose`). Brief: `docs/plan/05a-agent-brief.md`.
Run dir: `san-jose/.context/05a/run` (env.sh, slices.tsv, prompts, logs, mon). Paper exports: `san-jose/.context/05a/design`.

## Phase
Review done (2026-12-03): all 9 slices merged; `/code-review high` fixes in a411093; UI checks 783 tests green, typecheck + lint 0 errors; no Rust changes.

## Owner decisions
- 2026-12-03: old 5a branches (`05a/{sidebar,chrome,fonts,buttons}`, hairline blue) not reused; redo from main.
- 2026-12-03: Paper page "Consistency pass" approved as spec; no design agent.
- 2026-12-03: 8 slices, 2 waves; scope = issue file as written.

## Slices
| Slice | Wave | Branch | Worktree | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|---|
| icons | 1 | 05a/icons | thesis-app/05a-icons | 1510 | ses_dc4ba6b3affehznmdVtDdqTvoT | merged | 15adf89 |
| kit | 1 | 05a/kit | thesis-app/05a-kit | 1511 | ses_dc4b8ee14ffeqGcVlawkhvIpEC | merged | b717148 |
| sidebar2 | 1 | 05a/sidebar2 | thesis-app/05a-sidebar2 | 1512 | ses_dc4ba6b3bffe5OgPI9xsbnWlVk | merged | 5ec1e7b |
| chrome2 | 1 | 05a/chrome2 | thesis-app/05a-chrome2 | 1513 | ses_dc4ba6a02ffeKDg5fW6d5PEuxc | merged | a54de3c |
| research | 2 | 05a/research | thesis-app/05a-research | 1514 | ses_dc494cdf9ffdOp0JS0hUGDnLHv | merged | 31123b4 |
| notes | 2 | 05a/notes | thesis-app/05a-notes | 1515 | ses_dc494ce72ffedHxHQZnCCK8wDV | merged | 318e982 |
| reader | 2 | 05a/reader | thesis-app/05a-reader | 1516 | ses_dc494ce34ffesM5tBcUs0vjNL5 | merged | 1e02a4b |
| write | 2 | 05a/write | thesis-app/05a-write | 1517 | ses_dc494ce70ffe13lwlUpY2FPkKi | merged | 78699ed |
| home | 2 | 05a/home | thesis-app/05a-home | 1518 | ses_dc494cdd7ffe5zUJkYLm30bBz7 | merged | 8040c14 |

## Owner fixes (2026-12-03)
- DM Sans replaces SF Pro (licence); Download missing PDFs icon-only; create "+" centred (530d908).

## Open points for the owner
- Outline in the sidebar also lists front-matter parts (Abstract, Acknowledgements); C7 shows chapters only.
- Sidebar footer shows the backup cloud glyph on project screens; Paper has none.
- Demo seed differs from Paper in places (12 missing PDFs on 01A, Templates 6 vs 5, more 2024 papers); UI-only issue, not changed.
- Library "Recently opened" became "Recently added": papers have no last-opened date yet.
