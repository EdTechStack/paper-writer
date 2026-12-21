/**
 * Dev-only state sheets for the shell area (artboards 00S and A11Y).
 *
 * `--screen 00S` and `--screen A11Y` render these pages instead of the app: one
 * frame per state, built from the real components and the real copy, so a state
 * that regresses in the app is visible here too.
 */
import { For, type JSX } from "solid-js";
import { Button, EmptyState, Eyebrow, IconButton, Kbd, SegmentedControl, SidebarItem, Spinner, TextField } from "~/components";
import { Archive, Books, Close, Doc, Plus, Search } from "~/design/icons";
import s from "./States.module.css";

function Frame(props: { label: string; children: JSX.Element; class?: string }) {
  return (
    <section class={s.frame} aria-label={props.label}>
      <Eyebrow class={s.frameLabel}>{props.label}</Eyebrow>
      <div class={s.card} classList={{ [props.class ?? ""]: !!props.class }}>
        {props.children}
      </div>
    </section>
  );
}

function Skeleton(props: { widths: string[] }) {
  return (
    <div class={s.skeleton}>
      <For each={props.widths}>{(w) => <span class={s.skeletonLine} style={{ width: w }} />}</For>
    </div>
  );
}

/** 00S: empty states, inline errors and the states that are not a full screen. */
export function StatesPage() {
  return (
    <main class={s.page}>
      <header class={s.header}>
        <h1 class={s.title}>Projects & shell — states</h1>
        <p class={s.subtitle}>
          Same components as 00B, 00F and 03A. Empty states: 13 px muted text and one primary action. Errors stay
          inline, say what happened and offer one fix.
        </p>
      </header>
      <div class={s.grid}>
        <Frame label="No projects · first launch">
          <EmptyState
            message="Create a project from your university’s template, or bring an existing Typst folder."
            icon={<Doc />}
            action={
              <Button size={30} icon={<Plus />} onClick={() => {}}>
                New Project
              </Button>
            }
            title="Start your thesis"
          />
        </Frame>

        <Frame label="Archive · empty">
          <div class={s.subHead}>
            <span class={s.subTitle}>Archive</span>
            <span class={s.subMeta}>No archived projects</span>
          </div>
          <div class={s.center}>
            <span class={s.disc}>
              <Archive />
            </span>
            <span class={s.centerText}>Archived projects show up here.</span>
          </div>
        </Frame>

        <Frame label="⌘K · no results">
          <div class={s.palette}>
            <div class={s.paletteRow}>
              <Search class={s.paletteIcon} />
              <span class={s.paletteQuery}>transformer sizing laws</span>
              <Kbd keys="esc" variant="small" />
            </div>
            <div class={s.paletteEmpty}>
              <span class={s.paletteEmptyTitle}>No results for “transformer sizing laws”</span>
              <span class={s.paletteEmptyText}>
                Search looks in papers, notes, chapters and projects. Try a title, a cite key or an author.
              </span>
            </div>
            <div class={s.paletteFoot}>Everything · 0 results</div>
          </div>
        </Frame>

        <Frame label="Saving · disk full, permission denied">
          <div class={s.editorStrip}>
            <Skeleton widths={["240px", "320px"]} />
            <div class={s.errorRow}>
              <span class={s.errorDot} />
              <span class={s.errorText}>
                Couldn’t save · Your Mac is out of space. Your text is safe here and saves once there’s room.
              </span>
              <span class={s.errorAction}>Try again</span>
            </div>
          </div>
          <div class={s.editorStrip}>
            <Skeleton widths={["240px", "320px"]} />
            <div class={s.errorRow}>
              <span class={s.errorDot} />
              <span class={s.errorText}>
                Couldn’t save · Paper Writer isn’t allowed to change this project’s folder.
              </span>
              <span class={s.errorAction}>Locate…</span>
            </div>
          </div>
        </Frame>

        <Frame label="Connections · GitHub, offline">
          <div class={s.subHead}>
            <span class={s.subTitle}>History</span>
            <span class={s.subMeta}>24 milestones</span>
          </div>
          <div class={s.rows}>
            <div class={s.row}>
              <span class={s.rowTitle}>GitHub sign-in expired</span>
              <span class={s.rowMeta}>
                <span class={s.rowDetail}>Backups are paused.</span> · <span class={s.link}>Reconnect</span>
              </span>
            </div>
            <div class={s.row}>
              <span class={s.rowTitle}>Offline</span>
              <span class={s.rowMeta}>Backups wait until you’re online.</span>
            </div>
            <div class={s.row}>
              <span class={s.rowTitle}>GitHub didn’t answer</span>
              <span class={s.rowMeta}>
                <span class={s.rowDetail}>Backup failed</span> · <span class={s.link}>Retry</span>
              </span>
            </div>
          </div>
          <p class={s.note}>
            Same rows as the History toolbar subtitle (05K) and Settings › Sync &amp; Backup (10B).
          </p>
        </Frame>

        <Frame label="Component download failed">
          <div class={s.subHead}>
            <span class={s.subTitle}>Components</span>
            <span class={s.subMeta}>Downloaded once, then they work offline</span>
          </div>
          <div class={s.rows}>
            <div class={s.row}>
              <span class={s.rowTitle}>Writing engine</span>
              <span class={s.rowMeta}>Typst 0.15.1 · 14 MB</span>
              <span class={s.rowTrailing}>
                <span class={s.danger}>Couldn’t download</span> · <span class={s.link}>Retry</span>
              </span>
            </div>
            <div class={s.row}>
              <span class={s.rowTitle}>PDF reader</span>
              <span class={s.rowMeta}>PDFium · 6 MB</span>
              <span class={s.rowTrailing}>
                <span class={s.warn}>Offline · will retry</span>
              </span>
            </div>
            <div class={s.row}>
              <span class={s.rowTitle}>Spelling</span>
              <span class={s.rowMeta}>English, German · 3 MB</span>
              <span class={s.rowTrailing}>
                <Spinner size={12} /> <span class={s.rowMeta}>62%</span>
              </span>
            </div>
          </div>
        </Frame>
      </div>
    </main>
  );
}

