import { splitProps, type JSX } from "solid-js";

/**
 * Props every icon accepts. `size` sets the rendered width in px (height keeps
 * the Paper aspect ratio). Strokes/fills default to `currentColor`, so an icon
 * takes the surrounding text color unless `color` is given. `strokeWidth`
 * overrides every stroke (Paper uses a few weights of the same glyph).
 * `filled` picks the selected/toggled-on twin when the glyph has one.
 */
export type IconProps = Omit<JSX.SvgSVGAttributes<SVGSVGElement>, "color" | "stroke-width"> & {
  size?: number;
  class?: string;
  color?: string;
  strokeWidth?: number;
  /** Selected / toggled-on form when the glyph has one (white cut-outs). */
  filled?: boolean;
  /** Accessible name; without it the icon is decorative (`aria-hidden`). */
  title?: string;
};

export type IconComponent = ((props: IconProps) => JSX.Element) & { iconName: string };

/** `sw(1.2)` = the Paper stroke width unless overridden by the `strokeWidth` prop. */
export type Body = (sw: (paperWidth: number) => number) => JSX.Element;

/** Outline `off` form plus the optional filled `on` twin. */
export type IconDefinition = { off: Body; on?: Body; strokeWidth?: number; size?: number };

/**
 * Define an icon from Paper's exact SVG. `w`/`h` = the Paper viewBox (and the
 * default rendered size). Pass one body for outline-only glyphs, or
 * `{ off, on }` when the glyph has a filled twin.
 */
export function createIcon(name: string, w: number, h: number, icon: Body | IconDefinition): IconComponent {
  const definition: IconDefinition = typeof icon === "function" ? { off: icon } : icon;
  const Icon = (props: IconProps) => {
    const [local, rest] = splitProps(props, ["size", "class", "color", "strokeWidth", "filled", "title"]);
    const width = () => local.size ?? definition.size ?? w;
    const body = () => (local.filled && definition.on ? definition.on : definition.off);
    return (
      <svg
        width={width()}
        height={(width() * h) / w}
        viewBox={`0 0 ${w} ${h}`}
        fill="none"
        stroke={local.color ?? "currentColor"}
        color={local.color}
        stroke-width={local.strokeWidth ?? definition.strokeWidth}
        stroke-linecap="round"
        stroke-linejoin="round"
        class={local.class}
        role={local.title ? "img" : undefined}
        aria-hidden={local.title ? undefined : "true"}
        data-icon={name}
        data-filled={local.filled ? "true" : undefined}
        {...rest}
      >
        {local.title && <title>{local.title}</title>}
        {body()((d) => local.strokeWidth ?? d)}
      </svg>
    );
  };
  return Object.assign(Icon, { iconName: name });
}
