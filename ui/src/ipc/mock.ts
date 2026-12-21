/**
 * IPC mocks for vitest (overview §12). `mockCommands({ projects_list: () => … })`
 * installs handlers keyed by the *snake_case* Rust command name.
 */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";

export type Handlers = Record<string, (args: Record<string, unknown>) => unknown>;

export function mockCommands(handlers: Handlers) {
  mockIPC(
    (cmd, args) => {
      const h = handlers[cmd];
      if (!h) throw `unmocked command: ${cmd}`;
      return h((args ?? {}) as Record<string, unknown>);
    },
    // Views subscribe to Tauri events (`outline://changed`, `doc://external`, …);
    // tests deliver them with `emit()` from `@tauri-apps/api/event`.
    { shouldMockEvents: true },
  );
}

export { clearMocks };
