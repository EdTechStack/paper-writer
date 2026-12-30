/**
 * Inline diagnostic card (03E, Paper `MOO-0` › "Error Bubble Row"): a block
 * widget under the error line. White card, 2 px severity border on the left,
 * radius 10, title 13/600 (source token in mono), body with the suggestion in
 * accent mono, link-button actions and the KEY_LABELS.quickFix hint. It never takes focus:
 * pointer-down is swallowed so the caret stays in the editor.
 */
import { t } from "~/i18n";
import { EditorView, WidgetType } from "@codemirror/view";
import { move } from "~/design/motion";
import { KEY_LABELS } from "~/shell/shortcuts";
import type { DiagnosticDto } from "~/ipc/client";
import type { DiagEntry } from "./model";
import { splitTitle } from "./model";
import { packageNeed } from "./latex";

/**
 * Title and body the inline card shows. Missing letters have a shorter card
 * title and explain the cause in one sentence (19D side frame); the problem
 * list keeps the longer title, meta line and button note.
 */
export function cardCopy(dto: DiagnosticDto): { title: string; body: string | null; suggestion: string | null } {
  if (dto.fixes.some((f) => f.action?.kind === "use-system-fonts")) {
    const m = /^(\d+)\s+(letters?)\s/.exec(dto.title);
    const letters = dto.meta?.split(" · line ")[0] ?? "";
    if (m && letters) {
      return {
        title: `${m[1]} ${m[2]} can't be printed`,
        body: `The installed fonts don't have ${letters}. With your computer's fonts they print, but the document may look different on another computer.`,
        suggestion: null,
      };
    }
  }
  return { title: dto.title, body: dto.body ?? null, suggestion: dto.suggestion ?? null };
}

export type CardActions = {
  fix: (view: EditorView, entry: DiagEntry, index: number) => void;
  toggleDetails: (view: EditorView, id: string) => void;
  /** Open the LaTeX build log (Settings › LaTeX "Show build log"). */
  showLog: (view: EditorView) => void;
  /** Ask the LaTeX host to build again after a package install became possible. */
  retry: (view: EditorView) => void;
};

export class DiagnosticCard extends WidgetType {
  constructor(
    readonly entry: DiagEntry,
    readonly token: string,
    readonly details: boolean,
    readonly actions: CardActions,
    readonly latex: boolean,
  ) {
    super();
  }

  eq(other: DiagnosticCard) {
    return (
      other.entry.dto.id === this.entry.dto.id &&
      other.entry.dto.title === this.entry.dto.title &&
      other.entry.dto.body === this.entry.dto.body &&
      other.entry.dto.meta === this.entry.dto.meta &&
      other.entry.fixes.map((f) => f.title).join("\u0000") ===
        this.entry.fixes.map((f) => f.title).join("\u0000") &&
      other.token === this.token &&
      other.details === this.details &&
      other.latex === this.latex
    );
  }

  get estimatedHeight() {
    return this.details ? 140 : 108;
  }

  ignoreEvent() {
    return true;
  }

