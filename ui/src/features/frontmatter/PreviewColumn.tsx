import { Show, untrack, type Accessor } from "solid-js";
import { Button } from "~/components/Button";
import type { PreviewOverlay, PreviewPaneProps } from "~/features/preview/api";
import { PreviewPane } from "~/features/preview";
import { editorNav } from "~/features/write/seams";
import { writeSession } from "~/features/write/session";
import type { FrontMatterForm, PageInfo } from "~/ipc/client";
import { t } from "~/i18n";
import { Code, Pointer } from "./icons";
import { fileName } from "./model";
import { TemplateSelect } from "./TemplateSelect";
import s from "./PreviewColumn.module.css";

/**
 * 04A right column: "Preview ● Live", template select, "Open template.typ",
 * the 2-up spread of the parts before/after the main text (focused field's
 * boxes, the page a click found) and the "Click a field or a page" hint.
 */
export function PreviewColumn(props: {
  projectId: string;
  form: FrontMatterForm;
  frozen: boolean;
  pages: (all: PageInfo[]) => number[];
  overlays: Accessor<PreviewOverlay[]>;
  /** Clicks on a page (Issue 2b §B8): never open the source from Document Settings. */
  onPageClick: NonNullable<PreviewPaneProps["onPageClick"]>;
  onTemplateSwitched: () => void;
}) {
  const session = writeSession(untrack(() => props.projectId));
  const live = () => {
    const st = session.status();
    return st !== "crashed" && st !== "not-installed" && session.compile()?.ok !== false;
  };

  const header = (
    <div class={s.header} data-tauri-drag-region>
      <div class={s.title} data-tauri-drag-region>
        <span class={s.heading}>{t("frontmatter.preview")}</span>
        <span class={s.dot} classList={{ [s.dotOff!]: !live() }} aria-hidden="true" />
        <span class={s.live}>{live() ? t("preview.liveShort") : t("frontmatter.paused")}</span>
      </div>
      <TemplateSelect projectId={props.projectId} template={props.form.template} disabled={props.frozen} onSwitched={props.onTemplateSwitched} />
      <Button variant="secondary" class={s.open} icon={<Code />} onClick={() => void editorNav.open({ path: props.form.path })}>
        {t("frontmatter.openFile", { file: fileName(props.form.path) })}
      </Button>
    </div>
  );

  return (
    <div class={s.column}>
      <PreviewPane projectId={props.projectId} variant="spread" header={header} pages={props.pages} overlays={props.overlays} onPageClick={props.onPageClick} />
      <Show when={session.compile()?.pages.length}>
        <div class={s.hintPill} aria-hidden="true">
          <Pointer class={s.hintIcon} />
          <span class={s.hintText}>{t("frontmatter.previewHint")}</span>
        </div>
      </Show>
    </div>
  );
}
