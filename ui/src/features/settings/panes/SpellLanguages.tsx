/**
 * Spell-check language picker shared by Settings › Editor and This project ›
 * Writing (the project override). Lists installed and downloadable dictionaries
 * and installs a missing one through the components flow.
 */
import { Channel } from "@tauri-apps/api/core";
import { createResource, createSignal, Show } from "solid-js";
import { Menu, Popover, Spinner } from "~/components";
import selectCss from "~/components/Select.module.css";
import { cx } from "~/components/lib/overlay";
import { ChevronUpDownSmall } from "~/design/icons";
import { call, commands, type InstallProgress, type SpellStatus } from "~/ipc/client";
import { t } from "~/i18n";

export const LANGUAGE_LABEL: Record<string, string> = { en_US: "English (US)", de_DE: "German" };

/** "English (US) + German" · "Off". */
export function spellLabel(active: readonly string[], status: SpellStatus | undefined): string {
  if (!active.length) return "Off";
  const label = (id: string) => status?.languages.find((l) => l.id === id)?.label ?? LANGUAGE_LABEL[id] ?? id;
  return active.map(label).join(" + ");
}

/** Short summary for the override lines: "English" (not "English (US)") · "German" · "Off". */
export function shortSpellLabel(active: readonly string[], status?: SpellStatus): string {
  if (!active.length) return "Off";
  const label = (id: string) => {
    const full = status?.languages.find((l) => l.id === id)?.label ?? LANGUAGE_LABEL[id] ?? id;
    return full === "English (US)" ? "English" : full;
  };
  return active.map(label).join(" + ");
}

export type InstallingDictionary = { label: string; pct: number | null };

export function SpellSelect(props: {
  active: string[];
  onChange: (langs: string[]) => void;
  /** Accessible name of the trigger (e.g. "Spell-check languages"). */
  label: string;
  ariaLabel?: string;
  width?: number;
  /** Install/download error, null when clear. */
  onError?: (msg: string | null) => void;
  onInstalling?: (info: InstallingDictionary | null) => void;
}) {
  const [status, { refetch }] = createResource(async () => {
    const r = await call(commands.spellStatus());
    return r.ok ? r.data : undefined;
  });
  const [open, setOpen] = createSignal(false);
  let trigger!: HTMLButtonElement;

  const languages = () =>
    status()?.languages ??
    Object.entries(LANGUAGE_LABEL).map(([id, label]) => ({ id, label, installed: true, size_bytes: null }));

  const formatSize = (n: number | null | undefined): string => {
    if (n == null) return "the dictionary";
    return n >= 1_000_000 ? `${(n / 1_000_000).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1000))} KB`;
  };

  const install = async (id: string, label: string) => {
    props.onError?.(null);
    props.onInstalling?.({ label, pct: null });
    const channel = new Channel<InstallProgress>();
    channel.onmessage = (p) => {
      const st = p.state;
      if (st.phase === "downloading" && st.total) {
        props.onInstalling?.({ label, pct: Math.round((st.bytes / st.total) * 100) });
      }
    };
    const r = await call(commands.componentsInstall([`dict:${id}`], channel));
    props.onInstalling?.(null);
    if (!r.ok) props.onError?.(`Couldn’t download the ${label} dictionary: ${r.error.message}`);
    void refetch();
  };

  const toggle = (id: string) => {
    const on = props.active.includes(id);
    const order = languages().map((l) => l.id);
    const next = on
      ? props.active.filter((x) => x !== id)
      : [...props.active, id].sort((a, b) => order.indexOf(a) - order.indexOf(b));
    props.onChange(next);
    const lang = languages().find((l) => l.id === id);
    if (!on && lang && !lang.installed) void install(id, lang.label);
  };

  return (
    <>
      <button
        ref={trigger}
        type="button"
        class={cx(selectCss.trigger, selectCss.popup)}
        style={{ "justify-content": "space-between", ...(props.width ? { width: `${props.width}px` } : {}) }}
        aria-haspopup="menu"
        aria-expanded={open()}
        aria-label={props.ariaLabel ?? `${props.label}: ${spellLabel(props.active, status())}`}
        onClick={() => setOpen((v) => !v)}
      >
        <span class={selectCss.value}>{spellLabel(props.active, status())}</span>
        <ChevronUpDownSmall class={selectCss.chevron} />
      </button>
      <Popover
        open={open()}
        onClose={() => setOpen(false)}
        anchor={trigger}
        placement="bottom-end"
        offset={5}
        width={240}
        material="glass"
        role="menu"
        label={props.label}
      >
        <Menu
          label={props.label}
          onClose={() => setOpen(false)}
          onSelect={toggle}
          items={languages().map((l) => ({
            id: l.id,
            label: l.label,
            subtitle: l.installed ? undefined : `Downloads ${formatSize(l.size_bytes)}`,
            checked: props.active.includes(l.id),
          }))}
        />
      </Popover>
    </>
  );
}

/** Inline "Downloading the German dictionary · 40%" detail (Editor + Writing). */
export function InstallingDetail(props: { info: InstallingDictionary | null }) {
  return (
    <Show when={props.info}>
      {(i) => (
        <span>
          <Spinner size={11} tone="muted" />
          {t("shell.settings.editor.downloading")} {i().label} {t("shell.settings.editor.dictionary")}
          {i().pct != null ? ` · ${i().pct}%` : "…"}
        </span>
      )}
    </Show>
  );
}
