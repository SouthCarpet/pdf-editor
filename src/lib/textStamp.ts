// Plan 177 A5 (controller calls 6, 16 and 18): a stamp from text is a picture
// that a canvas draws with the font of the app, so it needs no font on the PC
// and no font in the PDF.
import i18n from "@/i18n";
import { currentLocale } from "@/i18n/format";

/** The long side of a stored text stamp, in pixels. */
export const TEXT_STAMP_SIDE = 2000;

export interface TextStamp {
  text: string;
  /** Null for no line. */
  secondLine: string | null;
  date: string | null;
  color: string;
  framed: boolean;
}

interface StampLine {
  text: string;
  font: string;
  /** Where the baseline of the line starts, from the top of the stamp. */
  baseline: number;
}

export interface TextStampLayout {
  width: number;
  height: number;
  lines: StampLine[];
  frame: number;
}

/** The width of a text in a CSS font. */
export type MeasureText = (text: string, font: string) => number;

// The stamp at its first size: the main line is 100 high. Everything grows or
// shrinks together until the long side fits, so a long text gets smaller and
// no text is cut.
const MAIN_LINE = { size: 100, weight: 700 };
const SMALL_LINE = { size: 45, weight: 400 };
const LINE_HEIGHT = 1.25;
/** The part of a line above its baseline; an accent on a capital fits in. */
const ASCENT = 0.97;
const PADDING = { x: 44, y: 22 };
const FRAME = 7;

function fontOf(line: { size: number; weight: number }, scale = 1): string {
  return `${line.weight} ${line.size * scale}px "Fira Sans"`;
}

function linesOf(stamp: TextStamp) {
  const small = [stamp.secondLine?.trim(), stamp.date]
    .filter((text): text is string => Boolean(text))
    .map((text) => ({ text, ...SMALL_LINE }));
  return [{ text: stamp.text.trim(), ...MAIN_LINE }, ...small];
}

export function layoutTextStamp(
  stamp: TextStamp,
  longSide: number,
  measure: MeasureText
): TextStampLayout {
  const lines = linesOf(stamp);
  const textWidth = Math.max(...lines.map((line) => measure(line.text, fontOf(line))));
  const textHeight = lines.reduce((sum, line) => sum + line.size * LINE_HEIGHT, 0);
  const width = textWidth + 2 * PADDING.x;
  const height = textHeight + 2 * PADDING.y;
  const scale = longSide / Math.max(width, height);

  let top = PADDING.y;
  const placed = lines.map((line) => {
    const baseline = (top + line.size * ASCENT) * scale;
    top += line.size * LINE_HEIGHT;
    return { text: line.text, font: fontOf(line, scale), baseline };
  });
  return {
    width: Math.round(width * scale),
    height: Math.round(height * scale),
    lines: placed,
    frame: stamp.framed ? FRAME * scale : 0,
  };
}

/** Waits for the font of the app. A canvas does not wait: it would draw the
 * text in another font. */
async function loadStampFont(stamp: TextStamp): Promise<void> {
  const loaded = await Promise.all(
    linesOf(stamp).map((line) => document.fonts.load(fontOf(line), line.text))
  );
  if (loaded.some((faces) => faces.length === 0)) {
    throw new Error(i18n.t("workspace:stamp.no_font"));
  }
}

/**
 * Draws `stamp` on `canvas`, which gets the size of the stamp. The background
 * stays transparent. `isWanted` is asked after the font is there: false draws
 * nothing, because a later stamp took the canvas.
 */
export async function drawTextStamp(
  canvas: HTMLCanvasElement,
  stamp: TextStamp,
  longSide: number,
  isWanted: () => boolean = () => true
): Promise<void> {
  await loadStampFont(stamp);
  const context = canvas.getContext("2d");
  if (context === null || !isWanted()) return;
  const layout = layoutTextStamp(stamp, longSide, (text, font) => {
    context.font = font;
    return context.measureText(text).width;
  });
  canvas.width = layout.width;
  canvas.height = layout.height;
  context.fillStyle = stamp.color;
  context.strokeStyle = stamp.color;
  context.textAlign = "center";
  for (const line of layout.lines) {
    context.font = line.font;
    context.fillText(line.text, layout.width / 2, line.baseline);
  }
  if (layout.frame > 0) {
    context.lineWidth = layout.frame;
    const inset = layout.frame / 2;
    const size = [layout.width - layout.frame, layout.height - layout.frame] as const;
    context.beginPath();
    context.roundRect(inset, inset, ...size, layout.frame * 2);
    context.stroke();
  }
}

/** A day in the form of the app language, with all digits of the year. */
export function stampDate(day: Date): string {
  const format = new Intl.DateTimeFormat(currentLocale(), {
    day: "numeric",
    month: "numeric",
    year: "numeric",
  });
  return format.format(day);
}

/** The name of the stamp in the library: every line of it. */
export function textStampName(stamp: TextStamp): string {
  return linesOf(stamp)
    .map((line) => line.text)
    .join(", ");
}
