/**
 * One-field popover anchored at its trigger ("New chapter", "New file…",
 * "Rename chapter", "Set target words…"). ↩ confirms, Esc cancels; errors are
 * shown inline.
 */
import { createEffect, createSignal, Show } from "solid-js";
import { Button } from "~/components/Button";
import { Popover, type PopoverAnchor } from "~/components/Popover";
import { TextField } from "~/components/TextField";
import { t } from "~/i18n";
import s from "./PromptPopover.module.css";

export type PromptSpec = {
  title: string;
  placeholder?: string;
  initial?: string;
  confirm: string;
  mono?: boolean;
  hint?: string;
  anchor: PopoverAnchor;
  /** Return an error message to keep the popover open. */
  submit: (value: string) => Promise<string | null | void> | string | null | void;
};

export function PromptPopover(props: { spec: PromptSpec | null; onClose: () => void }) {
  const [value, setValue] = createSignal("");
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);
  createEffect(() => {
    const sp = props.spec;
    setValue(sp?.initial ?? "");
    setError(null);
    setBusy(false);
  });

  const submit = async () => {
    const sp = props.spec;
    if (!sp || busy()) return;
    setBusy(true);
    const err = await sp.submit(value().trim());
    setBusy(false);
    if (err) setError(err);
    else props.onClose();
  };

  return (
    <Popover open={!!props.spec} onClose={props.onClose} anchor={props.spec?.anchor} placement="bottom-start" width={300} label={props.spec?.title}>
      <form
        class={s.form}
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <div class={s.title}>{props.spec?.title}</div>
        <TextField
          value={value()}
          onInput={(v) => {
            setValue(v);
            setError(null);
          }}
          placeholder={props.spec?.placeholder}
          mono={props.spec?.mono}
          error={error()}
          hint={props.spec?.hint}
          data-autofocus
          spellcheck={false}
        />
        <div class={s.actions}>
          <Button variant="secondary" size={30} type="button" onClick={() => props.onClose()}>
            {t("write.prompt.cancel")}
          </Button>
          <Show when={props.spec}>
            <Button variant="primary" size={30} type="submit" loading={busy()} disabled={!value().trim()}>
              {props.spec!.confirm}
            </Button>
          </Show>
        </div>
      </form>
    </Popover>
  );
}
