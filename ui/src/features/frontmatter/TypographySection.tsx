import type { MenuEntry } from "~/components/Menu";
import { t } from "~/i18n";
import type { FormContext } from "./context";
import { RowLabel } from "./FieldRows";
import { citationLabel, fontLabel, sizeLabel } from "./model";
import { RowSelect } from "./RowSelect";
import s from "./FieldRows.module.css";

/** TYPOGRAPHY & CITATIONS: Body font (font + size in one menu), Citations. */
export function TypographySection(props: { ctx: FormContext }) {
  const typo = () => props.ctx.store.form()!.typography;
  const frozen = () => props.ctx.store.frozen();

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
        <RowSelect
          label={t("frontmatter.citations")}
          value={typo().set_by_template ? t("frontmatter.setByTemplate") : citationLabel(typo())}
          items={typo().citation_styles.map((c) => ({ id: c.id, label: c.label, checked: c.id === typo().citation_style }))}
          disabled={frozen() || typo().set_by_template}
          menuWidth={260}
          onSelect={(id) => void props.ctx.store.setTypography({ citation_style: id })}
        />
      </div>
    </section>
  );
}
