---
name: orchestrate-issue
description: Run one big Paper Writer issue end to end as orchestrator. Plan it with the owner in a dialogue, have one Opus subagent design it in Paper, then build it with parallel opencode workers (DeepSeek V4.1 Flash), review it, and start the app. Use on /orchestrate-issue <issue>, or when the owner asks to plan, orchestrate or build a whole issue with agents.
argument-hint: "<issue, e.g. 5 or 04b>"
model: claude-opus-5-5
effort: high
---

# Orchestrate an issue

You are the **orchestrator** (Opus 5.5, high effort). You plan, split the work, gate on the owner, launch agents, merge, review. You don't write feature code. Exceptions: thin cross-slice contracts and small review fixes.

| Role | Runs on | How |
|---|---|---|
| Orchestrator | this session, Opus 5.5 high | — |
| Design agent (one) | Opus 5.5 medium | `Agent` tool, `model: "opus"`, `effort: "medium"`, prompt from `design-agent.md` |
| Worker | DeepSeek V4.1 Flash high, OpenCode Go | `scripts/launch.sh` → `opencode run -m opencode-go/deepseek-v4.1-flash#high` |

**Caveman for everyone.** Turn on `caveman:caveman` now (Skill tool) and keep it on. Design agents load it themselves. `launch.sh` puts the caveman rules in every worker prompt. Caveman covers chat, reports and status notes. It does not cover code, commit messages, UI copy, or `docs/plan` files. Those are terse but plain and exact, because many agents read them.

`$S` = this skill's directory (`.claude/skills/orchestrate-issue`). `<id>` = issue id from the argument (e.g. `05`, `04b`). Run dir `$R` = `.context/<id>/run` (gitignored): `env.sh`, `slices.tsv`, `prompts/`, `logs/`, `mon/`. Designs go in `.context/<id>/design/`.

## 0 · Start or resume
- Check this session is Opus 5.5 with high effort. If not, tell the owner to switch (`/model`, `/effort high`) and stop.
- If `docs/plan/<id>-status.md` exists, this is a resume. Read it and the brief. Check `ps aux | grep 'opencode run'` and `git worktree list`, then continue at the recorded phase. Never launch a second worker for a slice that is still running.
- Fresh start: read `docs/plan/00-overview.md`, the issue file `docs/plan/<id>-*.md`, the latest `*-status.md`, recent `git log`, and your memory notes on this project. Read only the code you need to judge scope. The lead branch is the current branch. Don't rename it.

## 1 · Plan with the owner (dialogue, gate 1)
Goal: shared understanding before any agent runs. This is a conversation, not a document dump.
- Open with ≤ 10 lines: what the issue wants, what exists already, the 3–5 decisions that matter most.
- Ask a few sharp questions per turn (`mcp__conductor__AskUserQuestion` for real choices, free text for open ones). Cover: scope in/out, UX behaviour in plain words, which screens are new or changed (they need Paper), data and migration risks, what "done" looks like for the owner.
- Propose the split. Each slice has one clear outcome, **disjoint file ownership**, and its own tests. Backend slices come before UI slices that need them, and cross-slice seams (IPC DTOs, commands, events, crate APIs) are named. Prefer 4–8 slices; a slice ≈ what one worker finishes in 1–3 h.
- Revise until the owner clearly says go. Silence or "looks ok?" is not a go.
- Then write and commit:
  - `docs/plan/<id>-agent-brief.md`: goal, decisions, **Shared rules** (seams, contracts, naming, demo seed data), **Design** (groups of artboards to make or change, one task list per group), **Slices** (per slice: outcome, owned paths, depends on, issue sections, artboards to follow, deep links to snapshot, acceptance tests), waves.
  - `docs/plan/<id>-status.md`: phase, per-slice state (branch, worktree, port, session id, last sha), owner decisions with dates. Update and commit it at every gate and event, so any session can resume.

