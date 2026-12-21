/**
 * Dev-only component gallery (`#/gallery`, `--screen gallery[-2|-3|-4]`,
 * `--screen gallery-sheet`). Renders every component in its states for visual
 * checks. Excluded from production (App imports it behind `import.meta.env.DEV`).
 */
import { createSignal, For, onMount, Show, untrack, type JSX } from "solid-js";
import * as Icons from "~/design/icons";
import { icons } from "~/design/icons";
import { reducedMotion, setReducedMotionOverride } from "~/design/motion";
import {
  Avatar,
  BigTitleField,
  Button,
  Checkbox,
  CollectionRow,
  ComingSoonPill,
  DocThumb,
  DropZone,
  EmptyState,
  Eyebrow,
  FilterSortButton,
  filterSortSubtitle,
  IconButton,
  Kbd,
  Menu,
  MenuPopover,
  NavArrows,
  OutlineRow,
  PaperThumb,
  Pill,
  Popover,
  ProgressBar,
  ProgressDots,
  RadioGroup,
  SearchField,
  SegmentedControl,
  Select,
  SettingsRow,
  SettingsSection,
  Sheet,
  SidebarItem,
  SidebarSection,
  Spinner,
  StatusIcon,
  TextField,
  toast,
  Toggle,
  ToolbarGroup,
  Tooltip,
  UnofficialPill,
  type MenuEntry,
} from "~/components";
import bottom from "../BottomBar.module.css";
import s from "./Gallery.module.css";
import { A11yPage, StatesPage } from "./States";
import { MotionLab } from "./MotionLab";

const PAGES = [
  { value: "basics", label: "Basics" },
  { value: "controls", label: "Controls" },
  { value: "feedback", label: "Feedback & lists" },
  { value: "overlays", label: "Overlays" },
  { value: "sheet", label: "Sheet" },
  { value: "states", label: "States (00S)" },
  { value: "a11y", label: "Focus & contrast (A11Y)" },
] as const;
type Page = (typeof PAGES)[number]["value"];

function Section(props: { title: string; children: JSX.Element; wide?: boolean }) {
  return (
    <section class={s.section} classList={{ [s.wide!]: props.wide }}>
      <Eyebrow>{props.title}</Eyebrow>
      <div class={s.body}>{props.children}</div>
    </section>
  );
}

function Row(props: { children: JSX.Element; label?: string }) {
  return (
    <div class={s.row}>
      <Show when={props.label}>
        <span class={s.rowLabel}>{props.label}</span>
      </Show>
      {props.children}
    </div>
  );
}

export default function Gallery(props: { page: string }) {
  const [page, setPage] = createSignal<Page>(untrack(() => (PAGES.find((p) => p.value === props.page)?.value ?? "basics") as Page));
  const go = (p: Page) => {
    setPage(p);
    history.replaceState(null, "", `#/gallery/${p}`);
  };
  // The state sheets are full-window reference sheets (00S, A11Y), not specimens
  // of one component on the dev grid.
  if (props.page === "states") return <StatesPage />;
  if (props.page === "a11y") return <A11yPage />;
  if (props.page === "motion") return <MotionLab />;
  return (
    <div class={s.gallery}>
      <header class={s.header}>
        <div>
          <div class={s.title}>Component gallery</div>
          <div class={s.subtitle}>Issue 1 design system · dev only</div>
        </div>
        <SegmentedControl label="Gallery page" options={PAGES} value={page()} onChange={go} />
        <Row label="Reduced motion">
          <Toggle size="sm" label="Reduced motion" checked={reducedMotion()} onChange={(v) => setReducedMotionOverride(v)} />
        </Row>
      </header>
      <div class={s.grid}>
        <Show when={page() === "basics"}>
          <Basics />
        </Show>
        <Show when={page() === "controls"}>
          <Controls />
        </Show>
        <Show when={page() === "feedback"}>
          <Feedback />
        </Show>
        <Show when={page() === "overlays"}>
          <Overlays />
        </Show>
        <Show when={page() === "sheet"}>
          <SheetDemo />
        </Show>
        <Show when={page() === "states"}>
          <StatesPage />
        </Show>
        <Show when={page() === "a11y"}>
          <A11yPage />
        </Show>
      </div>
    </div>
  );
}

