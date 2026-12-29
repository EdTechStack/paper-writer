/**
 * Global overlay hosts. Screen agents register content; the shell owns the
 * chrome, motion, focus and keyboard behaviour.
 *
 *   registerOverlay("new-project", NewProjectSheet);   // always mounted; controls its own <Sheet open>
 *   palette.register(CommandPalette);                  // ⌘K content inside the glass palette sheet (00F)
 *   settings.register(SettingsPanel);                  // 10A content inside the 980×680 panel
 *   switcher.register(ProjectSwitcher);                // 00E content inside the menu popover
 *
 *   palette.open(); settings.open("account"); switcher.open();
 */
import { For, Show, type JSX } from "solid-js";
import { Dynamic, Portal } from "solid-js/web";
import { Close } from "~/design/icons";
import { animate, enterSheet, exitSheet } from "~/design/motion";
import { t } from "~/i18n";
import { EmptyState } from "~/components/EmptyState";
import { IconButton } from "~/components/IconButton";
import { Popover } from "~/components/Popover";
import { Sheet } from "~/components/Sheet";
import { trapFocus } from "~/components/lib/focus";
import { createPresence } from "~/components/lib/presence";
import { overlayRoot } from "~/components/lib/overlay";
import { WindowDragStrip } from "~/components/WindowDragStrip";
import s from "./overlays.module.css";

import { palette, registeredOverlays as registered, settings, switcher, switcherAnchor } from "./slots";


function DevPlaceholder(props: { title: string; issue: string }) {
  return (
    <Show when={import.meta.env.DEV}>
      {/* Dev-only placeholder copy: never rendered in production builds. */}
      {/* eslint-disable-next-line local/no-literal-string */}
      <EmptyState title="Coming in a later step" message={`${props.title} content is built in ${props.issue}.`} />
    </Show>
  );
}

// ── Hosts ────────────────────────────────────────────────────────────────────
function PaletteHost() {
  return (
    <Sheet
      open={palette.isOpen()}
      onClose={palette.close}
      width={680}
      material="glass"
      scrim="light"
      top="var(--palette-top)"
      label={t("shell.overlay.searchEverything")}
      closeOnScrim
    >
      <Show
        when={palette.content()}
        fallback={
          <div class={s.palettePlaceholder}>
            {/* eslint-disable-next-line local/no-literal-string -- dev-only placeholder */}
            <DevPlaceholder title="The palette" issue="Issue 1 (palette) / Issue 3" />
          </div>
        }
      >
        {(c) => <Dynamic component={c()} arg={undefined} close={palette.close} />}
      </Show>
    </Sheet>
  );
}

/** 10A: 980×680 window-like panel with scrim and a close circle (not a sheet). */
function SettingsHost() {
  let panel!: HTMLDivElement;
  let scrim!: HTMLDivElement;
  let release: (() => void) | undefined;
  const presence = createPresence(settings.isOpen, {
    enter: (layer) => {
      layer.style.opacity = "1";
      release = trapFocus(panel);
      return enterSheet(panel, scrim);
    },
    exit: () => {
      release?.();
      return exitSheet(panel, scrim);
    },
    reenter: () => animate(panel, { opacity: 1, scale: 1, y: 0 }, { duration: 0.2 }),
  });
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      settings.close();
    }
  };
  return (
    <Show when={presence.mounted()}>
      <Portal mount={overlayRoot()}>
        <div ref={presence.ref} class={s.settingsLayer} data-overlay-layer onKeyDown={onKey}>
          <div ref={scrim} class={s.settingsScrim} onClick={settings.close}>
            <WindowDragStrip />
          </div>
          <div ref={panel} class={`${s.settingsPanel} ${settings.arg() === "shortcuts" ? s.settingsPanelLarge : ""}`} role="dialog" aria-modal="true" aria-label={t("shell.overlay.settings")}>
            <Show
              when={settings.content()}
              fallback={
                // eslint-disable-next-line local/no-literal-string -- dev-only placeholder
                <DevPlaceholder title="Settings" issue="Issue 1 (10A)" />
              }
            >
              {(c) => <Dynamic component={c()} arg={settings.arg()} openSeq={settings.openSeq()} close={settings.close} />}
            </Show>
            <IconButton
              class={s.settingsClose}
              variant="circle"
              label={t("shell.overlay.closeSettings")}
              icon={<Close />}
              onClick={settings.close}
            />
          </div>
        </div>
      </Portal>
    </Show>
  );
}

function SwitcherHost() {
  return (
    <Popover
      open={switcher.isOpen()}
      onClose={switcher.close}
      anchor={switcherAnchor()}
      placement="bottom-start"
      offset={5}
      material="menu"
      width={356}
      label={t("shell.overlay.switchProject")}
      role="menu"
    >
      <Show
        when={switcher.content()}
        fallback={
          // eslint-disable-next-line local/no-literal-string -- dev-only placeholder
          <DevPlaceholder title="The project switcher" issue="Issue 1 (00E)" />
        }
      >
        {(c) => <Dynamic component={c()} arg={undefined} close={switcher.close} />}
      </Show>
    </Popover>
  );
}

/** Mounted once by the shell. */
export function OverlayHost(): JSX.Element {
  return (
    <>
      <For each={registered()}>{(o) => <Dynamic component={o.component} />}</For>
      <PaletteHost />
      <SettingsHost />
      <SwitcherHost />
    </>
  );
}
