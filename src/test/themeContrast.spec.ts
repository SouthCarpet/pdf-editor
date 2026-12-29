import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import ts from "typescript";
import { describe, expect, it } from "vitest";

// WCAG AA for the semantic colour pairs the screens read. Values come from
// `tokens.css` (Kaliber, oklch) and app roles in `globals.css`.
// Each theme resolves like the cascade does: root first, then the dark block.

const read = (file: string) => readFileSync(join(process.cwd(), "src/styles", file), "utf8");
const tokensCss = read("tokens.css");
const globalsCss = read("globals.css");

type Vars = Record<string, string>;

function block(css: string, selector: string): Vars {
  const start = css.indexOf(`${selector} {`);
  if (start < 0) throw new Error(`Missing ${selector} block`);
  const end = css.indexOf("\n}", start);
  const body = css.slice(start, end);
  return Object.fromEntries(
    [...body.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value.trim()]),
  );
}

function themeVars(theme: "light" | "dark"): Vars {
  // File order is the cascade order: tokens root, tokens dark, then app roles.
  const dark = theme === "dark" ? block(tokensCss, '[data-theme="dark"]') : {};
  const appDark = theme === "dark" ? block(globalsCss, '[data-theme="dark"]') : {};
  return { ...block(tokensCss, ":root"), ...dark, ...block(globalsCss, ":root"), ...appDark };
}

function resolve(vars: Vars, name: string): string {
  const value = vars[`--color-${name}`];
  if (value === undefined) throw new Error(`No token --color-${name}`);
  const alias = value.match(/^var\(--color-([\w-]+)\)$/);
  return alias ? resolve(vars, alias[1]) : value;
}

/** oklch(L C H) to linear sRGB, clipped to the gamut. */
function oklchToLinear(value: string): [number, number, number] {
  const match = value.match(/^oklch\(\s*([\d.]+)\s+([\d.]+)\s+([\d.]+)\s*\)$/);
  if (!match) throw new Error(`Not a plain oklch() colour: ${value}`);
  const [l, c, h] = [Number(match[1]), Number(match[2]), (Number(match[3]) * Math.PI) / 180];
  const a = c * Math.cos(h);
  const b = c * Math.sin(h);
  const l_ = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m_ = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s_ = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const rgb = [
    4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_,
    -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_,
    -0.0041960863 * l_ - 0.7034186147 * m_ + 1.707614701 * s_,
  ];
  return rgb.map((channel) => Math.min(1, Math.max(0, channel))) as [number, number, number];
}