function Basics() {
  return (
    <>
      <Section title="Buttons · 30 / 40">
        <Row>
          <Button icon={<Icons.Plus />}>New Project</Button>
          <Button variant="secondary">Secondary</Button>
          <Button variant="plain">Plain</Button>
          <Button variant="link">Show in Finder</Button>
          <Button variant="link" tone="muted">
            I’ll do this later
          </Button>
        </Row>
        <Row>
          <Button icon={<Icons.ExportSmall />}>Export PDF</Button>
          <Button>Continue Writing</Button>
          <Button variant="plain">Cancel</Button>
          <Button>Create</Button>
        </Row>
        <Row>
          <Button size={40} width={280}>
            Continue
          </Button>
          <Button size={40} width={280} icon={<Icons.GitHub />}>
            Connect GitHub
          </Button>
        </Row>
        <Row>
          <Button disabled>Disabled</Button>
          <Button loading>Creating…</Button>
          <Button variant="secondary" comingSoon>
            Import from Overleaf
          </Button>
          <Button variant="link" comingSoon>
            LaTeX
          </Button>
        </Row>
      </Section>
      <Section title="Icon buttons · toolbar group · nav arrows">
        <Row>
          <NavArrows canBack canForward={false} onBack={() => {}} onForward={() => {}} />
          <ToolbarGroup
            label="Tools"
            items={[
              { id: "filter", icon: Icons.Filter, label: "Filter", shortcut: "⌘F" },
              { id: "grid", icon: Icons.GridSmall, label: "Grid" },
              { id: "inspector", icon: Icons.SidebarRight, label: "Inspector", on: true },
            ]}
          />
          <IconButton variant="plain" label="Settings" icon={<Icons.Gear />} />
          <IconButton variant="circle" label="Close" icon={<Icons.Close />} />
          <IconButton variant="plain" label="Disabled" disabled icon={<Icons.Gear />} />
        </Row>
        <Row>
          <SearchField variant="sidebar" placeholder="Search all projects" shortcut="⌘K" onActivate={() => {}} />
          <SearchField variant="toolbar" placeholder="Search library" shortcut="⌘F" value="" onInput={() => {}} />
        </Row>
      </Section>
      <KitControls />
      <Section title="Pills & badges">
        <Row>
          <Pill tone="accent-solid">Recommended</Pill>
          <Pill tone="accent-outline">Free</Pill>
          <Pill tone="accent">NEW</Pill>
          <Pill shape="chip" tone="accent">
            Master’s Thesis
          </Pill>
          <Pill shape="chip" tone="neutral" mono>
            Typst
          </Pill>
        </Row>
        <Row>
          <Pill shape="tag" tone="accent">
            Default
          </Pill>
          <Pill shape="tag" tone="neutral">
            acl.sty
          </Pill>
          <Pill shape="status" tone="success" icon={<Icons.CheckSmall color="var(--c-success)" />}>
            Submitted
          </Pill>
          <Pill shape="pill-md" tone="success" icon={<Icons.CheckBold />}>
            Münster template available
          </Pill>
        </Row>
        <Row>
          <ComingSoonPill />
          <UnofficialPill />
          <Pill tone="warning">Missing DOI</Pill>
          <Pill tone="danger">Key not found</Pill>
        </Row>
      </Section>
      <Section title="Type · eyebrows · kbd">
        <Row>
          <Eyebrow>Continue where you left off</Eyebrow>
          <Eyebrow variant="system">Appearance</Eyebrow>
          <Eyebrow variant="sheet">New project</Eyebrow>
          <Eyebrow variant="strong">3 things to try</Eyebrow>
        </Row>
        <Row>
          <Kbd keys="⌘K" />
          <Kbd keys="⌘⇧P" />
          <Kbd keys="esc" variant="small" />
          <Kbd keys="⌘K" variant="key" />
          <Kbd keys={["@"]} variant="key" />
          <Kbd keys="⌘S" variant="key" />
        </Row>
        <Row>
          <span class="t-title-toolbar">Toolbar title</span>
          <span class="t-meta">Meta 11/14</span>
          <span class="t-cite">@abernathy2020selecting</span>
          <span class="t-serif-quote">“Retrieval helps when it is needed.”</span>
        </Row>
      </Section>
      <Section title={`Icons (${Object.keys(icons).length}) · outline / filled`} wide>
        <div class={s.icons}>
          <For each={Object.entries(icons)}>
            {([name, Icon]) => (
              <Tooltip content={`${name} · outline / filled`}>
                <span class={s.iconPair} tabIndex={0} data-gallery-icon={name}>
                  <Icon />
                  <Icon filled />
                </span>
              </Tooltip>
            )}
          </For>
        </div>
      </Section>
    </>
  );
}

