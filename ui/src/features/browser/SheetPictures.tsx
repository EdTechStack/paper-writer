/**
 * The three drawn pictures of the setup sheet (21D/21E): HTML + CSS + SVG only,
 * built from the app's tokens. No screenshots and no logos.
 */
import { Show, type JSX } from "solid-js";
import { FolderGlyph } from "./icons";
import s from "./SheetPictures.module.css";

function Frame(props: { children: JSX.Element; tab?: boolean; title?: string; windowClass?: string }) {
  return (
    <div class={s.picture}>
      <div class={`${s.window} ${props.windowClass ?? ""}`}>
        <div class={s.titlebar} />
        <span class={`${s.dot} ${s.dotClose}`} />
        <span class={`${s.dot} ${s.dotMin}`} />
        <span class={`${s.dot} ${s.dotMax}`} />
        <Show when={props.tab}>
          <span class={s.tab} />
        </Show>
        <Show when={props.title}>
          <span class={s.windowTitle}>{props.title}</span>
        </Show>
        {props.children}
      </div>
    </div>
  );
}

function Toggle(props: { class?: string; size?: "full" | "small" }) {
  return (
    <span class={`${s.toggle} ${props.size === "small" ? s.toggleSmall : ""} ${props.class ?? ""}`}>
      <span class={s.knob} />
    </span>
  );
}

function Pointer(props: { class?: string; small?: boolean }) {
  return (
    <svg class={`${s.pointer} ${props.small ? s.pointerSmall : ""} ${props.class ?? ""}`} viewBox="0 0 13 17" aria-hidden="true">
      <path d="M1.5 1.5l10 9.5h-4.5l2.5 5-2.5 1-2.5-5-3 3z" fill="var(--c-text)" stroke="var(--c-bg)" />
    </svg>
  );
}

function ExtCard(props: { class?: string }) {
  return (
    <span class={`${s.extCard} ${props.class}`}>
      <i class={s.lineStrong} />
      <i class={s.lineMid} />
      <i class={s.lineSoft} />
    </span>
  );
}

/** Chrome / Edge step 1: the extensions page address highlighted. */
export function AddressPicture(props: { address: string }) {
  return (
    <Frame tab>
      <div class={s.pillField}>
        <span class={s.addressText}>{props.address}</span>
      </div>
      <div class={s.addressHighlight} />
      <i class={`${s.line} ${s.px32} ${s.py88} ${s.w110}`} />
      <i class={`${s.line} ${s.px32} ${s.py104} ${s.w160}`} />
      <i class={`${s.line} ${s.px32} ${s.py116} ${s.w140}`} />
      <i class={`${s.line} ${s.px32} ${s.py128} ${s.w150}`} />
    </Frame>
  );
}

/** Chrome step 2: Developer mode is at the top right. */
export function DevModeRightPicture() {
  return (
    <Frame>
      <span class={s.labelBold}>Extensions</span>
      <span class={s.labelDevRight}>Developer mode</span>
      <Toggle class={s.toggleRight} />
      <div class={`${s.highlight} ${s.hlDevRight}`} />
      <ExtCard class={s.card1} />
      <ExtCard class={s.card2} />
      <ExtCard class={s.card3} />
    </Frame>
  );
}

/** Edge step 2: Developer mode is at the left, at the bottom. */
export function DevModeLeftPicture() {
  return (
    <Frame>
      <div class={s.edgeSidebar} />
      <span class={s.edgeSidebarTitle}>Extensions</span>
      <i class={`${s.line} ${s.exLine1}`} />
      <i class={`${s.line} ${s.exLine2}`} />
      <span class={s.labelDevLeft}>Developer mode</span>
      <Toggle class={s.toggleLeft} size="small" />
      <div class={`${s.highlight} ${s.hlDevLeft}`} />
      <ExtCard class={s.edgeCard1} />
      <ExtCard class={s.edgeCard2} />
    </Frame>
  );
}

/** Chrome / Edge step 3: drag the folder into the dashed drop area. */
export function DragPicture() {
  return (
    <Frame>
      <span class={s.labelBold}>Extensions</span>
      <Toggle class={s.toggleRight} />
      <div class={s.dropZone}>
        <FolderGlyph class={s.folderDrag} width={42} height={33.5} />
        <Pointer class={s.pointerDrag} />
        <span class={s.dropLabel}>Drop to install</span>
      </div>
    </Frame>
  );
}

/** Search step 1: Settings › Extensions. */
export function SearchSettingsPicture() {
  return (
    <Frame title="Settings">
      <div class={s.searchSidebar} />
      <i class={`${s.line} ${s.spx26} ${s.spy48} ${s.w40}`} />
      <i class={`${s.line} ${s.spx26} ${s.spy62} ${s.w46}`} />
      <span class={s.searchSelected}>Extensions</span>
      <div class={`${s.highlight} ${s.hlSearchSelected}`} />
      <i class={`${s.line} ${s.spx26} ${s.spy100} ${s.w36}`} />
      <i class={`${s.line} ${s.spx100} ${s.spy50} ${s.w60} ${s.h7}`} />
      <i class={`${s.line} ${s.spx100} ${s.spy68} ${s.w108}`} />
      <i class={`${s.line} ${s.spx100} ${s.spy80} ${s.w90}`} />
      <i class={`${s.line} ${s.spx100} ${s.spy92} ${s.w100}`} />
    </Frame>
  );
}

/** Search step 2: Load Unpacked at the top right. */
export function LoadUnpackedPicture() {
  return (
    <Frame tab>
      <span class={s.labelBold}>Extensions</span>
      <span class={s.loadButton}>
        <span>Load Unpacked</span>
      </span>
      <div class={`${s.highlight} ${s.hlLoadUnpacked}`} />
      <Pointer class={s.pointerLoad} />
      <span class={`${s.listRow} ${s.lr1}`}>
        <i class={s.line} />
      </span>
      <span class={`${s.listRow} ${s.lr2}`}>
        <i class={s.line} />
      </span>
      <span class={`${s.listRow} ${s.lr3}`}>
        <i class={s.line} />
      </span>
    </Frame>
  );
}

/** Search step 3: choose the folder in the file window and click Load Extension. */
export function ChooseFolderPicture(props: { folderName: string }) {
  return (
    <div class={s.picture}>
      <div class={s.fileWindow}>
        <div class={s.fileSidebar} />
        <i class={`${s.line} ${s.fpx25} ${s.fpy32} ${s.w36}`} />
        <i class={`${s.line} ${s.fpx25} ${s.fpy46} ${s.w42}`} />
        <i class={`${s.line} ${s.fpx25} ${s.fpy60} ${s.w30}`} />
        <div class={s.fileSelected} />
        <FolderGlyph class={s.fileFolder1} width={15} height={12} />
        <span class={s.fileSelectedText}>{props.folderName}</span>
        <FolderGlyph class={s.fileFolder2} width={15} height={12} />
        <i class={`${s.line} ${s.fpx112} ${s.fpy57} ${s.w60}`} />
        <FolderGlyph class={s.fileFolder3} width={15} height={12} />
        <i class={`${s.line} ${s.fpx112} ${s.fpy75} ${s.w48}`} />
        <span class={s.loadExtButton}>Load Extension</span>
        <Pointer class={s.pointerLoadExt} />
      </div>
    </div>
  );
}

/** Folder chip icon for the pointing hand in Search step 3 picture. */
export function TinyFolder(props: { class?: string }) {
  return <FolderGlyph class={props.class} width={15} height={12} />;
}
