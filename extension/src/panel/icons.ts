/** Small SVG icons for the panel, built with DOM calls (never innerHTML). */
const NS = "http://www.w3.org/2000/svg";

export type IconName =
  | "ok"
  | "warn"
  | "bad"
  | "info"
  | "clock"
  | "spin"
  | "check-ok"
  | "check-wait"
  | "check-no"
  | "bigspin"
  | "doc"
  | "refresh"
  | "up"
  | "plus"
  | "caret"
  | "copy"
  | "menu-check";

function svg(
  width: number,
  height: number,
  className?: string,
  viewBox?: string,
): SVGSVGElement {
  const element = document.createElementNS(NS, "svg");
  element.setAttribute("width", String(width));
  element.setAttribute("height", String(height));
  element.setAttribute("viewBox", viewBox ?? `0 0 ${width} ${height}`);
  element.setAttribute("aria-hidden", "true");
  element.setAttribute("focusable", "false");
  if (className) element.setAttribute("class", className);
  return element;
}

function path(d: string, strokeClass: string, width: number): SVGPathElement {
  const element = document.createElementNS(NS, "path");
  element.setAttribute("d", d);
  element.setAttribute("fill", "none");
  element.setAttribute("class", strokeClass);
  element.setAttribute("stroke-width", String(width));
  element.setAttribute("stroke-linecap", "round");
  element.setAttribute("stroke-linejoin", "round");
  return element;
}

function circle(
  cx: number,
  cy: number,
  r: number,
  attrs: Record<string, string>,
): SVGCircleElement {
  const element = document.createElementNS(NS, "circle");
  element.setAttribute("cx", String(cx));
  element.setAttribute("cy", String(cy));
  element.setAttribute("r", String(r));
  for (const [key, value] of Object.entries(attrs)) element.setAttribute(key, value);
  return element;
}

function rect(
  x: number,
  y: number,
  width: number,
  height: number,
  rx: number,
  attrs: Record<string, string>,
): SVGRectElement {
  const element = document.createElementNS(NS, "rect");
  element.setAttribute("x", String(x));
  element.setAttribute("y", String(y));
  element.setAttribute("width", String(width));
  element.setAttribute("height", String(height));
  element.setAttribute("rx", String(rx));
  for (const [key, value] of Object.entries(attrs)) element.setAttribute(key, value);
  return element;
}

export function createIcon(name: IconName): Element {
  switch (name) {
    case "ok": {
      const el = svg(15, 15);
      el.append(
        circle(7.5, 7.5, 7, { class: "ic-fill-success" }),
        path("M4.4 7.7l2.1 2.1 4.1-4.4", "ic-stroke-on-accent", 1.6),
      );
      return el;
    }
    case "warn": {
      const el = svg(15, 15);
      el.append(
        circle(7.5, 7.5, 7, { class: "ic-fill-warning" }),
        path("M7.5 4v4.2M7.5 10.8v.1", "ic-stroke-on-accent", 1.7),
      );
      return el;
    }
    case "bad": {
      const el = svg(15, 15);
      el.append(
        circle(7.5, 7.5, 7, { class: "ic-fill-danger" }),
        path("M5.2 5.2l4.6 4.6M9.8 5.2l-4.6 4.6", "ic-stroke-on-accent", 1.6),
      );
      return el;
    }
    case "info": {
      const el = svg(15, 15);
      el.append(
        circle(7.5, 7.5, 7, { class: "ic-fill-text-4" }),
        path("M7.5 7v4M7.5 4.4v.1", "ic-stroke-on-accent", 1.7),
      );
      return el;
    }
    case "clock": {
      const el = svg(15, 15);
      el.append(
        circle(7.5, 7.5, 6.3, { fill: "none", class: "ic-stroke-text-pill", "stroke-width": "1.4" }),
        path("M7.5 4.4v3.3l2.2 1.4", "ic-stroke-text-pill", 1.4),
      );
      return el;
    }
    case "spin": {
      const el = svg(15, 15);
      el.append(
        circle(7.5, 7.5, 6, { fill: "none", class: "ic-stroke-spinner-track", "stroke-width": "2" }),
        path("M7.5 1.5a6 6 0 0 1 6 6", "ic-stroke-accent", 2),
      );
      return el;
    }
    case "check-ok": {
      const el = svg(14, 14);
      el.append(path("M3 7.4l2.6 2.6L11 4.4", "ic-stroke-success-text", 1.7));
      return el;
    }
    case "check-wait": {
      const el = svg(14, 14);
      el.append(
        circle(7, 7, 5, { fill: "none", class: "ic-stroke-spinner-track", "stroke-width": "1.8" }),
        path("M7 2a5 5 0 0 1 5 5", "ic-stroke-accent", 1.8),
      );
      return el;
    }
    case "check-no": {
      const el = svg(14, 14);
      el.append(
        circle(7, 7, 5, {
          fill: "none",
          class: "ic-stroke-text-5",
          "stroke-width": "1.3",
          "stroke-dasharray": "2.4 2.2",
        }),
      );
      return el;
    }
    case "bigspin": {
      const el = svg(28, 28);
      el.append(
        circle(14, 14, 11, { fill: "none", class: "ic-stroke-spinner-track", "stroke-width": "2.6" }),
        path("M14 3a11 11 0 0 1 11 11", "ic-stroke-accent", 2.6),
      );
      return el;
    }
    case "doc": {
      const el = svg(34, 34);
      el.append(
        path(
          "M20 4H10a2.5 2.5 0 0 0-2.5 2.5v21A2.5 2.5 0 0 0 10 30h14a2.5 2.5 0 0 0 2.5-2.5V10.5L20 4zM19.5 4.5v6.5h6.5",
          "ic-stroke-text-5",
          1.5,
        ),
      );
      return el;
    }
    case "refresh": {
      const el = svg(34, 34);
      el.append(path("M28 17a11 11 0 1 1-3.4-8M25.5 4v5.6h-5.6", "ic-stroke-text-4", 1.8));
      return el;
    }
    case "up": {
      const el = svg(18, 18);
      el.append(
        path("M9 12V3.5M5.8 6.5L9 3.3l3.2 3.2", "ic-stroke-accent", 1.5),
        path("M3.5 11.5v2a1.5 1.5 0 0 0 1.5 1.5h8a1.5 1.5 0 0 0 1.5-1.5v-2", "ic-stroke-accent", 1.5),
      );
      return el;
    }
    case "plus": {
      const el = svg(14, 14);
      el.append(path("M7 3v8M3 7h8", "ic-stroke-text-4", 1.3));
      return el;
    }
    case "caret": {
      const el = svg(8, 12);
      el.append(path("M1.5 4.5L4 2l2.5 2.5M1.5 7.5L4 10l2.5-2.5", "ic-stroke-text-3", 1.2));
      return el;
    }
    case "copy": {
      const el = svg(14, 14);
      el.append(
        rect(4.5, 4.5, 8, 8, 1.8, { fill: "none", class: "ic-stroke-text-3", "stroke-width": "1.2" }),
        path(
          "M9.5 2.8A1.6 1.6 0 0 0 8 1.8H3.4a1.6 1.6 0 0 0-1.6 1.6V8a1.6 1.6 0 0 0 1 1.5",
          "ic-stroke-text-3",
          1.2,
        ),
      );
      return el;
    }
    case "menu-check": {
      const el = svg(12, 12);
      el.append(path("M2.5 6.2l2.3 2.3 4.7-5", "ic-stroke-accent", 1.7));
      return el;
    }
  }
}