function KitControls() {
  const [show, setShow] = createSignal("unread");
  const [sort, setSort] = createSignal("newest");
  const [open, setOpen] = createSignal(true);
  const sections = () => [
    {
      id: "show",
      label: "Show",
      value: show(),
      onChange: setShow,
      options: [
        { value: "all", label: "All papers", count: 128 },
        { value: "unread", label: "Unread", count: 34 },
        { value: "annotated", label: "Annotated", count: 52 },
        { value: "cited", label: "Cited in my thesis", count: 41 },
      ],
    },
    {
      id: "sort",
      label: "Sort by",
      value: sort(),
      onChange: setSort,
      options: [
        { value: "newest", label: "Newest first" },
        { value: "oldest", label: "Oldest first" },
        { value: "title", label: "Title A–Z" },
        { value: "added", label: "Recently added" },
      ],
    },
  ];
  return (
    <Section title="Issue 5a · shared controls" wide>
      <Row>
        <ToolbarGroup
          label="Reader tools"
          items={[
            { id: "select", icon: Icons.ToolSelect, label: "Select" },
            { id: "highlight", icon: Icons.ToolHighlight, label: "Highlight", on: true },
            { id: "comment", icon: Icons.NotesDoc, label: "Comment" },
          ]}
        />
        <FilterSortButton sections={sections()} open={open()} onOpenChange={setOpen} />
        <Button variant="create" label="Add Paper ⌘N" icon={<Icons.Create />} />
        <IconButton variant="control" label="Select papers" icon={<Icons.SelectMode size={17} />} />
        <IconButton variant="control" label="Select mode" on icon={<Icons.SelectMode size={17} filled />} />
        <IconButton variant="small" label="Close" icon={<Icons.Close />} />
        <div class={s.bottomStage}>
          <div class={`${bottom.bar} ${bottom.line} ${bottom.center} ${s.bottomPill}`}>
            <Icons.ChevronLeft size={16} />
            <span>4 / 19</span>
            <Icons.ChevronRight size={16} />
            <span class={s.bottomDivider} />
            <span class={s.bottomMuted}>−</span>
            <span>110%</span>
            <span class={s.bottomMuted}>+</span>
          </div>
        </div>
      </Row>
      <Row>
        <span class={s.rowLabel}>{filterSortSubtitle({ filter: "Unread", count: 34, total: 128, noun: "papers", sort: "newest first" })}</span>
      </Row>
    </Section>
  );
}