function luminance(value: string): number {
  const [r, g, b] = oklchToLinear(value);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(foreground: string, background: string): number {
  const first = luminance(foreground);
  const second = luminance(background);
  return (Math.max(first, second) + 0.05) / (Math.min(first, second) + 0.05);
}

const requiredPairs = [
  ["text", "background"],
  ["text-muted", "background"],
  // K5 toolbar labels use the muted role in normal, selected and hover states.
  ["text-muted", "surface-selected"],
  ["text-muted", "surface-hover"],
  ["text", "surface-raised"],
  ["text-muted", "surface-raised"],
  ["text", "field-surface"],
  ["text-muted", "field-surface"],
  ["on-accent", "accent"],
  ["accent-soft-foreground", "accent-soft"],
  ["on-accent", "danger"],
  ["danger", "background"],
  ["danger", "danger-soft"],
  // "Clear value" in the selected row of a form field.
  ["danger", "accent-soft"],
  ["warning-text", "background"],
  ["warning-text", "surface-raised"],
  ["on-accent", "warning"],
  ["text", "warning-soft"],
  ["success", "background"],
  ["text", "success-soft"],
  ["text", "surface-raised"],
  ["text-muted", "surface-raised"],
] as const;

describe.each(["light", "dark"] as const)("%s theme contrast", (theme) => {
  const vars = themeVars(theme);

  it.each(requiredPairs)("%s on %s meets WCAG AA", (foreground, background) => {
    const ratio = contrast(resolve(vars, foreground), resolve(vars, background));
    expect(ratio).toBeGreaterThanOrEqual(4.5);
  });

  // Oracle: plan 177 A6, controller call 18: a disabled button is always weaker
  // than an enabled one. The toolbar of a document has muted labels (K5), so
  // muted cannot be the look of a disabled button.
  it.each([
    ["primary", ["on-accent", "accent"], ["disabled-text", "disabled-fill"]],
    ["outline", ["text", "surface-raised"], ["disabled-text", "disabled-fill"]],
    ["outline border", ["border-strong", "background"], ["disabled-fill", "background"]],
    ["ghost", ["text", "background"], ["disabled-text", "background"]],
    ["ghost in the toolbar", ["text-muted", "background"], ["disabled-text", "background"]],
    ["destructive", ["on-accent", "danger"], ["disabled-text", "disabled-fill"]],
  ] as const)("a disabled %s button is weaker than an enabled one", (_name, enabled, disabled) => {
    const ratio = ([foreground, background]: readonly [string, string]) =>
      contrast(resolve(vars, foreground), resolve(vars, background));
    expect(ratio(disabled)).toBeLessThan(ratio(enabled) - 1);
  });
});

it("every disabled button has the disabled text and no strong border", () => {
  expect(block(globalsCss, ":is(button, a):is(:disabled, .is-disabled)")).toEqual({
    "--color-text-muted": "var(--color-disabled-text)",
    "--color-border-strong": "var(--color-disabled-fill)",
  });
});

// The rule above changes the two roles that the kit reads. A class with
// another colour would stay on a disabled button, so it needs `enabled:`.
it("a button that can be disabled has its own colour only while it is enabled", () => {
  const kept = buttonsThatCanBeDisabled().flatMap(({ place, classes }) =>
    classes
      .filter((name) => /(^|:)(text|border)-\[var\(--color-/.test(name))
      .filter((name) => !/(^|:)(enabled|disabled|hover|focus-visible):/.test(name))
      .filter((name) => !/--color-(text-muted|border-strong|border|disabled-\w+)\)/.test(name))
      .map((name) => `${place} ${name}`),
  );
  expect(kept).toEqual([]);
});

// Oracle: design/scripts/check_refs.py, which every app of the kit must pass.
it("only the copy of the kit declares a kit selector", () => {
  const cssFiles = sourceFiles(".css").filter((file) => !file.endsWith("styles/kaliber.css"));
  expect(cssFiles).toContain("src/styles/globals.css");
  const declared = cssFiles.flatMap((file) =>
    [...withoutComments(readFileSync(file, "utf8")).matchAll(/[^{};]*\.k-[^{};]*(?=\{)/g)].map(
      ([selector]) => `${file}: ${selector.trim()}`,
    ),
  );
  expect(declared).toEqual([]);
});

function withoutComments(css: string): string {
  return css.replace(/\/\*[\s\S]*?\*\//g, "");
}

function sourceFiles(ending: string): string[] {
  return readdirSync("src", { recursive: true, encoding: "utf8" })
    .map((file) => `src/${file.replaceAll("\\", "/")}`)
    .filter((file) => file.endsWith(ending));
}

function buttonsThatCanBeDisabled(): { place: string; classes: string[] }[] {
  const files = sourceFiles(".tsx").filter((file) => !/test/.test(file));
  return files.flatMap((file) => {
    const source = ts.createSourceFile(file, readFileSync(file, "utf8"), ts.ScriptTarget.Latest, true);
    const buttons: { place: string; classes: string[] }[] = [];
    const visit = (node: ts.Node) => {
      if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
        const text = node.attributes.getText();
        const canBeDisabled = /\bdisabled\b|\{\.\.\./.test(text);
        if (/^(button|Button)$/.test(node.tagName.getText()) && canBeDisabled) {
          const line = source.getLineAndCharacterOfPosition(node.getStart()).line + 1;
          buttons.push({ place: `${file}:${line}`, classes: text.split(/[\s"'`{}]+/) });
        }
      }
      ts.forEachChild(node, visit);
    };
    visit(source);
    return buttons;
  });
}
