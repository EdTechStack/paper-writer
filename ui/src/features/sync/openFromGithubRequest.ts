/** The 00J sheet's open state (kept light: the sheet itself loads on first open). */
import { createSignal } from "solid-js";

const [open, setOpen] = createSignal(false);
export const openFromGithubOpen = open;
export function openOpenFromGithub() {
  setOpen(true);
}
export function closeOpenFromGithub() {
  setOpen(false);
}