function Controls() {
  const [sort, setSort] = createSignal<"recent" | "due" | "az">("recent");
  const [pane, setPane] = createSignal<"preview" | "notes" | "paper" | "focus">("preview");
  const [degree, setDegree] = createSignal<"bachelor" | "master" | "phd" | "other">("master");
  const [vis, setVis] = createSignal<"private" | "public">("private");
  const [live, setLive] = createSignal<"key" | "pause">("pause");
  const [t1, setT1] = createSignal(true);
  const [t2, setT2] = createSignal(false);
  const [engine, setEngine] = createSignal<"typst" | "latex" | "both">("typst");
  const [write, setWrite] = createSignal<"typst" | "latex">("typst");
  const [check, setCheck] = createSignal(true);
  const [name, setName] = createSignal("Lena Hoffmann");
  const [uni, setUni] = createSignal("University of Münster");
  const [repo, setRepo] = createSignal("masters-thesis");
  const [title, setTitle] = createSignal("When to Retrieve");
  const [font, setFont] = createSignal("jetbrains");
  const [tpl, setTpl] = createSignal("uni-ms");
  return (
    <>
      <Section title="Segmented · toolbar / form / compact / settings">
        <Row>
          <SegmentedControl
            label="Sort"
            value={sort()}
            onChange={setSort}
            options={[
              { value: "recent", label: "Recent" },
              { value: "due", label: "Due date" },
              { value: "az", label: "A–Z" },
            ]}
          />
          <SegmentedControl
            label="Right pane"
            value={pane()}
            onChange={setPane}
            options={[
              { value: "preview", label: "Preview", icon: <Icons.PreviewDoc size={17} /> },
              { value: "notes", ariaLabel: "Notes", icon: <Icons.NotesDoc size={17} /> },
              { value: "paper", ariaLabel: "Paper", icon: <Icons.BookOpenSmall size={17} /> },
              { value: "focus", ariaLabel: "Focus", icon: <Icons.Focus size={17} /> },
            ]}
          />
        </Row>
        <SegmentedControl
          label="Degree"
          variant="form"
          style={{ width: "284px" }}
          value={degree()}
          onChange={setDegree}
          options={[
            { value: "bachelor", label: "Bachelor" },
            { value: "master", label: "Master" },
            { value: "phd", label: "PhD" },
            { value: "other", label: "Other" },
          ]}
        />
        <Row>
          <SegmentedControl
            label="Who can see it"
            variant="compact"
            style={{ width: "184px" }}
            value={vis()}
            onChange={setVis}
            options={[
              { value: "private", label: "Private", icon: <Icons.Lock size={11} /> },
              { value: "public", label: "Public" },
            ]}
          />
          <SegmentedControl
            label="Live preview"
            variant="settings"
            value={live()}
            onChange={setLive}
            options={[
              { value: "key", label: "Every keystroke" },
              { value: "pause", label: "After 400 ms pause" },
            ]}
          />
        </Row>
      </Section>
      <Section title="Toggles · checkbox">
        <Row>
          <Toggle label="Back up automatically" checked={t1()} onChange={setT1} />
          <Toggle label="Off" checked={t2()} onChange={setT2} />
          <Toggle label="Small" size="sm" checked={t1()} onChange={setT1} />
          <Toggle label="Disabled" checked disabled onChange={() => {}} />
          <Checkbox checked={check()} onChange={setCheck}>
            Save a version on export
          </Checkbox>
          <Checkbox checked={false} onChange={() => {}} disabled>
            Disabled
          </Checkbox>
        </Row>
      </Section>
      <Section title="Radio cards (11C)">
        <RadioGroup
          label="Writing engine"
          variant="card"
          value={engine()}
          onChange={setEngine}
          options={[
            {
              value: "typst",
              title: "Typst",
              badge: <Pill tone="accent-solid">Recommended</Pill>,
              description: "Modern and fast. Your PDF updates while you type.",
              extra: (
                <span class={s.extra}>
                  <Icons.Download color="var(--c-text-3)" /> ≈ 40 MB · installs in under a minute
                </span>
              ),
            },
            { value: "latex", title: "LaTeX", description: "The long-time standard.", comingSoon: true },
            { value: "both", title: "Both", description: "Start in Typst, open older LaTeX projects too.", comingSoon: true },
          ]}
        />
      </Section>
      <Section title="Radio rows (00C) · selects">
        <RadioGroup
          label="Write in"
          value={write()}
          onChange={setWrite}
          options={[
            {
              value: "typst",
              title: "Typst",
              badge: <span class={s.recommended}>Recommended</span>,
              description: "Instant live preview, readable syntax, friendly error messages.",
            },
            { value: "latex", title: "LaTeX", description: "For university .cls templates and existing Overleaf projects.", comingSoon: true },
          ]}
        />
        <Row>
          <Select
            label="Font"
            mono
            value={font()}
            onChange={setFont}
            options={[
              { value: "jetbrains", label: "JetBrains Mono" },
              { value: "sf", label: "SF Mono" },
            ]}
          />
          <span class={s.rowLabel}>Template</span>
          <Select
            label="Template"
            variant="inline"
            value={tpl()}
            onChange={setTpl}
            adornment={<UnofficialPill />}
            options={[
              { value: "uni-ms", label: "Uni Münster", trailing: <UnofficialPill /> },
              { value: "plain", label: "Plain Report" },
              { value: "ieee", label: "IEEE Conference", comingSoon: true },
            ]}
          />
        </Row>
      </Section>
      <Section title="Text fields (11B / 11F) · big title (00C)" wide>
        <div class={s.fields}>
          <TextField label="Full name" value={name()} onInput={setName} />
          <TextField
            label="University"
            value={uni()}
            onInput={setUni}
            focused
            suffix={
              <Pill shape="pill-md" tone="success" icon={<Icons.CheckBold />}>
                Münster template available
              </Pill>
            }
          />
          <TextField label="Repository name" mono prefix="github.com/lenahoffmann/" value={repo()} onInput={setRepo} />
          <TextField label="Field of study" placeholder="e.g. Computer Science" value="" onInput={() => {}} error="Name already taken" />
        </div>
        <div style={{ width: "600px" }}>
          <BigTitleField ariaLabel="Working title" value={title()} onInput={setTitle} placeholder="Working title" />
        </div>
      </Section>
    </>
  );
}

