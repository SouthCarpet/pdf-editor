// Plan 177 A3 P4: the interval of the timed save in Settings. Oracle: the P4
// section of the plan (1, 2, 5, 10, 15, 30 and 60 minutes, 2 and 4 hours,
// Off; the default is 5 minutes).
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import i18n from "@/i18n";
import { useAppStore } from "@/stores/appStore";
import { SavingOpeningSettings } from "../SavingOpeningSettings";

vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

const optionTexts = (select: HTMLElement) =>
  [...(select as HTMLSelectElement).options].map((option) =>
    option.text.replace(/[\u00a0\u202f]/g, " "),
  );

describe("the interval of the timed save", () => {
  beforeEach(async () => {
    useAppStore.setState(useAppStore.getInitialState(), true);
    await i18n.changeLanguage("en-GB");
  });

  it("offers ten values in English, with five minutes chosen", () => {
    render(<SavingOpeningSettings />);
    const select = screen.getByRole("combobox", { name: "Save automatically into the file" });

    expect(select).toHaveDisplayValue("5 minutes");
    expect(select).toHaveAccessibleDescription(
      /^Starts after you save the document yourself for the first time\./,
    );
    expect(optionTexts(select)).toEqual([
      "1 minute",
      "2 minutes",
      "5 minutes",
      "10 minutes",
      "15 minutes",
      "30 minutes",
      "1 hour",
      "2 hours",
      "4 hours",
      "Off",
    ]);
  });

  it("uses the plural forms of Slovak", async () => {
    await i18n.changeLanguage("sk");
    render(<SavingOpeningSettings />);

    expect(
      optionTexts(screen.getByRole("combobox", { name: "Automaticky ukladať do súboru" })),
    ).toEqual([
      "1 minúta",
      "2 minúty",
      "5 minút",
      "10 minút",
      "15 minút",
      "30 minút",
      "1 hodina",
      "2 hodiny",
      "4 hodiny",
      "Vypnuté",
    ]);
  });

  it.each([
    ["Off", 0],
    ["4 hours", 240],
  ])("keeps the choice %s", async (label, minutes) => {
    render(<SavingOpeningSettings />);
    const select = screen.getByRole("combobox", { name: "Save automatically into the file" });
    await userEvent.selectOptions(select, label);

    expect(select).toHaveDisplayValue(label);
    expect(useAppStore.getState().autosaveToFileIntervalMin).toBe(minutes);
  });
});
