// The i18n gate of the app (plan 029, rebuilt for ten languages in plan 177).
//
// en-GB is the source and holds every key. en-US holds only the keys whose
// text differs, and i18next takes the rest from en-GB. Every other folder
// holds the key set of en-GB, with the plural forms of its own language.
//
// Each check can fail the build:
//   FOLDERS  every folder is a language of src/lib/languages.ts; --release
//            also needs a folder for each of those languages.
//   PARITY   the key sets above.
//   SPELLING a text of en-GB with a British spelling has its own in en-US.
//   MISSING  every called key is in en-GB.
//   UNUSED   every key of en-GB is called, unless it is a known debt.
//   ERRORS   every Rust AppError key is in en-GB.
//   LITERAL  no hard-coded user-facing text (see i18n-literals.mjs). The own
//            names of the languages stay in the table of the languages.
//
// scripts/i18n-baseline.json holds the known unused keys and the literals that
// stay, each literal with its reason. An entry that is no longer true fails.
//
// Run: node scripts/check-i18n.mjs [--release] [--root <folder>]

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { literalsIn } from "./i18n-literals.mjs";

const { values: options } = parseArgs({
  options: {
    root: { type: "string", default: "." },
    release: { type: "boolean", default: false },
  },
});

const SOURCE = "en-GB";
const DIFFERENCES_ONLY = "en-US";
const LANGUAGE_TABLE = "src/lib/languages.ts";
const APP_ERROR_SOURCE = "src-tauri/src/error.rs";
const BASELINE_PATH = "scripts/i18n-baseline.json";
// Files that build a `t()` key from a data literal (`labelKey`, `nameKey`).
// All of them use the `workspace` namespace for a bare key.
const DATA_KEY_SOURCES = [
  "src/components/workspace/CertificateChoice.tsx",
  "src/components/workspace/SendDialog.tsx",
  "src/components/workspace/flatCopyList.ts",
  "src/components/workspace/shortcuts.ts",
  "src/components/workspace/tools/EditSubToolToggle.tsx",
  "src/components/workspace/tools/TextStampForm.tsx",
];
const DATA_KEY_RE = /\b(?:labelKey|nameKey):\s*["']([A-Za-z0-9_.:-]+)["']/g;
const KEY_RE = /\bt\(\s*["'`]([A-Za-z0-9_.:-]+)["'`]/g;
// `t(cond ? "keyA" : "keyB")`: neither literal follows `t(` directly.
const TERNARY_KEY_RE =
  /\bt\(\s*[^()]*?\?\s*["'`]([A-Za-z0-9_.:-]+)["'`]\s*:\s*["'`]([A-Za-z0-9_.:-]+)["'`]\s*\)/g;
// Errors are looked up by code: t(`errors:${err.code}`).
const DYNAMIC_KEY_PREFIXES = ["errors:"];
const GENERATED_FILES = ["src/bindings.ts", "src/routeTree.gen.ts"];
const TEST_FILE_RE = /(^|\/)(__tests__|test)\/|\.(test|spec)\.tsx?$/;
// The words that end as `-ise` in every country are not British.
const EVERYWHERE =
  "otherwise|likewise|raise|promise|precise|exercise|advise|revise|noise|surprise|supervise|compromise|comprise|concise|expertise|premise|disguise";
const BRITISH_RE = new RegExp(
  `\\b(?!(?:${EVERYWHERE})[ds]?\\b)(?:[a-z]{4,}is(?:e|es|ed|er|ing|ations?)|[a-z]+yse[ds]?|` +
    "(?:col|flav|fav|behavi|hon|neighb)our\\w*|grey\\w*|licences?|defence|centre[ds]?|(?:kilo|centi|milli)?metres?|" +
    "(?:cance|labe|trave|mode)ll(?:ed|ing)|catalogues?|dialogues?|artefacts?)\\b",
  "i"
);
const PLURAL_RE = /_(zero|one|two|few|many|other)$/;

const read = (path) => readFileSync(join(options.root, path), "utf8");

function folderEntries(path) {
  return readdirSync(join(options.root, path), { withFileTypes: true });
}

/** Every `.ts` and `.tsx` file under `folder`, with `/` in its path. */
function sourceFiles(folder) {
  return folderEntries(folder).flatMap((entry) => {
    const path = `${folder}/${entry.name}`;
    if (entry.isDirectory()) return sourceFiles(path);
    return /\.tsx?$/.test(entry.name) ? [path] : [];
  });
}

function flatten(tree, prefix, into) {
  for (const [name, value] of Object.entries(tree)) {
    const key = `${prefix}${name}`;
    if (value !== null && typeof value === "object" && !Array.isArray(value)) {
      flatten(value, `${key}.`, into);
    } else {
      into.set(key, value);
    }
  }
}

/** All keys of one language as `namespace:key`. */
function loadLocale(language) {
  const keys = new Map();
  const folder = `src/locales/${language}`;
  for (const { name } of folderEntries(folder)) {
    if (!name.endsWith(".json")) continue;
    flatten(JSON.parse(read(`${folder}/${name}`)), `${name.slice(0, -5)}:`, keys);
  }
  return keys;
}

/** The keys that have plural forms: those with `_one` and `_other`. */
function pluralBases(keys) {
  const bases = [...keys.keys()].filter((key) => key.endsWith("_one")).map((key) => key.slice(0, -4));
  return new Set(bases.filter((base) => keys.has(`${base}_other`)));
}

function baseOf(key, bases) {
  const base = key.replace(PLURAL_RE, "");
  return bases.has(base) ? base : key;
}

/** The key set of `language`: en-GB, with its own plural forms. */
function expectedKeys(source, bases, language) {
  const categories = new Intl.PluralRules(language).resolvedOptions().pluralCategories;
  const keys = [...source.keys()].flatMap((key) => {
    const base = baseOf(key, bases);
    return base === key ? [key] : categories.map((category) => `${base}_${category}`);
  });
  return new Set(keys);
}

function checkTranslation(language, source, bases) {
  const expected = expectedKeys(source, bases, language);
  const own = loadLocale(language);
  return [
    ...[...expected].filter((key) => !own.has(key)).map((key) => `${language} lacks: ${key}`),
    ...[...own.keys()]
      .filter((key) => !expected.has(key))
      .map((key) => `${language} has an extra key: ${key}`),
  ];
}

function checkDifferences(language, source) {
  return [...loadLocale(language)].flatMap(([key, value]) => {
    if (!source.has(key)) return [`${language} has a key that ${SOURCE} lacks: ${key}`];
    const same = JSON.stringify(source.get(key)) === JSON.stringify(value);
    return same ? [`${language} has the text of ${SOURCE}: ${key}`] : [];
  });
}

function checkSpelling(language, source) {
  const own = loadLocale(language);
  return [...source]
    .filter(([key, text]) => BRITISH_RE.test(String(text)) && !own.has(key))
    .map(([key, text]) => `${language} needs its own spelling: ${key} (${BRITISH_RE.exec(text)[0]})`);
}

function checkFolders(folders, languages) {
  const unknown = folders
    .filter((folder) => !languages.includes(folder))
    .map((folder) => `src/locales/${folder} is not a language of ${LANGUAGE_TABLE}`);
  const absent = languages.filter((language) => !folders.includes(language));
  if (!options.release || absent.length === 0) return unknown;
  return [...unknown, `no catalog folder for ${absent.length} language(s): ${absent.join(", ")}`];
}

function checkParity(folders, source, bases) {
  return folders
    .filter((language) => language !== SOURCE)
    .flatMap((language) =>
      language === DIFFERENCES_ONLY
        ? checkDifferences(language, source)
        : checkTranslation(language, source, bases)
    );
}

function matches(text, pattern) {
  return [...text.matchAll(pattern)].flatMap((match) => match.slice(1));
}

function calledKeys(files) {
  const plain = files.flatMap((file) => {
    const text = read(file);
    return [...matches(text, KEY_RE), ...matches(text, TERNARY_KEY_RE)];
  });
  const fromData = DATA_KEY_SOURCES.flatMap((file) => matches(read(file), DATA_KEY_RE)).map(
    (key) => (key.includes(":") ? key : `workspace:${key}`)
  );
  return new Set([...plain, ...fromData]);
}

function checkMissing(source, bases, called) {
  const namespaces = [...new Set([...source.keys()].map((key) => key.split(":")[0]))];
  const known = (key) => source.has(key) || bases.has(key);
  return [...called]
    .filter((key) => {
      // A bare key has no namespace here, so any namespace may define it.
      const lookups = key.includes(":") ? [key] : namespaces.map((ns) => `${ns}:${key}`);
      return !lookups.some(known);
    })
    .map((key) => `${SOURCE} lacks a called key: ${key}`)
    .sort();
}

function unusedKeys(source, bases, called) {
  const isCalled = (key) => called.has(key) || called.has(key.slice(key.indexOf(":") + 1));
  return [...source.keys()]
    .filter((key) => !DYNAMIC_KEY_PREFIXES.some((prefix) => key.startsWith(prefix)))
    .filter((key) => !isCalled(key) && !isCalled(baseOf(key, bases)))
    .sort();
}

function checkUnused(unused, known) {
  return [
    ...unused.filter((key) => !known.includes(key)).map((key) => `never called: ${key}`),
    ...known
      .filter((key) => !unused.includes(key))
      .map((key) => `called now or gone, remove it from ${BASELINE_PATH}: ${key}`),
  ];
}

/** The keys that Rust errors produce, from the `key()` match arms. */
function checkErrors(source) {
  const text = read(APP_ERROR_SOURCE);
  const arms = text.slice(text.indexOf("pub fn key"), text.indexOf("impl Serialize"));
  return matches(arms, /=>\s*"([a-z0-9_]+)"/g)
    .map((key) => `errors:${key}`)
    .filter((key) => !source.has(key))
    .map((key) => `${SOURCE} lacks a Rust error: ${key}`);
}

function literalsOf(file) {
  const found = literalsIn(file, read(file)).map((literal) => ({ file, ...literal }));
  if (file !== LANGUAGE_TABLE) return found;
  return found.filter(({ literal }) => !literal.startsWith("name="));
}

function checkLiterals(literals, allowed) {
  const same = (entry, found) => entry.file === found.file && entry.literal === found.literal;
  return [
    ...literals
      .filter((found) => !allowed.some((entry) => same(entry, found)))
      .map((found) => `${found.file}:${found.line}  ${found.literal}`),
    ...allowed
      .filter((entry) => !entry.reason?.trim())
      .map((entry) => `${entry.file}: the allow entry ${entry.literal} needs a reason`),
    ...allowed
      .filter((entry) => !literals.some((found) => same(entry, found)))
      .map((entry) => `${entry.file}: the allowed ${entry.literal} is no longer found`),
  ];
}

const languages = matches(read(LANGUAGE_TABLE), /\bcode:\s*"([A-Za-z-]+)"/g);
const folders = folderEntries("src/locales")
  .filter((entry) => entry.isDirectory())
  .map((entry) => entry.name);
const source = loadLocale(SOURCE);
const bases = pluralBases(source);
const files = sourceFiles("src");
const called = calledKeys(files);
const unused = unusedKeys(source, bases, called);
const literals = files
  .filter((file) => !GENERATED_FILES.includes(file) && !TEST_FILE_RE.test(file))
  .flatMap(literalsOf);
const baseline = JSON.parse(read(BASELINE_PATH));

const results = {
  FOLDERS: checkFolders(folders, languages),
  PARITY: checkParity(
    folders.filter((folder) => languages.includes(folder)),
    source,
    bases
  ),
  SPELLING: checkSpelling(DIFFERENCES_ONLY, source),
  MISSING: checkMissing(source, bases, called),
  UNUSED: checkUnused(unused, baseline.unused),
  ERRORS: checkErrors(source),
  LITERAL: checkLiterals(literals, baseline.literals),
};
const failures = Object.entries(results).filter(([, items]) => items.length > 0);

for (const [title, items] of failures) {
  console.error(`\n[FAIL] ${title}: ${items.length} item(s)`);
  for (const item of items) console.error(`  - ${item}`);
}
if (failures.length > 0) {
  process.exit(1);
}
console.log(
  `[OK] i18n: ${source.size} keys in ${SOURCE}, ${folders.length} languages (${folders.join(", ")}), ` +
    `${called.size} called, ${unused.length} known unused, ${literals.length} allowed literals`
);