function Feedback() {
  const [step, setStep] = createSignal(1);
  const [pct, setPct] = createSignal(0.64);
  const [drop, setDrop] = createSignal(false);
  return (
    <>
      <Section title="Progress · dots · spinner · status">
        <Row>
          <ProgressBar value={pct()} label="Download" style={{ width: "160px" }} />
          <ProgressBar value={pct()} height={4} track="row" style={{ width: "160px" }} />
          <ProgressBar indeterminate style={{ width: "160px" }} />
          <Button variant="secondary" onClick={() => setPct((p) => (p > 0.9 ? 0.1 : p + 0.25))}>
            Step
          </Button>
        </Row>
        <Row>
          <ProgressDots count={8} index={step()} label="Onboarding step" />
          <ProgressDots count={6} index={step() % 6} variant="pager" />
          <Button variant="secondary" onClick={() => setStep((i) => (i + 1) % 8)}>
            Next
          </Button>
        </Row>
        <Row>
          <Spinner />
          <Spinner tone="muted" size={16} />
          <span class={s.onAccent}>
            <Spinner tone="onAccent" size={14} />
          </span>
          <StatusIcon state="waiting" />
          <StatusIcon state="active" />
          <StatusIcon state="done" />
          <StatusIcon state="failed" />
        </Row>
        <Row>
          <Avatar name="Lena Hoffmann" />
          <Avatar name="Lena Hoffmann" size={36} gradient="github" badge />
          <PaperThumb />
          <PaperThumb highlighted />
        </Row>
      </Section>
      <Section title="Sidebar rows">
        <div class={s.sidebarSample}>
          <SidebarSection title="Research">
            <SidebarItem id="g1" icon={<Icons.Books size={17} filled />} label="Library" count="128" selected ownPill />
            <SidebarItem id="g2" icon={<Icons.BookOpen size={17} />} label="Reading" count={3} />
            <SidebarItem id="g3" icon={<Icons.Pencil size={17} />} label="Manuscript" />
            <SidebarItem id="g4" icon={<Icons.Clock size={17} />} label="History" count="v24" />
            <SidebarItem id="g5" icon={<Icons.Export size={17} />} label="Disabled" disabled />
          </SidebarSection>
          <SidebarSection title="Collections">
            <CollectionRow label="Retrieval" count={34} color="var(--c-accent)" />
            <CollectionRow label="To Read" count={17} color={null} />
          </SidebarSection>
          <SidebarSection title="Outline">
            <OutlineRow chapter={{ number: 2, title: "Background", done: true }} />
            <OutlineRow
              chapter={{ number: 3, title: "Retrieval Strategies", current: true, progress: 0.6, sections: ["3.1 Sequence vs. token"] }}
            />
          </SidebarSection>
        </div>
      </Section>
      <Section title="Doc thumbnails · drop zone">
        <Row>
          <div style={{ width: "200px" }}>
            <DocThumb height={200} pageWidth={130} title="When to Retrieve: Adaptive Retrieval" kind="Master’s thesis" author="Lena Hoffmann" />
          </div>
          <div style={{ width: "200px" }}>
            <DocThumb height={200} pageWidth={130} tile="hero" align="center" title="Paper Title Goes Here" />
          </div>
          <DropZone label="Import template" active={drop()} onActivate={() => setDrop((d) => !d)} style={{ width: "200px", height: "200px" }}>
            <span class={s.dropDisc}>
              <Icons.Import color="var(--c-accent)" />
            </span>
            <span class={s.dropTitle}>Import template…</span>
            <span class="t-mono-hint">.typ, .cls or a folder</span>
          </DropZone>
        </Row>
      </Section>
      <Section title="Empty state · settings rows">
        <EmptyState
          title="No papers yet"
          message="Drop PDFs here or add a paper by DOI."
          icon={<Icons.Books size={17} />}
          action={<Button icon={<Icons.Plus />}>Add Paper</Button>}
        />
        <SettingsSection title="Appearance">
          <SettingsRow title="Line numbers" control={<Toggle size="sm" label="Line numbers" checked onChange={() => {}} />} />
          <SettingsRow
            title="Wrap long lines"
            subtitle="Soft-wraps at the pane edge — the .typ source is never changed."
            control={<Toggle size="sm" label="Wrap" checked onChange={() => {}} />}
          />
          <SettingsRow title="Typst version" subtitle="Pinned for this thesis." control={<Button variant="link">Change…</Button>} />
        </SettingsSection>
      </Section>
    </>
  );
}

