// The colour texts and the model of the wheel (plan 177 A4, step 4). The HSV
// values are those of the standard conversion table for these colours.
import { describe, expect, it } from "vitest";
import { hexToHsv, hsvToHex, parseHex } from "../color";

describe("parseHex", () => {
  it.each([
    ["#1a2b3c", "#1a2b3c"],
    ["1a2b3c", "#1a2b3c"],
    ["#1A2B3C", "#1a2b3c"],
    ["#fa0", "#ffaa00"],
    ["FA0", "#ffaa00"],
    [" #1a2b3c ", "#1a2b3c"],
    ["1a 2b 3c", "#1a2b3c"],
  ])("hex_accepts_rgb_and_rrggbb: %j", (text, hex) => {
    expect(parseHex(text)).toBe(hex);
  });

  it.each(["", "#", "#12", "#1234", "#12345", "#1a2b3g", "#1a2b3c4d5", "red"])("refuses %j", (text) => {
    expect(parseHex(text)).toBeNull();
  });
});

describe("HSV colours", () => {
  it.each([
    ["#ff0000", { h: 0, s: 1, v: 1 }],
    ["#00ff00", { h: 120, s: 1, v: 1 }],
    ["#0000ff", { h: 240, s: 1, v: 1 }],
    ["#ffff00", { h: 60, s: 1, v: 1 }],
    ["#ff00ff", { h: 300, s: 1, v: 1 }],
    ["#ffffff", { h: 0, s: 0, v: 1 }],
    ["#000000", { h: 0, s: 0, v: 0 }],
  ])("reads and writes %s", (hex, hsv) => {
    expect(hexToHsv(hex)).toEqual(hsv);
    expect(hsvToHex(hsv)).toBe(hex);
  });

  it.each(["#1a2b3c", "#dc2626", "#7f8081", "#010203", "#fefdfc"])("gives %s back unchanged", (hex) => {
    expect(hsvToHex(hexToHsv(hex))).toBe(hex);
  });

  it("takes a hue of 360 degrees as red", () => {
    expect(hsvToHex({ h: 360, s: 1, v: 1 })).toBe("#ff0000");
  });
});
