import { Stage } from "~/components/Stage";
import { router } from "~/shell/router";
import s from "./NewProject.module.css";

/** New Project route (Issue 11 §8, 18F–18K). */
export function NewProjectView() {
  const close = () => router.reset({ kind: "home", filter: "all" });
  return (
    <Stage
      current="start"
      order={["start"]}
      classes={{
        root: s.root!,
        dragStrip: s.dragStrip!,
        backRow: s.backRow!,
        back: s.back!,
        stage: s.stage!,
        page: s.page!,
        leaving: s.leaving!,
        progress: s.progress!,
      }}
      close={{ onClick: close, class: s.close! }}
      footer={<div class={s.actions} />}
      footerClass={s.footer}
      renderPage={() => <div />}
    />
  );
}
