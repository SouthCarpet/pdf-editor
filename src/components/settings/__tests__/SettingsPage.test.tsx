// Plan 177 A3 P3, Step 5: the version shows near the top of Settings, with the
// update check. About keeps it too.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import i18n from "@/i18n";
import { useUpdateStore } from "@/stores/updateStore";
import { SettingsPage } from "../SettingsPage";

vi.mock("@/bindings", () => ({
  commands: {
    buildInfo: vi.fn(async () => ({ version: "1.2.0", commit: "0123456789ab", dirty: false })),
    getUpdatePrefs: vi.fn(async () => ({
      status: "ok",
      data: { enabled: false, answered: true, skipped_version: null, notice_hidden: false },
    })),
  },
}));
// The sections between have their own tests.
vi.mock("../GeneralSettings", () => ({ GeneralSettings: () => <section aria-label="appearance" /> }));
vi.mock("../SavingOpeningSettings", () => ({ SavingOpeningSettings: () => null }));
vi.mock("../ComponentsSettings", () => ({ ComponentsSettings: () => null }));
vi.mock("../ShortcutSettings", () => ({ ShortcutSettings: () => null }));

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  useUpdateStore.setState(useUpdateStore.getInitialState(), true);
});

describe("SettingsPage", () => {
  it("shows the version beside the update check, right after Appearance, and in About at the end", async () => {
    render(<SettingsPage />);
    const updates = screen.getByRole("region", { name: "Updates" });
    expect(await within(updates).findByText("Version 1.2.0")).toBeInTheDocument();
    expect(within(updates).getByRole("switch", { name: "Check GitHub for new versions" })).toBeInTheDocument();

    const regions = screen.getAllByRole("region").map((region) => region.getAttribute("aria-label") ?? region.getAttribute("aria-labelledby"));
    expect(regions.slice(0, 2)).toEqual(["appearance", "updates-heading"]);
    expect(regions.at(-1)).toBe("build-info-heading");
    const about = screen.getByRole("region", { name: "About PDF Editor" });
    expect(await within(about).findByText("1.2.0")).toBeInTheDocument();
  });
});
