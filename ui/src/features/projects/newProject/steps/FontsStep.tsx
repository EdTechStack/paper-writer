/** 18M Which font, which parts? — typical fonts, any installed font, a font file, any size and parts. */
import { createEffect, createMemo, createSignal, For, on, onCleanup, Show } from "solid-js";
import { Popover, Spinner, Toggle } from "~/components";
import { ChevronDownSmall, ChevronUpSmall, Lock, Search } from "~/design/icons";
import { t } from "~/i18n";
import {
  ALL_PARTS,
  defaultBodySize,
  defaultFontName,
  effectiveParts,
  isFontPath,
  shortFontName,
  type PartKey,
} from "../model";
import { flowPreview, flowPreviewError } from "../preview";
import {
  flowAnswers,
  flowCaps,
  flowCtx,
  setFlowBodyFont,
  setFlowBodySize,
  setFlowPart,
} from "../store";
import s from "./steps.module.css";

function familyCss(name: string): string {
  if (isFontPath(name)) return "serif";
  const lower = name.toLowerCase();
  if (lower.includes("sans")) return `"${name}", sans-serif`;
  if (lower.includes("computer modern")) return `"STIX Two Text", "${name}", serif`;
  return `"${name}", serif`;
}

function sampleSize(q: number): number {
  return q === 10 ? 13 : q === 11 ? 15 : 17;
}

