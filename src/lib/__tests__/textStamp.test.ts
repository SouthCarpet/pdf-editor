// Oracle: plan 177 A5, controller calls 6, 16 and 18, and the brief of part S
// ("Text on a canvas"): the font first, 2000 pixels, a long text gets smaller
// and is never cut.
import { afterEach, describe, expect, it, vi } from "vitest";
import "@/i18n";
import {
  drawTextStamp,
  layoutTextStamp,
  stampDate,
  textStampName,
  type MeasureText,
  type TextStamp,
} from "../textStamp";

const STAMP: TextStamp = {
  text: "Approved",
  secondLine: null,
  date: null,
  color: "#dc2626",
  framed: true,
};

/** Each letter is half as wide as the font is high. */
const measure: MeasureText = (text, font) => text.length * fontSize(font) * 0.5;

function fontSize(font: string): number {
  return Number(/([\d.]+)px/.exec(font)?.[1]);
}

describe("layoutTextStamp", () => {
  it.each([
    ["a short text", "OK"],
    ["a usual text", "Approved"],
    ["the longest text", "W".repeat(60)],
  ])("fits %s into 2000 pixels with nothing cut", (_name, text) => {
    const stamp = { ...STAMP, text, secondLine: "Accounting", date: "26/12/2026" };
    const layout = layoutTextStamp(stamp, 2000, measure);

    expect(Math.max(layout.width, layout.height)).toBe(2000);
    expect(layout.lines).toHaveLength(3);
    for (const line of layout.lines) {
      const size = fontSize(line.font);
      expect(measure(line.text, line.font)).toBeLessThan(layout.width - 2 * layout.frame);
      expect(line.baseline - 0.95 * size).toBeGreaterThan(layout.frame);
      expect(line.baseline + 0.27 * size).toBeLessThan(layout.height - layout.frame);
    }
  });

  it("makes a longer text smaller", () => {
    const sizeOf = (text: string) =>
      fontSize(layoutTextStamp({ ...STAMP, text }, 2000, measure).lines[0].font);
    expect(sizeOf("Approved by the accounting")).toBeLessThan(sizeOf("Approved") / 2);
  });

  it("leaves out an empty second line and the frame", () => {
    const stamp = { ...STAMP, secondLine: "  ", framed: false };
    const layout = layoutTextStamp(stamp, 2000, measure);
    expect(layout.lines.map((line) => line.text)).toEqual(["Approved"]);
    expect(layout.frame).toBe(0);
  });
});

describe("drawTextStamp", () => {
  const drawn: string[] = [];

  /** A canvas that records its texts, and a font that arrives on `arrive`. */
  function setUp() {
    drawn.length = 0;
    const context = {
      font: "",
      measureText: (text: string) => ({ width: measure(text, context.font) }),
      fillText: (text: string) => drawn.push(text),
      beginPath: vi.fn(),
      roundRect: vi.fn(),
      stroke: vi.fn(),
    };
    const canvas = document.createElement("canvas");
    canvas.getContext = vi.fn().mockReturnValue(context);
    const waiting: ((faces: unknown[]) => void)[] = [];
    const load = vi.fn(() => new Promise((resolve) => waiting.push(resolve)));
    Object.defineProperty(document, "fonts", { configurable: true, value: { load } });
    return { canvas, load, arrive: (faces: unknown[]) => waiting.shift()?.(faces) };
  }

  afterEach(() => {
    Reflect.deleteProperty(document, "fonts");
  });

  it("waits for the font of the app and then draws", async () => {
    const { canvas, load, arrive } = setUp();
    const done = drawTextStamp(canvas, STAMP, 2000);
    await Promise.resolve();
    expect(load).toHaveBeenCalledWith('700 100px "Fira Sans"', "Approved");
    expect(drawn).toEqual([]);

    arrive([{}]);
    await done;
    expect(drawn).toEqual(["Approved"]);
    expect(canvas.width).toBe(2000);
  });

  it("draws nothing in another font", async () => {
    const { canvas, arrive } = setUp();
    const done = drawTextStamp(canvas, STAMP, 2000);
    arrive([]);
    await expect(done).rejects.toThrow("The app could not load its font");
    expect(drawn).toEqual([]);
  });

  it("does not draw an older stamp over a newer one", async () => {
    const { canvas, arrive } = setUp();
    const done = drawTextStamp(canvas, STAMP, 2000, () => false);
    arrive([{}]);
    await done;
    expect(drawn).toEqual([]);
  });
});

it("names a stamp by its lines, with the day in the form of the language", () => {
  const date = stampDate(new Date(2026, 11, 26));
  expect(date).toBe("26/12/2026");
  expect(textStampName({ ...STAMP, text: " Paid ", secondLine: "Office", date })).toBe(
    "Paid, Office, 26/12/2026",
  );
});
