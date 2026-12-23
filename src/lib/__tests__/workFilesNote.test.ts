// Plan 177 A1, fix round 2, finding 4: a tool that runs an external program
// can leave a work folder with a copy of the document (another program holds
// a file in it). Rust then sends the event `work-files-left`. The user gets
// the same short note as for a work file of a save that stays.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { renderHook, waitFor } from "@testing-library/react";
import i18n from "@/i18n";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const toastFake = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/toast", () => ({ toast: toastFake }));

import { emitWorkFilesLeft, fakeBridge, resetFakeBridge } from "@/test/fakeTauriBridge";
import { useWorkFilesLeftNote } from "../workFilesNote";

const NOTE = {
  "en-GB": "A temporary copy of the document stays in the app work folder. The app deletes it at the first start at which no program holds it.",
  sk: "Dočasná kópia dokumentu zostala v pracovnom priečinku aplikácie. Aplikácia ju vymaže pri prvom spustení, pri ktorom ju nedrží žiadny program.",
};

async function listening(): Promise<void> {
  await waitFor(() => expect(fakeBridge.onWorkFilesLeft).toHaveBeenCalledTimes(1));
  await Promise.resolve();
}

describe("useWorkFilesLeftNote", () => {
  beforeEach(async () => {
    resetFakeBridge();
    toastFake.mockReset();
    await i18n.changeLanguage("en-GB");
  });

  it.each(["en-GB", "sk"] as const)(
    "shows the note in %s when Rust says that a work folder stays",
    async (language) => {
      await i18n.changeLanguage(language);
      renderHook(() => useWorkFilesLeftNote());
      await listening();

      emitWorkFilesLeft();

      expect(toastFake.mock.calls).toEqual([[{ title: NOTE[language] }]]);
    },
  );

  it("shows no note while no work folder stays", async () => {
    renderHook(() => useWorkFilesLeftNote());
    await listening();

    expect(toastFake).not.toHaveBeenCalled();
  });

  it("shows one note for each work folder that stays", async () => {
    renderHook(() => useWorkFilesLeftNote());
    await listening();

    emitWorkFilesLeft();
    emitWorkFilesLeft();

    expect(toastFake).toHaveBeenCalledTimes(2);
  });

  it("stops listening when the layout unmounts", async () => {
    const { unmount } = renderHook(() => useWorkFilesLeftNote());
    await listening();

    unmount();
    emitWorkFilesLeft();

    expect(toastFake).not.toHaveBeenCalled();
  });
});
