// Plan 177 A3 P4, gap (c) of P3: every section of Settings has a heading of
// the same level and style. Oracle: the heading rule of Kaliber,
// `.k-settings-section > h3` in `styles/kaliber.css`.
import { readFileSync } from "node:fs";
import path from "node:path";
import { beforeEach, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import i18n from "@/i18n";
import { SettingsPage } from "../SettingsPage";

const NO_ANSWER = { status: "error", error: { key: "internal", data: { detail: "" } } };
vi.mock("@/bindings", () => ({
  commands: new Proxy({}, {
    get: (_target, name) => async () => (name === "listOcrBackends" ? [] : NO_ANSWER),
  }),
}));
vi.mock("@/tauri/bridge", async () => (await import("@/test/fakeTauriBridge")).fakeBridge);

function addHeadingRule(): void {
  const css = readFileSync(path.resolve(process.cwd(), "src/styles/kaliber.css"), "utf8");
  const rule = css.split("\n").filter((line) => line.startsWith(".k-settings-section > h3"));
  const style = document.createElement("style");
  style.textContent = rule.join("\n");
  document.head.append(style);
}

beforeEach(async () => {
  await i18n.changeLanguage("en-GB");
  addHeadingRule();
});

it.each([
  "Appearance",
  "Updates",
  "Saving and opening",
  "Components",
  "Keyboard shortcuts",
  "About PDF Editor",
])("the section %s has a bold heading of level 3", async (name) => {
  render(<SettingsPage />);

  const heading = await screen.findByRole("heading", { name, level: 3 });

  expect(getComputedStyle(heading).fontWeight).toBe("700");
});