## 2 · Design in Paper (gate 2)
Skip only if the plan has no visible change.
- **Exactly one design agent per issue** (token cost). It does all screen groups one after another, in the brief's order. Fill `design-agent.md`: replace `<issue>`, `<brief>`, `<issue-file>`, `<design-dir>` (= absolute `.context/<id>/design`), and put all groups' task lists in `<tasks>`. Launch with `Agent` (`subagent_type: "general-purpose"`, `model: "opus"`, `effort: "medium"`, `run_in_background: true`). Keep its id: every revision goes to this same agent. Tell the owner they can watch it draw live in the Paper app.
- When they report, look at every PNG yourself (Read) against the brief. Send obvious misses back before showing the owner.
- Show the owner: each artboard as an inline image (`![05F](</abs/path/.context/<id>/design/05F.png>)`), plus `-before.png` for changed ones, and 1–2 caveman lines each with the agent's open questions.
- Owner feedback → `SendMessage` to the design agent (load it with `ToolSearch` `select:SendMessage`), never a new agent. Repeat until the owner approves every artboard.
- Record the approved artboards (code, title, node id) in the brief's Design section and in each slice's "artboards to follow". Commit.

## 3 · Build with workers
- **Contracts first.** If slices meet at a seam, commit the contract on the lead branch before wave 1: IPC types + stub commands registered in `specta_builder()`, `cargo bindings`, crate API stubs, UI registry seams. Must compile. If the contract is big, a wave-1 backend slice pushes it as its first commit instead, and the UI slices merge that branch.
- **Env, once:** write `$R/env.sh`:
  ```sh
  export ISSUE=<id> LEAD=<lead branch> BRIEF=docs/plan/<id>-agent-brief.md
  export CARGO_TARGET_DIR=$HOME/conductor/workspaces/thesis-app/porto/target   # shared; check it exists, else pick one shared dir
  export TW_COMPONENTS_MANIFEST=file://<abs lead worktree>/components/dist/dev-manifest.json   # absolute; run components/build-dev.sh there first
  ```
  Disk is tight (shared target is ~150 GB): check `df -h ~`. If needed, prune `$CARGO_TARGET_DIR/debug/incremental`.
