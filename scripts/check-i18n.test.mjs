// @vitest-environment node
// The tests run the check as CI does, on a small tree of their own.
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";

const SCRIPT = resolve("scripts/check-i18n.mjs");
const roots = [];

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

const EN_GB = {
  common: { save: "Save", colour: "Colour", files_one: "{{count}} file", files_other: "{{count}} files" },
  errors: { io_error: "The file could not be read" },
};
const EN_US = { common: { colour: "Color" } };
const SK = {
  common: {
    save: "Uložiť",
    colour: "Farba",
    files_one: "{{count}} súbor",
    files_few: "{{count}} súbory",
    files_many: "{{count}} súboru",
    files_other: "{{count}} súborov",
  },
  errors: { io_error: "Súbor sa nedá prečítať" },
};
const PAGE = `export const Page = ({ n }) => (
  <p title={t("save")}>{t("common:colour")} {t("files", { count: n })}</p>
);
`;

/** A tree with the files that the check reads. `files` adds or replaces. */
function tree({ locales = {}, files = {}, literals = [] } = {}) {
  const root = mkdtempSync(join(tmpdir(), "i18n-"));
  roots.push(root);
  const all = {
    "src/lib/languages.ts": '[{ code: "en-GB" }, { code: "en-US" }, { code: "sk" }, { code: "cs" }]',
    "src/components/workspace/CertificateChoice.tsx": "",
    "src/components/workspace/SendDialog.tsx": "",
    "src/components/workspace/flatCopyList.ts": "",
    "src/components/workspace/shortcuts.ts": "",
    "src/components/workspace/tools/EditSubToolToggle.tsx": "",
    "src/components/workspace/tools/TextStampForm.tsx": "",
    "src/Page.tsx": PAGE,
    "src-tauri/src/error.rs": 'pub fn key() { match e { E::Io => "io_error" } }\nimpl Serialize',
    "scripts/i18n-baseline.json": JSON.stringify({ unused: [], literals }),
    ...files,
  };
  for (const [language, namespaces] of Object.entries({ "en-GB": EN_GB, "en-US": EN_US, sk: SK, ...locales })) {
    for (const [namespace, keys] of Object.entries(namespaces)) {
      all[`src/locales/${language}/${namespace}.json`] = JSON.stringify(keys);
    }
  }
  for (const [path, text] of Object.entries(all)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

function check(root, ...args) {
  const run = spawnSync(process.execPath, [SCRIPT, "--root", root, ...args], { encoding: "utf8" });
  return { status: run.status, output: run.stdout + run.stderr };
}

function withKeys(catalog, namespace, keys) {
  return { ...catalog, [namespace]: { ...catalog[namespace], ...keys } };
}

function without(catalog, namespace, key) {
  const rest = { ...catalog[namespace] };
  delete rest[key];
  return { ...catalog, [namespace]: rest };
}

describe("check-i18n", () => {
  it("passes a tree with en-US differences and every Slovak plural form", () => {
    const run = check(tree());

    expect(run).toEqual({ status: 0, output: expect.stringContaining("[OK] i18n:") });
  });

  it("i18n_check_refuses_hard_coded_string", () => {
    const root = tree({
      files: {
        "src/Form.tsx": 'export const Form = () => <label aria-label="Your name">Type it here</label>;',
      },
    });

    const run = check(root);

    expect(run.status).toBe(1);
    expect(run.output).toContain('src/Form.tsx:1  aria-label="Your name"');
    expect(run.output).toContain('src/Form.tsx:1  text="Type it here"');
  });

  // Oracle for the four cases below: Step 1 of part P1b of the A3 plan, which
  // names each shape that the check has to cover.
  it.each([
    ["a label prop", "src/a.tsx", '<Field label="Page size" />', 'label="Page size"'],
    [
      "one branch of a condition",
      "src/a.tsx",
      '<button>{busy ? "Applying…" : t("save")}</button>',
      'text="Applying…"',
    ],
    ["a template string", "src/a.tsx", "<p aria-label={`Use ${colour}`} />", 'aria-label="Use ${colour}"'],
    [
      "a label field of a table",
      "src/a.ts",
      'export const MODES = [{ id: "note", label: "Add note" }];',
      'label="Add note"',
    ],
  ])("refuses a hard-coded text in %s", (_case, file, code, literal) => {
    const run = check(tree({ files: { [file]: code } }));

    expect(run.status).toBe(1);
    expect(run.output).toContain(`${file}:1  ${literal}`);
  });

  // Oracle: a class list, a CSS value, an id and a comparison are never shown.
  it.each([
    ["a class list", '<p className={cn("flex items-center gap-2", busy && "opacity-50")} />'],
    ["a class list in a variable", 'const look = "rounded border px-2 text-sm";'],
    ["a CSS value", 'const s = { border: "1px solid var(--color-border)" };'],
    ["an id and a compared value", 'if (kind === "Image") run("convert-import");'],
    ["a font name", 'const font = "Fira Sans";'],
    ["a font list", `const fonts = '"Times New Roman", Times, serif';`],
  ])("does not report %s", (_case, code) => {
    expect(check(tree({ files: { "src/a.tsx": code } }))).toEqual({
      status: 0,
      output: expect.stringContaining("[OK] i18n:"),
    });
  });

  // Oracle: each language shows its own name in every interface language.
  it("lets the language table hold the own names of the languages", () => {
    const languages = '[{ code: "en-GB", name: "English" }, { code: "en-US" }, { code: "sk", name: "Slovenčina" }, { code: "cs" }]';
    const run = check(tree({ files: { "src/lib/languages.ts": languages } }));

    expect(run.status).toBe(0);
  });

  it("does not police the text of test files", () => {
    const text = 'export const F = () => <p title="A fixture">Some fixture text</p>;';
    const root = tree({
      files: {
        "src/test/a.spec.tsx": text,
        "src/__tests__/b.tsx": text,
        "src/c.test.tsx": text,
      },
    });

    expect(check(root).status).toBe(0);
  });

  it("lets a literal stay when the allow list gives a reason", () => {
    const root = tree({
      files: { "src/Pages.tsx": '<input placeholder="1,3,5-7" />' },
      literals: [{ file: "src/Pages.tsx", literal: 'placeholder="1,3,5-7"', reason: "page numbers" }],
    });

    expect(check(root).status).toBe(0);
  });

  it.each([
    ["no reason", { reason: " " }, "needs a reason"],
    ["a text that is gone", { literal: 'placeholder="9"' }, "no longer found"],
  ])("refuses an allow entry with %s", (_case, change, message) => {
    const entry = { file: "src/Pages.tsx", literal: 'placeholder="1,3,5-7"', reason: "page numbers" };
    const root = tree({
      files: { "src/Pages.tsx": '<input placeholder="1,3,5-7" />' },
      literals: [{ ...entry, ...change }],
    });

    const run = check(root);

    expect(run.status).toBe(1);
    expect(run.output).toContain(message);
  });

  it.each([
    ["has the text of en-GB", { save: "Save" }, "en-US has the text of en-GB: common:save"],
    ["is not in en-GB", { extra: "Extra" }, "en-US has a key that en-GB lacks: common:extra"],
  ])("refuses an en-US key that %s", (_case, keys, message) => {
    const run = check(tree({ locales: { "en-US": withKeys(EN_US, "common", keys) } }));

    expect(run.status).toBe(1);
    expect(run.output).toContain(message);
  });

  it("refuses a missing plural form", () => {
    const run = check(tree({ locales: { sk: without(SK, "common", "files_many") } }));

    expect(run.status).toBe(1);
    expect(run.output).toContain("sk lacks: common:files_many");
  });

  it.each([
    ["lacks a key", without(SK, "common", "save"), "sk lacks: common:save"],
    ["has a key of its own", withKeys(SK, "common", { more: "Viac" }), "sk has an extra key: common:more"],
  ])("refuses a language that %s", (_case, sk, message) => {
    const run = check(tree({ locales: { sk } }));

    expect(run.status).toBe(1);
    expect(run.output).toContain(message);
  });

  it("asks for an American spelling, and not for words that both countries write alike", () => {
    const catalog = withKeys(EN_GB, "common", { save: "Recognised", files_one: "Otherwise, raise it" });
    const run = check(tree({ locales: { "en-GB": catalog } }));

    expect(run.status).toBe(1);
    expect(run.output).toContain("[FAIL] SPELLING: 1 item(s)");
    expect(run.output).toContain("en-US needs its own spelling: common:save (Recognised)");
  });

  it("names the missing languages with --release only", () => {
    const root = tree();

    expect(check(root).status).toBe(0);
    const release = check(root, "--release");

    expect(release.status).toBe(1);
    expect(release.output).toContain("no catalog folder for 1 language(s): cs");
  });

  it("refuses a folder that is no known language", () => {
    const run = check(tree({ locales: { en: EN_GB } }));

    expect(run.status).toBe(1);
    expect(run.output).toContain("src/locales/en is not a language of src/lib/languages.ts");
  });

  it.each([
    ["a called key that en-GB lacks", 't("common:gone");', "common:gone"],
    ["a plural call with no plural keys", 't("common:pages", { count: 2 });', "common:pages"],
  ])("refuses %s", (_case, call, key) => {
    const run = check(tree({ files: { "src/more.ts": call } }));

    expect(run.status).toBe(1);
    expect(run.output).toContain(`en-GB lacks a called key: ${key}`);
  });

  it("refuses a key that nothing calls", () => {
    const run = check(
      tree({
        locales: {
          "en-GB": withKeys(EN_GB, "common", { old: "Old" }),
          sk: withKeys(SK, "common", { old: "Staré" }),
        },
      })
    );

    expect(run.status).toBe(1);
    expect(run.output).toContain("common:old");
  });

  it("refuses a Rust error with no text", () => {
    const run = check(
      tree({
        files: {
          "src-tauri/src/error.rs":
            'pub fn key() { match e { E::Io => "io_error", E::No => "no_space" } }\nimpl Serialize',
        },
      })
    );

    expect(run.status).toBe(1);
    expect(run.output).toContain("errors:no_space");
  });
});
