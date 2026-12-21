import { createRoot, createSignal } from "solid-js";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { createNameCheck, localNameProblem, NAME_DEBOUNCE_MS, nameMessage } from "../nameCheck";

describe("11F repository name check", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    vi.useRealTimers();
    clearMocks();
  });

  it("validates GitHub naming rules locally", () => {
    expect(localNameProblem("masters-thesis")).toBeNull();
    expect(localNameProblem("my thesis")).toMatch(/letters, numbers/);
    expect(localNameProblem("")).toMatch(/Enter a name/);
    expect(localNameProblem("..")).toMatch(/reserved/);
  });

  it("debounces availability checks to one call per pause (300 ms)", async () => {
    const calls: string[] = [];
    mockCommands({
      github_check_name: ({ name }) => {
        calls.push(name as string);
        return name === "taken-name" ? { status: "taken" } : { status: "available" };
      },
    });
    await createRoot(async (dispose) => {
      const [name, setName] = createSignal("m");
      const check = createNameCheck(name);
      await Promise.resolve();
      expect(check().status).toBe("checking");
      setName("ma");
      setName("mas");
      await vi.advanceTimersByTimeAsync(NAME_DEBOUNCE_MS - 10);
      setName("taken-name");
      expect(calls).toEqual([]);
      await vi.advanceTimersByTimeAsync(NAME_DEBOUNCE_MS);
      expect(calls).toEqual(["taken-name"]);
      expect(check().status).toBe("taken");
      expect(nameMessage(check())).toBe("Name already taken");

      setName("masters-thesis");
      await vi.advanceTimersByTimeAsync(NAME_DEBOUNCE_MS);
      expect(calls).toEqual(["taken-name", "masters-thesis"]);
      expect(check().status).toBe("available");
      expect(nameMessage(check())).toBeNull();

      // Locally invalid names never hit the API.
      setName("bad name");
      await vi.advanceTimersByTimeAsync(NAME_DEBOUNCE_MS);
      expect(calls).toHaveLength(2);
      expect(check().status).toBe("invalid");
      dispose();
    });
  });
});