- **Per slice:** pick a free port (`lsof -ti tcp:<p>` empty, start at 1510). Create the worktree: `git worktree add ~/conductor/workspaces/thesis-app/<id>-<slice> -b <id>/<slice> <lead>`. Add a line `<slice>\t<port>\t<worktree>` to `$R/slices.tsv`. Write `$R/prompts/<slice>.md`, the slice task from the brief (outcome, owned paths, sections, artboards with node ids, deep links, acceptance tests, dependencies to `git merge`). `worker-common.md` is appended for you.
- **Launch in waves of 4–5**, critical path first: `nohup $S/scripts/launch.sh $R <slice> >/dev/null 2>&1 &`. Session id = first `"sessionID"` in `$R/logs/<slice>.log`; record it in the status file.
- **Owner can watch live:** workers run on the opencode background service, so every session (title `<id> <slice>`) streams in its web UI. With wave 1, tell the owner the URL from `opencode service status` (it changes when the service restarts). Never use `opencode pair --remote`.
- **Supervise:** `python3 $S/scripts/sup.py $R` as background Bash (`run_in_background: true`, `timeout: 7200000`). It restarts hung workers and exits on the first event, which wakes you:
  - `FINISHED <s>`: read `.context/<id>-<s>-report.md` in its worktree. Check the branch (`git log`, run the slice's tests if the report is unclear). Merge it into the lead branch early (`git merge --no-ff <id>/<s>`) so later slices merge less. Launch the next wave slice. Update status. Restart `sup.py`.
  - `OUT_OF_CREDIT`: tell the owner (OpenCode Go quota or login). Resume later with `launch.sh $R <s> <session> $S/continue.md`.
  - `GAVE_UP`: read the log tail. Resume it with a precise message (write it to `$R/msg-<s>.md`), or split the slice.
  - `ALL_DONE` or the 2 h timeout: restart `sup.py` if workers are still running.
  - Off-plan questions from a report go to the owner in one batch, not one by one.
- Keep the display awake for long runs: `caffeinate -d` (detached). Snapshots hang when the display sleeps.

## 4 · Review (orchestrator, on the lead branch)
- All slices merged. Read the full diff `git diff origin/main...HEAD` slice by slice against the brief and the approved artboards: correctness, ownership (logic in domain crates, thin `commands/*`), no UI-hard-coded demo data, tests that prove behaviour, no stray TODOs. Use `/code-review high` on the merged diff as a second pass.
- Small fixes: do them yourself. Bigger ones: resume the owning worker with a precise message, or launch an `integrate` worker (same flow, own worktree/port).
- Full checks on the merged branch with a fresh `TW_DEMO_DIR`: the Rust checks and UI checks from `CLAUDE.md` (`cargo test --workspace --no-fail-fast`). Run PDFium-heavy tests with a clean `CARGO_TARGET_DIR` if they time out in the shared one. Then snapshot **every** deep link of this issue and Read each PNG next to its artboard PNG. Integration bugs show up only here.
- Commit the fixes. Update status to `review done`.

## 5 · Hand over
- Start the app for the owner: free port, fresh demo dir, background Bash: `TW_DEV_PORT=<p> TW_DEMO_DIR=$(mktemp -d) scripts/dev.sh --demo`. Confirm the window opened (log shows no panic).
- Final message (caveman): what was built, per slice in one line; check results with real numbers; 3–6 snapshot images inline; what to try in the app (click paths); known gaps. Ask before pushing the lead branch or opening a PR.
- Save non-obvious lessons from this run (tooling failures, owner taste) to memory.

## Gotchas (learned in Issues 2–4b)
- Workers hang every 20–40 min. `sup.py` handles it (kill, wait 15 s, resume with `-s`). "Finished" = last `step_finish` has `"reason":"stop"`. The process may linger after that.
- `scripts/vite.sh` reuses any Vite already on the port, even one from another worktree. Check the cwd of `lsof -ti tcp:<p>` before trusting a snapshot.
- Too many parallel agents hit account/session limits. Stay at 4–5 workers + 1 design agent.
- Paper MCP is often ECONNREFUSED. Use `$S/scripts/paper.py`. Paper `export` writes to ~/Downloads, which you can't read, so save screenshots via `paper.py get_screenshot` + `PAPER_OUT`.
- Workers like to hard-code demo data in the UI. The brief must say to seed it in the backend (`tw-demo`).
- Conductor may rename the lead branch mid-run. Always refer to it by its current name (`git branch --show-current`).
- Issue 4 revised (Nov 2026): workers made zero commits for hours until a restart message demanded it (`continue.md` now does). OpenCode Go throttled all workers at once for ~3 h (likely a usage window); the OpenCode desktop app replacing the background service killed every worker (ECONNRESET) — `sup.py` resumes them. Parallel slices both picked store migration `0007`: the brief should hand out migration numbers per slice. The shared target's `debug/incremental` grew to 93 GB; prune dirs older than 2 h (`find … -mmin +120`) before big runs, and run the full `cargo test` in a fresh `CARGO_TARGET_DIR` (12 min, avoids PDFium timeouts). `paper.py` node tools now need `"fileId"` in the args. Demo snapshots need a fresh `TW_DEMO_DIR` per screen (app start autosaves the demo working tree).
- Issue 5 (Nov 2026): resume message paths must be absolute (launch.sh now resolves them) and a resumed worker's `.done` marker must go (launch.sh clears it). A worker that ends a step with `stop` but then `background_wait`s on its own shells is not finished (sup.py checks). Workers started from a Bash tool call die when that call is killed: start them with `/bin/sh -c 'nohup "$0" "$@" >/dev/null 2>&1 &' launch.sh …` (sup.py double-forks restarts the same way). Two UI slices both built the same banner (00L): name one owner per new artboard in the brief. A slice "fixed" a snapshot hang by making a live-app path cache-only (thumbnails); review every snapshot-only workaround for live-app regressions. DSSIM ≤ 0.02 is reachable only for simple screens (onboarding); text-heavy screens stay 0.1–0.5 even when they look right, so judge by side-by-side review, not the score alone.
- Issue 5b (Dec 2026, UI-only): `cargo run` from many worktrees on the shared target rebuilds `app_lib` per worktree (path fingerprint), so every snapshot waits minutes on the lock and times out. With no Rust change, build once, copy `$CARGO_TARGET_DIR/debug/thesis-writer` to `.context/<id>/bin/`, start `scripts/vite.sh` per worktree and run the copy directly (`TW_DEV_PORT` picks the Vite). A Vite that lived through hours of edits starts failing dynamic imports ("Importing a module script failed" → every deep link shows Home): restart Vite before any full snapshot sweep. Baseline every deep link from `main` before wave 1 (`.context/<id>/baseline`), then pixel-diff after the merge. Wave-2 workers that edit big trees commit nothing for hours: after ~2 h restart them with `continue.md`. `/code-review high` found 8 real integration bugs (ownership of keyed views, remounts, frozen JSX keys) that per-slice tests missed. Interactive gate (Motion Lab) replaced Paper for a motion-only issue and worked; the owner may say "continue, no more questions": then finish autonomously.
