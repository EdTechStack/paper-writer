import { afterEach, describe, expect, it, vi } from "vitest";
import { toast } from "~/components/Toast";
import { dispatch } from "~/shell/actions";
import { setManuscriptApi, type ManuscriptApi } from "~/features/write/manuscriptApi";
import { setWriteSessionForTests, type WriteSessionStore } from "~/features/write/session";
import { setOpenFile } from "~/features/write/seams";
import "~/features/blocks/insertActions";

function api(over: Partial<ManuscriptApi> = {}): ManuscriptApi {
  return {
    projectId: "p1",
    ready: () => true,
    open: () => {},
    openFile: () => "main.typ",
    back: () => {},
    forward: () => {},
    setPane: () => {},
    reveal: () => {},
    view: () => undefined,
    markEdited: () => {},
    fileLoaded: () => true,
    closeFile: () => {},
    openAddMenu: () => {},
    ...over,
  };
}

function session(readOnly: boolean): WriteSessionStore {
  return {
    projectId: "p1",
    info: () => ({
      project_id: "p1",
      root: "/tmp/p1",
      main: "main.typ",
      files: [],
      typst_version: "0.15.1",
      engine_installed: true,
      read_only: readOnly,
      last_compile: null,
      ui_state: null,
    }),
    error: () => null,
    compile: () => null,
    status: () => "idle",
    packages: () => [],
    diagnostics: () => [],
    reload: async () => {},
  };
}

const lastToast = () => toast.list().at(-1)?.title;

afterEach(() => {
  setManuscriptApi(null);
  setWriteSessionForTests("p1", null);
  setOpenFile(null);
  toast.clear();
  vi.restoreAllMocks();
});

describe("app-wide block commands", () => {
  it("outside the Manuscript view Insert Block… and Save as Block… ask for a text file", () => {
    setManuscriptApi(null);
    dispatch("block.insert");
    expect(lastToast()).toBe("Open a text file first");
    toast.clear();
    dispatch("block.save");
    expect(lastToast()).toBe("Open a text file first");
  });

  it("Insert Block… opens the menu with the search cursor in a normal manuscript", () => {
    const openAddMenu = vi.fn();
    setManuscriptApi(api({ openAddMenu }));
    setWriteSessionForTests("p1", session(false));
    const before = toast.list().length;
    dispatch("block.insert");
    expect(openAddMenu).toHaveBeenCalledWith(true);
    expect(toast.list()).toHaveLength(before);
  });

  it("Insert Block… and Save as Block… in a read-only project say the project is read-only", () => {
    const openAddMenu = vi.fn();
    setManuscriptApi(api({ openAddMenu }));
    setWriteSessionForTests("p1", session(true));
    dispatch("block.insert");
    expect(openAddMenu).not.toHaveBeenCalled();
    expect(lastToast()).toBe("This project is read-only");
    toast.clear();
    dispatch("block.save");
    expect(lastToast()).toBe("This project is read-only");
  });
});
