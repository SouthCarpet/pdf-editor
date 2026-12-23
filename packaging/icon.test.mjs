// @vitest-environment node
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";

const icon = readFileSync(
  join(dirname(fileURLToPath(import.meta.url)), "..", "src-tauri", "icons", "icon.ico"),
);

/** `<size> <PNG or BMP>` of every frame. A size byte of 0 means 256. */
function frames(ico) {
  return Array.from({ length: ico.readUInt16LE(4) }, (_, index) => {
    const entry = 6 + 16 * index;
    const offset = ico.readUInt32LE(entry + 12);
    const isPng = ico.toString("latin1", offset + 1, offset + 4) === "PNG";
    return `${ico[entry] || 256} ${isPng ? "PNG" : "BMP"}`;
  });
}

// Oracle: the default icon of Inno Setup 6.7.3 (MAINICON of SetupLdr.e32)
// has BMP frames up to 64 px and one PNG frame of 256 px. `pnpm tauri icon`
// writes PNG frames in every size. This test cannot prove what the Windows
// taskbar shows (docs/release-checklist.md).
it("stores every icon frame below 256 px as BMP when the icon is made again", () => {
  expect(frames(icon)).toEqual(["32 BMP", "16 BMP", "24 BMP", "48 BMP", "64 BMP", "256 PNG"]);
});