  toDOM(view: EditorView): HTMLElement {
    const { dto } = this.entry;
    const copy = cardCopy(dto);
    const row = el("div", "tw-diag-cardRow");
    const card = el("div", `tw-diag-card tw-diag-card-${dto.severity}`);
    card.setAttribute("role", dto.severity === "error" ? "alert" : "status");
    card.addEventListener("mousedown", (e) => e.preventDefault());

    const title = el("div", "tw-diag-cardTitle");
    const parts = splitTitle(copy.title, this.token);
    if (parts) {
      const code = el("span", "tw-diag-code");
      code.textContent = parts[1];
      title.append(parts[0], code, parts[2]);
    } else title.textContent = copy.title;
    // The compiler's original message ("Details") is one click on the title away;
    // 03E's actions row shows only the fixes. Without fixes a "Details" link appears.
    const hasDetails = !!dto.message && dto.message !== dto.title;
    if (hasDetails) {
      title.classList.add("tw-diag-toggle");
      title.title = this.details ? t("write.diag.hideMessage") : t("write.diag.showMessage");
      title.addEventListener("click", () => this.actions.toggleDetails(view, dto.id));
    }
    card.append(title);

    if (copy.body || copy.suggestion) {
      const body = el("div", "tw-diag-cardBody");
      if (copy.body) body.append(copy.suggestion ? `${copy.body} ` : copy.body);
      if (copy.suggestion) {
        const s = el("span", "tw-diag-suggestion");
        s.textContent = copy.suggestion;
        body.append(s, "?");
      }
      card.append(body);
    }

    if (this.details) {
      const det = el("div", "tw-diag-details");
      det.textContent = [dto.message, ...dto.hints.map((h) => `hint: ${h}`)].join("\n");
      card.append(det);
    }

    const actions = el("div", "tw-diag-actions");
    this.entry.fixes.forEach((fix, i) => {
      const b = button(fix.title, i === 0 ? "tw-diag-link tw-diag-primary" : "tw-diag-link");
      b.addEventListener("click", () => this.actions.fix(view, this.entry, i));
      actions.append(b);
    });
    const need = this.latex ? packageNeed(dto) : null;
    if (need?.offline) {
      const retry = button(t("write.diag.retry"), this.entry.fixes.length ? "tw-diag-link" : "tw-diag-link tw-diag-primary");
      retry.addEventListener("click", () => this.actions.retry(view));
      actions.append(retry);
    }
    if (this.latex) {
      const log = button(t("write.diag.showBuildLog"), "tw-diag-link");
      log.addEventListener("click", () => this.actions.showLog(view));
      actions.append(log);
    }
    if (hasDetails && !this.entry.fixes.length) {
      const b = button(this.details ? t("write.diag.hideDetails") : t("write.diag.details"), "tw-diag-link tw-diag-muted");
      b.addEventListener("click", () => this.actions.toggleDetails(view, dto.id));
      actions.append(b);
    }
    if (actions.childElementCount) {
      actions.append(el("div", "tw-diag-spacer"));
      if (this.entry.fixes.length) {
        const quickFix = KEY_LABELS.quickFix;
        if (quickFix) {
          const kbd = el("kbd", "tw-diag-kbd");
          kbd.textContent = quickFix;
          kbd.title = t("write.diag.applyFix");
          actions.append(kbd);
        }
      }
      card.append(actions);
    }

    row.append(card);
    try {
      // Grows out of the error line's left marker (C8), interruptible spring.
      card.style.transformOrigin = "left center";
      move(card, { opacity: [0, 1], scale: [0.96, 1], y: [-4, 0] }, "snappy");
    } catch {
      // No animation support (tests): the card simply appears.
    }
    return row;
  }

  /** Leave the same way (C8): a fixed ghost shrinks back into the line while the live row goes. */
  destroy(dom: HTMLElement): void {
    if (typeof document === "undefined" || !dom.isConnected) return;
    const rect = dom.getBoundingClientRect();
    if (rect.width < 1 || rect.height < 1) return;
    const ghost = dom.cloneNode(true) as HTMLElement;
    Object.assign(ghost.style, {
      position: "fixed",
      left: `${rect.left}px`,
      top: `${rect.top}px`,
      width: `${rect.width}px`,
      height: `${rect.height}px`,
      margin: "0",
      pointerEvents: "none",
      zIndex: "70",
      transformOrigin: "left center",
    });
    ghost.setAttribute("aria-hidden", "true");
    document.body.append(ghost);
    const done = () => ghost.remove();
    try {
      move(ghost, { opacity: 0, scale: 0.96 }, "snappy").finished.then(done, done);
    } catch {
      ghost.remove();
    }
  }
}

function el(tag: string, cls: string): HTMLElement {
  const e = document.createElement(tag);
  e.className = cls;
  return e;
}

function button(label: string, cls: string): HTMLButtonElement {
  const b = document.createElement("button");
  b.type = "button";
  b.className = cls;
  b.tabIndex = -1;
  b.textContent = label;
  return b;
}