const MENU: MenuEntry[] = [
  { kind: "header", label: "Switch project" },
  { id: "p1", label: "Master’s Thesis", subtitle: "Retrieval-Augmented LMs · Typst", icon: <Icons.Doc />, checked: true },
  { id: "p2", label: "Sparse vs. Dense Retrieval: A Survey", subtitle: "Seminar paper · LaTeX", icon: <Icons.Doc />, checked: false },
  { id: "p3", label: "Evaluating RAG under Distribution Shift", subtitle: "Workshop paper · Typst", icon: <Icons.Doc />, checked: false },
  { kind: "separator" },
  { id: "all", label: "All Projects", icon: <Icons.GridMenu />, shortcut: "⌘⇧P" },
  { id: "new", label: "New Project…", icon: <Icons.PlusMenu />, shortcut: "⌘⇧N", tone: "accent" },
];

function Overlays() {
  const [open, setOpen] = createSignal(false);
  const [menuOpen, setMenuOpen] = createSignal(false);
  let anchor!: HTMLButtonElement;
  let menuAnchor!: HTMLButtonElement;
  const showToast = () =>
    toast.show({
      title: "Exported Thesis_v24.pdf",
      meta: "PDF/A-2b validated · 42 pages",
      timestamp: "now",
      actions: [
        { label: "Show in Finder", onClick: () => {} },
        { label: "Open", onClick: () => {} },
      ],
    });
  onMount(() => {
    setOpen(true);
    showToast();
  });
  return (
    <>
      <Section title="Popover (glass, anchored, flips/shifts)">
        <Row>
          <Button ref={anchor} variant="secondary" onClick={() => setOpen((o) => !o)}>
            Toggle popover
          </Button>
          <Button ref={menuAnchor} variant="secondary" onClick={() => setMenuOpen((o) => !o)}>
            Menu popover (00E)
          </Button>
          <Button variant="secondary" onClick={showToast}>
            Show toast
          </Button>
          <Tooltip content="Coming in a later update.">
            <Button variant="link">Hover for tooltip</Button>
          </Tooltip>
        </Row>
        <Popover open={open()} onClose={() => setOpen(false)} anchor={() => anchor} width={300} autoFocus={false}>
          <div class={s.popBody}>
            <Eyebrow>Cite key</Eyebrow>
            <span class="t-cite">@corrigan2024segmentlevel</span>
            <span class="t-meta">Corrigan et al. · ICLR 2024 · 12 highlights</span>
          </div>
        </Popover>
        <MenuPopover
          open={menuOpen()}
          onClose={() => setMenuOpen(false)}
          anchor={() => menuAnchor}
          material="menu"
          width={356}
          label="Switch project"
          filterable
          items={MENU}
          onSelect={(id) => toast.show({ title: `Selected ${id}`, tone: "info" })}
        />
      </Section>
      <Section title="Menu (inline, keyboard: ↑↓ ↩, type to filter)">
        <div class={s.menuSample}>
          <Menu items={MENU} label="Switch project" filterable onSelect={(id) => toast.show({ title: `Selected ${id}`, tone: "info" })} />
        </div>
      </Section>
    </>
  );
}

function SheetDemo() {
  const [open, setOpen] = createSignal(true);
  const [title, setTitle] = createSignal("When to Retrieve");
  return (
    <>
      <Section title="Sheet (Esc closes, ⌘↩ confirms, focus trapped)">
        <Button onClick={() => setOpen(true)}>Open sheet</Button>
      </Section>
      <Sheet open={open()} onClose={() => setOpen(false)} onConfirm={() => setOpen(false)} label="New project">
        <div class={s.sheetBody}>
          <div class={s.sheetHead}>
            <Eyebrow variant="sheet">New project</Eyebrow>
            <Button variant="link" tone="muted">
              Import existing project…
            </Button>
          </div>
          <div class={s.sheetPrompt}>What’s the working title?</div>
          <BigTitleField ariaLabel="Working title" value={title()} onInput={setTitle} data-autofocus />
          <div class={s.sheetFoot}>
            <span class={s.sheetNote}>Saved to ~/Thesis · version history on from the first keystroke</span>
            <Button size={30} variant="plain" onClick={() => setOpen(false)}>
              Cancel
            </Button>
            <Button size={30} onClick={() => setOpen(false)}>
              Create
            </Button>
          </div>
        </div>
      </Sheet>
    </>
  );
}