export function FontsStep() {
  const a = () => flowAnswers()!;
  const caps = () => flowCaps();
  const [fontOpen, setFontOpen] = createSignal(false);
  const [query, setQuery] = createSignal("");
  const [active, setActive] = createSignal(0);
  const [fontFileError, setFontFileError] = createSignal<string | null>(null);
  const [fileErrorFor, setFileErrorFor] = createSignal<string | null>(null);
  let prevFont: string | null | undefined;
  let pickAnchor: HTMLElement | undefined;

  const typical = () => caps()?.typicalFonts ?? [];
  const selected = () => a().bodyFont ?? defaultFontName(caps());
  const isCustom = () => {
    const v = a().bodyFont;
    if (!v) return false;
    if (isFontPath(v)) return true;
    return !typical().some((f) => f.toLowerCase() === v.toLowerCase());
  };
  const visibleCards = () => {
    const rows = typical();
    if (rows.length > 0) return rows;
    if (caps()?.fixedFontReason) return rows;
    // A template with fonts but no usual list: show a few installed ones.
    return (caps()?.fonts ?? []).slice(0, 3).map((f) => f.name);
  };
  const customName = () => {
    const v = a().bodyFont ?? "";
    return isFontPath(v) ? shortFontName(v) || v.split(/[\\/]/).pop() || v : v;
  };

  const chooseFamily = (name: string) => {
    setFontFileError(null);
    setFileErrorFor(null);
    setFontOpen(false);
    setQuery("");
    if (name.toLowerCase() === defaultFontName(caps()).toLowerCase()) setFlowBodyFont(null);
    else setFlowBodyFont(name);
  };

  const pickFontFile = async () => {
    const picked = await (async () => {
      try {
        const { open } = await import("@tauri-apps/plugin-dialog");
        return (await open({
          multiple: false,
          directory: false,
          filters: [{ name: "Font", extensions: ["ttf", "otf", "ttc"] }],
        })) as string | string[] | null;
      } catch {
        return null;
      }
    })();
    const path = Array.isArray(picked) ? picked[0] : picked;
    if (!path) return;
    if (!/\.(ttf|otf|ttc)$/i.test(path)) {
      setFontFileError(t("newProject.fonts.notFont"));
      setFontOpen(false);
      setQuery("");
      return;
    }
    setFontFileError(null);
    setFileErrorFor(null);
    setFontOpen(false);
    setQuery("");
    const cur = flowAnswers();
    if (!cur) return;
    prevFont = cur.bodyFont;
    setFlowBodyFont(path);
  };

  // The backend is the one that reads a font file: a bad file makes the preview
  // fail with a clear reason; keep the old font and say why.
  createEffect(() => {
    const err = flowPreviewError();
    const font = a().bodyFont;
    if (!err || !font || !isFontPath(font) || fileErrorFor() === font) return;
    if (!/font|typeface|\.ttf|\.otf/i.test(err)) return;
    setFontFileError(/not a font/i.test(err) ? t("newProject.fonts.notFont") : err);
    setFileErrorFor(font);
    const back = prevFont;
    prevFont = undefined;
    setFlowBodyFont(back === undefined ? null : back);
  });

  const quickSizes = () => {
    const sizes = caps()?.sizes ?? [];
    const base = [10, 11, 12].filter((n) => sizes.length === 0 || sizes.includes(n));
    return base.length > 0 ? base : [10, 11, 12];
  };
  const size = () => a().bodySize ?? defaultBodySize(caps());
  const setSize = (value: number) => {
    if (!Number.isFinite(value)) return;
    if (!(caps()?.sizes ?? []).includes(value)) return;
    setFlowBodySize(value === defaultBodySize(caps()) ? null : value);
  };
  const stepSize = (dir: 1 | -1) => {
    const sizes = caps()?.sizes ?? [];
    if (sizes.length === 0) return;
    const cur = size();
    const at = sizes.indexOf(cur);
    const next = at >= 0 ? sizes[Math.min(sizes.length - 1, Math.max(0, at + dir))] : cur;
    if (next !== undefined && next !== cur) setSize(next);
  };

  const families = () => {
    const typ = new Set(typical().map((x) => x.toLowerCase()));
    return (caps()?.fonts ?? [])
      .map((f) => f.name)
      .filter((name) => !typ.has(name.toLowerCase()));
  };
  const filtered = createMemo(() => {
    const q = query().trim().toLowerCase();
    const rows = families();
    if (!q) return rows;
    return rows.filter((name) => name.toLowerCase().includes(q));
  });
  createEffect(
    on(query, () => setActive(0), { defer: true }),
  );
  const moveActive = (dir: 1 | -1) => {
    const rows = filtered();
    if (rows.length === 0) return;
    setActive((i) => Math.max(0, Math.min(rows.length - 1, i + dir)));
  };

  const popKey = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      e.stopPropagation();
      moveActive(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      e.stopPropagation();
      moveActive(-1);
    } else if (e.key === "Enter") {
      const rows = filtered();
      const hit = rows[Math.min(active(), rows.length - 1)];
      if (hit) {
        e.preventDefault();
        e.stopPropagation();
        chooseFamily(hit);
      }
    }
  };

  const missingFaces = () => {
    const name = selected();
    const family = (caps()?.fonts ?? []).find((f) => f.name.toLowerCase() === name.toLowerCase());
    const fromFamily = family?.missing_faces ?? [];
    if (fromFamily.length > 0) return fromFamily;
    return flowPreview()?.missing_faces ?? [];
  };
  const missingText = () => missingFaces().join(", ");

  const partsList = () => ALL_PARTS.filter((key) => (caps()?.parts ?? []).includes(key));

  const anchor = () => pickAnchor ?? null;
  onCleanup(() => setFontOpen(false));

  return (
    <>
      <div class={`${s.label} ${s.blockLabel} ${s.fontSectionLabel}`}>{t("newProject.fonts.font")}</div>
      <div class={s.fontGrid}>
        <For each={visibleCards()}>
          {(name) => {
            const on = () => !isCustom() && selected().toLowerCase() === name.toLowerCase();
            return (
              <button
                type="button"
                role="radio"
                aria-checked={on()}
                tabIndex={on() ? 0 : -1}
                data-font={name}
                data-autofocus={on() ? "" : undefined}
                class={s.fontCard}
                classList={{ [s.fontSelected!]: on() }}
                onClick={() => chooseFamily(name)}
              >
                <span class={s.fontSample} style={{ "font-family": familyCss(name) }}>
                  {t("newProject.fonts.sampleText")}
                </span>
                <span class={s.fontNameRow}>
                  <span class={s.fontName}>{name}</span>
                </span>
              </button>
            );
          }}
        </For>

        <Show
          when={!caps()?.fixedFontReason}
          fallback={null}
        >
          <Show
            when={isCustom()}
            fallback={
              <button
                type="button"
                ref={(el) => (pickAnchor = el)}
                class={s.chooseCard}
                aria-haspopup="dialog"
                aria-expanded={fontOpen()}
                onClick={() => setFontOpen((v) => !v)}
              >
                <span class={s.choosePlus} aria-hidden="true">
                  +
                </span>
                <span class={s.chooseText}>
                  <span class={s.chooseTitle}>{t("newProject.fonts.chooseAnother")}</span>
                  <span class={s.chooseSub}>{t("newProject.fonts.fontsOnThis")}</span>
                </span>
              </button>
            }
          >
            <button
              type="button"
              ref={(el) => (pickAnchor = el)}
              class={s.fontCard}
              classList={{ [s.fontSelected!]: true }}
              aria-haspopup="dialog"
              aria-expanded={fontOpen()}
              data-custom-font
              onClick={() => setFontOpen(true)}
            >
              <span class={s.fontSample} style={{ "font-family": familyCss(customName()) }}>
                {t("newProject.fonts.sampleText")}
              </span>
              <span class={s.fontNameRow}>
                <span class={s.fontName}>{customName()}</span>
                <span class={s.fontChange}>{t("newProject.fonts.change")}</span>
              </span>
            </button>
          </Show>
        </Show>
      </div>

      <Show when={caps()?.fixedFontReason}>
        {(reason) => (
          <div class={s.fixedLine}>
            <Lock size={12} color="var(--c-text-3)" />
            <span>{reason()}</span>
          </div>
        )}
      </Show>
      <Show when={fontFileError()}>
        <div class={s.fontFileError} role="alert">
          {fontFileError()}
        </div>
      </Show>
      <Show when={missingText()}>
        <div class={s.missingFaces} data-missing-faces>
          {t("newProject.fonts.missingFaces", { faces: missingText() })}
        </div>
      </Show>

      <Popover
        open={fontOpen()}
        onClose={() => {
          setFontOpen(false);
          setQuery("");
        }}
        anchor={anchor}
        placement="bottom-start"
        material="glass"
        width={300}
        label={t("newProject.fonts.chooseAnother")}
      >
        <div class={s.fontPop} onKeyDown={popKey}>
          <label class={s.fontSearch}>
            <Search size={14} />
            <input
              data-autofocus
              value={query()}
              placeholder={t("newProject.fonts.search")}
              spellcheck={false}
              autocomplete="off"
              aria-label={t("newProject.fonts.search")}
              aria-controls="np-font-list"
              onInput={(e) => setQuery(e.currentTarget.value)}
            />
          </label>
          <div
            id="np-font-list"
            class={s.fontList}
            role="listbox"
            aria-label={t("newProject.fonts.search")}
          >
            <Show
              when={(caps()?.fonts ?? []).length > 0}
              fallback={
                <div class={s.fontEmpty}>
                  <Spinner size={12} label={t("newProject.fonts.looking")} /> {t("newProject.fonts.looking")}
                </div>
              }
            >
              <Show
                when={filtered().length > 0}
                fallback={<div class={s.fontEmpty}>{t("newProject.fonts.notFound")}</div>}
              >
                <For each={filtered()}>
                  {(name, i) => (
                    <button
                      type="button"
                      role="option"
                      aria-selected={i() === active()}
                      tabIndex={-1}
                      class={s.fontRow}
                      classList={{ [s.fontRowActive!]: i() === active() }}
                      style={{ "font-family": familyCss(name) }}
                      onPointerMove={() => setActive(i())}
                      onClick={() => chooseFamily(name)}
                    >
                      {name}
                    </button>
                  )}
                </For>
              </Show>
            </Show>
          </div>
          <button type="button" class={s.fontAdd} onClick={() => void pickFontFile()}>
            <span aria-hidden="true">+</span>
            <span>{t("newProject.fonts.addFile")}</span>
          </button>
        </div>
      </Popover>

      <div class={s.sizeRow}>
        <div class={s.quickSizes} role="radiogroup" aria-label={t("newProject.fonts.sizeNote")}>
          <For each={quickSizes()}>
            {(q) => {
              const on = () => size() === q;
              return (
                <button
                  type="button"
                  role="radio"
                  aria-checked={on()}
                  tabIndex={on() ? 0 : -1}
                  class={s.quickSize}
                  classList={{ [s.quickSizeActive!]: on() }}
                  onClick={() => setSize(q)}
                >
                  <span class={s.quickAg} style={{ "font-size": `${sampleSize(q)}px` }}>
                    {t("newProject.fonts.sizeSample")}
                  </span>
                  <span class={s.quickLabel}>{t("newProject.fonts.sizeValue", { size: q })}</span>
                </button>
              );
            }}
          </For>
        </div>
        <div class={s.anySize}>
          <label class={s.sizeField}>
            <input
              class={s.sizeInput}
              type="number"
              min={6}
              max={24}
              step={0.5}
              aria-label={t("newProject.fonts.sizeLabel")}
              value={size()}
              onInput={(e) => {
                const v = Number(e.currentTarget.value);
                if (e.currentTarget.value.trim() !== "") setSize(v);
              }}
            />
            <span class={s.sizePt}>{t("newProject.fonts.pt")}</span>
          </label>
          <div class={s.stepper}>
            <button
              type="button"
              class={s.stepBtn}
              aria-label={t("newProject.fonts.larger")}
              onClick={() => stepSize(1)}
            >
              <ChevronUpSmall size={10} color="var(--c-text-3)" />
            </button>
            <button
              type="button"
              class={s.stepBtn}
              aria-label={t("newProject.fonts.smaller")}
              onClick={() => stepSize(-1)}
            >
              <ChevronDownSmall size={10} color="var(--c-text-3)" />
            </button>
          </div>
        </div>
        <span class={s.sizeHelp}>{t("newProject.fonts.sizeNote")}</span>
      </div>

      <Show when={partsList().length > 0}>
        <div class={s.partsBlock}>
          <div class={`${s.label} ${s.blockLabel}`}>{t("newProject.fonts.parts")}</div>
          <div class={s.partsGrid}>
            <For each={partsList()}>
              {(key) => {
                const label = () => t(`newProject.fonts.part.${key}` as never);
                const desc = () => t(`newProject.fonts.part.${key}.desc` as never);
                const on = () => effectiveParts(a(), flowCtx()!).includes(key);
                return (
                  <div class={s.partRow} data-part={key}>
                    <span class={s.partText}>
                      <span class={s.partLabel}>{label()}</span>
                      <span class={s.partDesc}>{desc()}</span>
                    </span>
                    <Toggle
                      size="sm"
                      label={label()}
                      checked={on()}
                      onChange={(v) => setFlowPart(key as PartKey, v)}
                    />
                  </div>
                );
              }}
            </For>
          </div>
        </div>
      </Show>
    </>
  );
}
