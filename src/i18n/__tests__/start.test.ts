// Plan 177 A3 P1: the first language, through the real start of
// `src/i18n/index.ts`. Each test starts the app modules anew with its own
// localStorage, browser languages and `start_language` answer.
// Oracle: controller calls 2 to 4 of the task file and the rows of the brief
// "States and damaged input".
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const { startLanguage } = vi.hoisted(() => ({ startLanguage: vi.fn() }));
vi.mock("@/bindings", () => ({ commands: { startLanguage } }));

const APP_KEY = "pdf-editor-app";
const DETECTOR_KEY = "i18nextLng";

/** The `pdf-editor-app` blob of 1.1.0 with `language` and other settings. */
const appBlob = (language: unknown) =>
  JSON.stringify({ state: { language, defaultZoom: 1.5 }, version: 0 });

interface Start {
  /** Raw text of `pdf-editor-app`. */
  app?: string;
  detector?: string;
  /** The `start_language` of `settings.json`; `null` when there is none. */
  setup?: string | null;
  browser?: string[];
}

/** The value of `language` in `pdf-editor-app`; `null` when none is stored. */
function storedChoice(): unknown {
  const raw = localStorage.getItem(APP_KEY);
  return raw === null ? null : (JSON.parse(raw).state.language ?? null);
}

/** Loads the app modules again, as a new start of the app does. */
async function startAgain(setup: string | null = null, browser = ["de-DE"]) {
  vi.spyOn(navigator, "languages", "get").mockReturnValue(browser);
  startLanguage.mockReset().mockResolvedValue({ status: "ok", data: setup });
  vi.resetModules();
  const { default: i18n, startI18n } = await import("@/i18n");
  const { useAppStore } = await import("@/stores/appStore");
  await startI18n();
  return { i18n, useAppStore };
}

async function start({ app, detector, setup = null, browser = ["de-DE"] }: Start) {
  localStorage.clear();
  if (app !== undefined) localStorage.setItem(APP_KEY, app);
  if (detector !== undefined) localStorage.setItem(DETECTOR_KEY, detector);
  return startAgain(setup, browser);
}