function FocusSpecimen(props: { label: string; children: JSX.Element }) {
  return (
    <div class={s.specimen}>
      <div class={s.specimenBox}>{props.children}</div>
      <span class={s.specimenLabel}>{props.label}</span>
    </div>
  );
}

/** A11Y: the focus ring on every control, at the shape the component uses. */
export function A11yPage() {
  return (
    <main class={s.page}>
      <header class={s.header}>
        <h1 class={s.title}>Focus, zoom & contrast</h1>
        <p class={s.subtitle}>
          Accessibility looks. None of this changes the default look: rings show only for keyboard focus, the rest only
          when the Mac asks for it.
        </p>
      </header>
      <Frame label="Focus-visible rings · keyboard only · 2 px accent ring, 2 px gap, follows the control’s radius">
        <div class={s.focusRow}>
          <FocusSpecimen label="Button">
            <span class={s.ring}>
              <Button icon={<Plus />} onClick={() => {}}>
                Add Paper
              </Button>
            </span>
          </FocusSpecimen>
          <FocusSpecimen label="Icon button">
            <span class={s.ring}>
              <IconButton variant="plain" label="Close" icon={<Close />} />
            </span>
          </FocusSpecimen>
          <FocusSpecimen label="Sidebar item">
            <div class={s.sidebarSample}>
              <span class={s.ringWide}>
                <SidebarItem id="a11y-citations" icon={<Books size={17} />} label="Citations" count={64} />
              </span>
            </div>
          </FocusSpecimen>
          <FocusSpecimen label="Segmented control">
            <span class={s.ring}>
              <SegmentedControl
                label="Sort"
                value="recent"
                onChange={() => {}}
                options={[
                  { value: "recent", label: "Recent" },
                  { value: "due", label: "Due date" },
                  { value: "az", label: "A–Z" },
                ]}
              />
            </span>
          </FocusSpecimen>
          <FocusSpecimen label="Text field · keeps the 11B focus">
            <span class={s.ring}>
              <TextField label="Name" value="Lena Hoffmann" onInput={() => {}} focused />
            </span>
          </FocusSpecimen>
          <FocusSpecimen label="List row">
            <span class={`${s.ring} ${s.listRow}`}>
              <span class={s.listTitle}>Layered Query-Key Networks for Sequence Transduction</span>
              <span class={s.listMeta}>@ashcombe2017layered</span>
            </span>
          </FocusSpecimen>
          <FocusSpecimen label="Card">
            <span class={`${s.ringWide} ${s.cardSample}`}>
              <span class={s.listTitle}>Neural Ranking…</span>
            </span>
          </FocusSpecimen>
        </div>
      </Frame>
      <p class={s.note}>
        UI zoom 130 %, increased contrast and reduced transparency are token-level
        (<code>html {`{ font-size }`}</code>, <code>@media (prefers-contrast: more)</code>,{" "}
        <code>@media (prefers-reduced-transparency: reduce)</code>); the vitest checks the tokens, this sheet shows
        the ring on every control.
      </p>
      <p class={s.note}>Rings follow the control’s radius and draw on keyboard focus only.</p>
    </main>
  );
}
