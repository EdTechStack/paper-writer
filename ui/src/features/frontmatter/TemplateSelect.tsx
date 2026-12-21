import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { Button } from "~/components/Button";
import { MenuPopover } from "~/components/Menu";
import { UnofficialPill } from "~/components/Pill";
import { t } from "~/i18n";
import { Popover } from "~/components/Popover";
import { bindPress } from "~/design/motion";
import { call, commands, type TemplateBadge, type TemplateOption } from "~/ipc/client";
import { toast } from "~/components/Toast";
import { UpDown } from "./icons";
import s from "./PreviewColumn.module.css";

type Pending = { option: Pick<TemplateOption, "id" | "variant" | "name">; lost: string[]; update: boolean };

const optionId = (o: Pick<TemplateOption, "id" | "variant">) => `${o.id}::${o.variant ?? ""}`;

/**
 * "Template: Uni Münster ⇕" pill with the Unofficial pill (disclaimer tooltip).
 * Switching runs a dry run first; fields the new template doesn't have are
 * listed in a confirmation popover before anything is written. "Update
 * template" appears when a newer adapter version is installed.
 */
export function TemplateSelect(props: { projectId: string; template: TemplateBadge; disabled?: boolean; onSwitched: () => void }) {
  const [open, setOpen] = createSignal(false);
  const [options, setOptions] = createSignal<TemplateOption[]>([]);
  const [pending, setPending] = createSignal<Pending | null>(null);
  const [working, setWorking] = createSignal(false);
  let trigger!: HTMLButtonElement;
  onMount(() => onCleanup(bindPress(trigger, () => !!props.disabled)));

  const loadOptions = async () => {
    const r = await call(commands.frontmatterTemplateOptions(props.projectId));
    if (r.ok) setOptions(r.data);
  };

  const apply = async (p: Pending) => {
    setWorking(true);
    const r = await call(commands.frontmatterSwitchTemplate(props.projectId, p.option.id, p.option.variant ?? null, true));
    setWorking(false);
    setPending(null);
    if (!r.ok) {
      toast.show({ title: p.update ? t("frontmatter.updateFailed") : t("frontmatter.switchFailed"), meta: r.error.message, tone: "error" });
      return;
    }
    toast.show({ title: p.update ? t("frontmatter.updated") : t("frontmatter.switched", { name: p.option.name }), tone: "success", timestamp: "now" });
    props.onSwitched();
  };

  /** Dry run; confirm only when fields would be lost. */
  const choose = async (option: Pending["option"], update = false) => {
    const r = await call(commands.frontmatterSwitchTemplate(props.projectId, option.id, option.variant ?? null, false));
    if (!r.ok) {
      toast.show({ title: t("frontmatter.switchFailed"), meta: r.error.message, tone: "error" });
      return;
    }
    const p = { option, lost: r.data.lost_fields, update };
    if (p.lost.length) setPending(p);
    else await apply(p);
  };

  const name = () => props.template.name;

  return (
    <>
      <Show when={props.template.update_available}>
        <Button
          variant="plain"
          tone="accent"
          class={s.update}
          disabled={props.disabled}
          onClick={() => void choose({ id: props.template.id, variant: props.template.variant, name: name() }, true)}
        >
          {t("frontmatter.updateTemplate")}
        </Button>
      </Show>
      <button
        ref={trigger}
        type="button"
        class={s.templatePill}
        aria-haspopup="menu"
        aria-expanded={open()}
        disabled={props.disabled}
        onClick={() => {
          if (!open()) void loadOptions();
          setOpen((o) => !o);
        }}
      >
        <span class={s.templateName}>{t("frontmatter.templateLabel", { name: name() })}</span>
        <Show when={props.template.unofficial}>
          <UnofficialPill disclaimer={props.template.disclaimer} />
        </Show>
        <UpDown class={s.updown} />
      </button>
      <MenuPopover
        open={open()}
        onClose={() => setOpen(false)}
        anchor={trigger}
        placement="bottom-end"
        width={280}
        label={t("frontmatter.template")}
        items={options().map((o) => ({
          id: optionId(o),
          label: o.name,
          checked: o.current,
          trailing: o.unofficial ? <UnofficialPill /> : undefined,
        }))}
        onSelect={(id) => {
          const o = options().find((x) => optionId(x) === id);
          if (o && !o.current) void choose(o);
        }}
      />
      <Popover
        open={!!pending()}
        onClose={() => setPending(null)}
        anchor={trigger}
        placement="bottom-end"
        material="plain"
        role="dialog"
        label={t("frontmatter.confirmSwitch")}
        width={300}
        autoFocus
      >
        <Show when={pending()}>
          {(p) => (
            <div class={s.confirm}>
              <div class={s.confirmTitle}>{p().update ? t("frontmatter.updateTemplateQuestion") : t("frontmatter.switchQuestion", { name: p().option.name })}</div>
              <div class={s.confirmBody}>
                {p().lost.length === 1 ? t("frontmatter.fieldOne") : t("frontmatter.fieldsMany")} {t("frontmatter.fieldsRemoved")}{" "}
                <code>{"template.typ"}</code>:
              </div>
              <ul class={s.lost}>
                <For each={p().lost}>{(f) => <li>{f}</li>}</For>
              </ul>
              <div class={s.confirmActions}>
                <Button variant="secondary" onClick={() => setPending(null)}>
                  {t("write.prompt.cancel")}
                </Button>
                <Button data-autofocus loading={working()} onClick={() => void apply(p())}>
                  {p().update ? t("frontmatter.update") : t("frontmatter.switchTemplate")}
                </Button>
              </div>
            </div>
          )}
        </Show>
      </Popover>
    </>
  );
}
