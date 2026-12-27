import { createEffect, createSignal, on, onMount } from "solid-js";
import type { MenuEntry } from "~/components/Menu";
import { t } from "~/i18n";
import { CitationStyleRowButton } from "~/features/citations/styles/CitationStyleRow";
import { exampleText, examplesFor } from "~/features/citations/styles/examples";
import { citationStyleRevision, openCitationStyleSheet } from "~/features/citations/styles/request";
import { loadStyleTable, styleTable } from "~/features/citations/styles/table";
import { call, commands } from "~/ipc/client";
import { projectById } from "~/shell/stores";
import type { FormContext } from "./context";
import { RowLabel } from "./FieldRows";
import { citationLabel, fontLabel, sizeLabel } from "./model";
import { RowSelect } from "./RowSelect";
import s from "./FieldRows.module.css";

/** TYPOGRAPHY & CITATIONS: Body font (font + size in one menu), Citations. */
export function TypographySection(props: { ctx: FormContext }) {
  const typo = () => props.ctx.store.form()!.typography;
  const frozen = () => props.ctx.store.frozen();
  const [pickerRow, setPickerRow] = createSignal<{ id: string; name: string } | null>(null);
  const refreshPicker = () => {
    void call(commands.citationsPicker(props.ctx.projectId)).then((r) => {
      if (!r.ok) return;
      const row = r.data.styles.find((x) => x.current);
      setPickerRow(row ? { id: row.id, name: row.name } : null);
    });
  };
  onMount(() => {
    void loadStyleTable(true);
    refreshPicker();
  });
  createEffect(
    on(
      citationStyleRevision,
      () => {
        void props.ctx.store.refetch();
        refreshPicker();
      },
      { defer: true },
    ),
  );
  const engine = () => {
    const e = projectById(props.ctx.projectId)?.engine;
    return e === "latex" ? "latex" : "typst";
  };
  const citationRow = () => {
    const id = typo().citation_style;
    const fallback = citationLabel(typo());
    const picked = pickerRow();
    const name =
      picked?.id === id
        ? picked.name
        : (styleTable().find((x) => x.id === id)?.name ?? fallback);
    const ex = examplesFor(engine(), id);
    return { id, name, example: exampleText(ex?.row ?? ex?.single ?? []) };
  };

  const fontItems = (): MenuEntry[] => [
    { kind: "header", label: t("frontmatter.font") },
    ...typo().font_options.map((f) => ({ id: `font:${f}`, label: f, checked: f === typo().body_font })),
    { kind: "separator" },
    { kind: "header", label: t("frontmatter.size") },
    ...typo()
      .size_options.filter((n): n is number => n != null)
      .map((n) => ({ id: `size:${n}`, label: sizeLabel(n), checked: n === typo().body_size })),
  ];

  return (
    <section class={s.section} style={{ "padding-top": "20px" }} aria-labelledby="fm-typography">
      <div class={s.sectionHeader}>
        <h2 id="fm-typography" class={s.eyebrow}>
          {t("frontmatter.typographyCitations")}
        </h2>
      </div>
      <div class={s.row}>
        <RowLabel icon="font" label={t("frontmatter.bodyFont")} />
        <RowSelect
          label={t("frontmatter.bodyFont")}
          value={fontLabel(typo())}
          valueStyle={{ "font-family": `"${typo().body_font}", var(--f-serif)`, "font-size": "14px" }}
          items={fontItems()}
          disabled={frozen()}
          menuWidth={260}
          onSelect={(id) => {
            const [kind, v] = [id.slice(0, id.indexOf(":")), id.slice(id.indexOf(":") + 1)];
            void props.ctx.store.setTypography(kind === "font" ? { body_font: v } : { body_size: Number(v) });
          }}
        />
      </div>
      <div class={s.row}>
        <RowLabel icon="quote" label={t("frontmatter.citations")} />
        <CitationStyleRowButton
          variant="document"
          label={t("frontmatter.citations")}
          name={citationRow().name}
          example={citationRow().example}
          locked={typo().set_by_template}
          disabled={frozen()}
          onClick={() => openCitationStyleSheet({ kind: "document", projectId: props.ctx.projectId })}
        />
      </div>
    </section>
  );
}
