/** 21G: one quiet link in the empty library and in the Add Paper footer. */
import { toast } from "~/components";
import { t } from "~/i18n";
import { openSetupFromLink } from "./store";
import s from "./BrowserLink.module.css";

export function BrowserLink(props: { variant: "empty" | "sheet" }) {
  const run = async (e: MouseEvent) => {
    const r = await openSetupFromLink(e.currentTarget as HTMLElement);
    if (!r.ok) toast.show({ title: t("browser.linkFailed"), meta: r.error.message, tone: "error" });
  };
  return (
    <button type="button" class={`${s.link} ${s[props.variant]}`} onClick={(e) => void run(e)}>
      {t("browser.link")}
    </button>
  );
}
