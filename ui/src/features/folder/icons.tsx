/**
 * Folder pane glyphs (Paper 03F; image/PDF glyphs follow the same 14 px
 * document style since the artboard shows no such rows). Kept with the feature
 * so the shared icon set stays the editor slice's.
 */
import type { JSX } from "solid-js";
import { Dynamic } from "solid-js/web";
import type { FileNodeKind } from "~/ipc/client";
import { createIcon, FolderSmall, type IconComponent } from "~/design/icons";

const PAGE = "M3.5 1.75h4.5l2.5 2.5v8a.5.5 0 0 1-.5.5h-6.5a.5.5 0 0 1-.5-.5v-10a.5.5 0 0 1 .5-.5z";

/** Disclosure chevron (10, points right; rotated 90° when expanded). */
export const Disclosure = createIcon("folder-disclosure", 10, 10, (sw) => (
  <path d="M4 2.5l2.5 2.5L4 7.5" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
));

/** `.typ` (page with lines). */
export const FileTyp = createIcon("file-typ", 14, 14, (sw) => (
  <>
    <path d={PAGE} stroke-width={sw(1.1)} stroke-linejoin="round" />
    <path d="M8 1.75v2.5h2.5M5 7.25h4M5 9.75h2.5" stroke-width={sw(1.1)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** Plain text / other files (blank page). */
export const FilePlain = createIcon("file-plain", 14, 14, (sw) => (
  <>
    <path d={PAGE} stroke-width={sw(1.1)} stroke-linejoin="round" />
    <path d="M8 1.75v2.5h2.5" stroke-width={sw(1.1)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** `.bib` (quote marks; Paper draws it in a 16 viewBox at 14 px). */
export const FileBib = createIcon("file-bib", 16, 16, (sw) => (
  <path
    d="M4 3.5h3.2v3.2c0 2-1 3.6-3 4.3M9.2 3.5h3.2v3.2c0 2-1 3.6-3 4.3"
    stroke-width={sw(1.3)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

/** `.toml` (sliders). */
export const FileToml = createIcon("file-toml", 14, 14, (sw) => (
  <>
    <path d="M2 4.5h10M2 9.5h10" stroke-width={sw(1.1)} stroke-linecap="round" />
    <circle cx="5" cy="4.5" r="1.5" fill="var(--c-bg)" stroke-width={sw(1.1)} />
    <circle cx="9" cy="9.5" r="1.5" fill="var(--c-bg)" stroke-width={sw(1.1)} />
  </>
));

/** Images (frame with a hill and a sun). */
export const FileImage = createIcon("file-image", 14, 14, (sw) => (
  <>
    <rect x="1.75" y="2.25" width="10.5" height="9.5" rx="1.25" stroke-width={sw(1.1)} />
    <circle cx="5" cy="5.25" r="1" stroke-width={sw(1.1)} />
    <path d="M2 10.25l3-3 2.25 2.25 1.75-1.75 3 3" stroke-width={sw(1.1)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** PDFs (page with a placed block). */
export const FilePdf = createIcon("file-pdf", 14, 14, (sw) => (
  <>
    <path d={PAGE} stroke-width={sw(1.1)} stroke-linejoin="round" />
    <path d="M8 1.75v2.5h2.5" stroke-width={sw(1.1)} stroke-linecap="round" stroke-linejoin="round" />
    <rect x="5" y="7" width="4" height="3.25" rx="0.5" stroke-width={sw(1.1)} />
  </>
));

/** Header "Reveal in Finder" (folder with an outgoing arrow). */
export const RevealInFinder = createIcon("reveal-in-finder", 14, 14, (sw) => (
  <>
    <path
      d="M6.5 11.75H2.75a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h2.6l1.3 1.5h4.6a1 1 0 0 1 1 1V6.5"
      stroke-width={sw(1.2)}
      stroke-linecap="round"
      stroke-linejoin="round"
    />
    <path d="M9 8.5h3.5V12M12.5 8.5L8.5 12.5" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

const BY_KIND: Record<FileNodeKind, IconComponent> = {
  folder: FolderSmall,
  typ: FileTyp,
  bib: FileBib,
  toml: FileToml,
  image: FileImage,
  pdf: FilePdf,
  text: FilePlain,
  other: FilePlain,
};

export function FileKindIcon(props: { kind: FileNodeKind; size?: number }): JSX.Element {
  return <Dynamic component={BY_KIND[props.kind] ?? FilePlain} size={props.size ?? 14} />;
}