beforeEach(() => {
  localStorage.clear();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("the old value en", () => {
  // M1, false alarm: a stored Slovak choice is not touched.
  it("keeps_a_stored_sk_as_sk", async () => {
    const { i18n } = await start({ app: appBlob("sk"), detector: "sk", browser: ["de-DE"] });

    expect(i18n.resolvedLanguage).toBe("sk");
    expect(i18n.t("common:settings")).toBe("Nastavenia");
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual(["sk", "sk"]);
    expect(startLanguage).not.toHaveBeenCalled();
  });

  // M1, missed case: the stored English stays English with a German browser.
  it("opens_a_stored_en_in_english_not_in_the_browser_language", async () => {
    const { i18n } = await start({ app: appBlob("en"), detector: "en", browser: ["de-DE"] });

    expect(i18n.resolvedLanguage).toBe("en-GB");
    expect(i18n.t("common:settings")).toBe("Settings");
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual(["en-GB", "en-GB"]);
  });

  it("moves a stored en to en-US for an American browser", async () => {
    const { i18n } = await start({ app: appBlob("en"), detector: "en", browser: ["en-US"] });

    expect(i18n.resolvedLanguage).toBe("en-US");
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual(["en-US", "en-US"]);
  });

  it("moves an en that only the old language cache holds", async () => {
    const { i18n } = await start({ detector: "en", setup: "sk", browser: ["de-DE"] });

    expect(i18n.resolvedLanguage).toBe("en-GB");
    expect(storedChoice()).toBe("en-GB");
  });

  it("keeps a stored sk that only the old language cache holds", async () => {
    const { i18n } = await start({ detector: "sk", browser: ["en-US"] });

    expect(i18n.resolvedLanguage).toBe("sk");
    expect(storedChoice()).toBe("sk");
  });
});

describe("start_language of the setup", () => {
  // M2, missed case: the first start follows the setup, not the browser.
  it("opens_the_first_start_in_the_setup_language", async () => {
    const { i18n } = await start({ setup: "sk", browser: ["de-DE"] });

    expect(i18n.resolvedLanguage).toBe("sk");
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual(["sk", "sk"]);
  });

  // M2, false alarm: a later choice of the user wins on each later start.
  it("lets_a_stored_choice_win_over_start_language_on_each_later_start", async () => {
    const first = await start({ setup: "sk" });
    first.useAppStore.getState().setLanguage("en-US");

    const second = await startAgain("sk");
    const third = await startAgain("sk");

    expect([second.i18n.resolvedLanguage, third.i18n.resolvedLanguage]).toEqual(["en-US", "en-US"]);
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual(["en-US", "en-US"]);
  });

  it("uses en-GB and stores no choice for a language with no folder yet", async () => {
    const { i18n } = await start({ setup: "de", browser: ["sk-SK"] });

    expect(i18n.resolvedLanguage).toBe("en-GB");
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual([null, null]);
  });

  it("uses the browser language for an unknown code", async () => {
    const { i18n } = await start({ setup: "xx", browser: ["sk-SK"] });

    expect(i18n.resolvedLanguage).toBe("sk");
    expect(storedChoice()).toBeNull();
  });

  it.each([
    ["the command fails", () => Promise.reject(new Error("ipc down"))],
    ["the command reports an error", async () => ({ status: "error", error: {} })],
  ])("starts with the browser language when %s", async (_case, answer) => {
    localStorage.clear();
    vi.spyOn(navigator, "languages", "get").mockReturnValue(["sk-SK"]);
    startLanguage.mockReset().mockImplementation(answer);
    vi.resetModules();
    const { default: i18n, startI18n } = await import("@/i18n");

    await startI18n();

    expect(i18n.resolvedLanguage).toBe("sk");
    // Not a choice: the next start asks for the setup language again.
    expect(storedChoice()).toBeNull();
  });

  it("does not finish the start before the answer is there", async () => {
    localStorage.clear();
    let answer = (_value: unknown) => {};
    startLanguage.mockReset().mockReturnValue(new Promise((resolve) => (answer = resolve)));
    vi.resetModules();
    const { startI18n } = await import("@/i18n");
    let done = false;

    const started = startI18n().then(() => (done = true));
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(done).toBe(false);
    answer({ status: "ok", data: null });
    await started;
    expect(done).toBe(true);
  });
});

// Oracle: Step 3 of part P1b and the brief row "start_language never
// answers": the app starts after at most 2 seconds with the next source, and a
// late answer changes nothing.
describe("a start_language that is slow", () => {
  /** A start with a Slovak browser and an answer that the test sends. */
  async function startWaiting() {
    vi.useFakeTimers();
    localStorage.clear();
    vi.spyOn(navigator, "languages", "get").mockReturnValue(["sk-SK"]);
    let answer = (_value: unknown) => {};
    startLanguage.mockReset().mockReturnValue(new Promise((resolve) => (answer = resolve)));
    vi.resetModules();
    const { default: i18n, startI18n } = await import("@/i18n");
    const state = { done: false };
    void startI18n().then(() => (state.done = true));
    return { i18n, state, answer: (value: unknown) => answer(value) };
  }

  afterEach(() => {
    vi.useRealTimers();
  });

  it("starts with the next source after 2 seconds when no answer comes", async () => {
    const { i18n, state } = await startWaiting();

    await vi.advanceTimersByTimeAsync(1999);
    expect(state.done).toBe(false);
    await vi.advanceTimersByTimeAsync(1);

    expect(state.done).toBe(true);
    expect(i18n.resolvedLanguage).toBe("sk");
    expect(storedChoice()).toBeNull();
  });

  it("changes nothing when the answer comes late", async () => {
    const { i18n, answer } = await startWaiting();

    await vi.advanceTimersByTimeAsync(2000);
    answer({ status: "ok", data: "en-US" });
    await vi.advanceTimersByTimeAsync(10);

    expect(i18n.resolvedLanguage).toBe("sk");
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual([null, null]);
  });
});

describe("nothing stored and damaged input", () => {
  it.each([
    ["sk-SK", "sk"],
    ["de-DE", "en-GB"],
    ["en-US", "en-US"],
  ])("with nothing stored and a %s browser starts in %s, with no stored choice", async (tag, code) => {
    const { i18n } = await start({ browser: [tag] });

    expect(i18n.resolvedLanguage).toBe(code);
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual([null, null]);
  });

  it.each([
    ["broken JSON", "{not json"],
    ["an unknown language code", appBlob("zz")],
    ["a number as the language", appBlob(7)],
    ["no language field", JSON.stringify({ state: { defaultZoom: 1.5 }, version: 0 })],
    ["no state", JSON.stringify(null)],
  ])("goes to the next source when pdf-editor-app holds %s", async (_case, app) => {
    const { i18n } = await start({ app, setup: "sk" });

    expect(i18n.resolvedLanguage).toBe("sk");
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual(["sk", "sk"]);
  });

  it("keeps the other stored settings when the language cannot be used", async () => {
    const { useAppStore } = await start({ app: appBlob("zz"), setup: "sk" });

    expect(useAppStore.getState().defaultZoom).toBe(1.5);
  });

  it("removes an unknown code from both places when no source is left", async () => {
    const { i18n } = await start({ app: appBlob("zz"), detector: "zz", browser: ["de-DE"] });

    expect(i18n.resolvedLanguage).toBe("en-GB");
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual([null, null]);
  });

  it("lets pdf-editor-app win over the language cache and makes both equal", async () => {
    const { i18n } = await start({ app: appBlob("sk"), detector: "en-US" });

    expect(i18n.resolvedLanguage).toBe("sk");
    expect([storedChoice(), localStorage.getItem(DETECTOR_KEY)]).toEqual(["sk", "sk"]);
  });

  it("keeps the choice for this run when localStorage refuses a write", async () => {
    const refuse = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    vi.spyOn(navigator, "languages", "get").mockReturnValue(["de-DE"]);
    startLanguage.mockReset().mockResolvedValue({ status: "ok", data: "sk" });
    vi.resetModules();
    const { default: i18n, startI18n } = await import("@/i18n");
    const { useAppStore } = await import("@/stores/appStore");

    await startI18n();
    expect(i18n.resolvedLanguage).toBe("sk");

    useAppStore.getState().setLanguage("en-US");
    await vi.waitFor(() => expect(i18n.resolvedLanguage).toBe("en-US"));
    refuse.mockRestore();
  });
});
