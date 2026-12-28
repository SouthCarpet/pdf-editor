// The LITERAL part of the i18n gate (check-i18n.mjs): finds text that a user
// can read and that does not come from a catalog. It reads the TypeScript
// syntax tree, not the source text, so it also sees a text in a condition, in
// a template string and in a table of a module.
//
// A string is in one of three places:
//   text   the user reads it: JSX text, a child expression, a text prop
//          (`label`, `title`, `aria-label`, ...), a text field of a table, a
//          text variable or a call that shows a message. Any word counts.
//   skip   never shown: an import, a type, a key, a comparison, a class list,
//          the key of `t()`, a log line.
//   other  everywhere else. Only prose counts (two words, or one word with a
//          capital), so ids and stored values stay quiet.
//
// Known limit: one lower-case word in an `other` place is not seen.

import ts from "typescript";

/** Names of props, fields, variables and functions whose value the user reads. */
const TEXT_NAME =
  /(^|-)(alt|labels?|title|text|message|body|description|summary|hint|caption|placeholder|heading|unit|valuetext|roledescription)$|(Labels?|Title|Text|Message|Body|Description|Summary|Hint|Caption|Placeholder|Heading)$|_(LABELS?|TITLES?|MESSAGES?)$/;
/** A plain string in one of these attributes counts with any value, so a digit
 * or escape example also needs an allow entry with its reason. */
const ALWAYS_SHOWN = /^(aria-label|placeholder|title|alt)$/;
/** JSX attributes and object fields that hold code, never text. */
const CODE_NAME = /^(className|class|style|d|viewBox|points|transform|displayName|key|keys|code|data-.*)$/;
/** Calls whose arguments are never shown to the user. */
const CODE_CALL =
  /^(cn|clsx|cva|twMerge|console\..*|.*\.(querySelector|querySelectorAll|closest|matches|addEventListener|removeEventListener|getItem|setItem|removeItem|setAttribute|getAttribute|getPropertyValue|setProperty|startsWith|endsWith|includes|indexOf|split|matchMedia))$/;
/** Calls that show their argument to the user. */
const TEXT_CALL = /^(confirm|alert|window\.confirm|window\.alert|set\w*(Error|Err|Message|Report)|toast(\.\w+)?)$/;
const TRANSLATE_CALL = /^(t|i18n\.t)$/;
const COMPARISON = new Set([
  ts.SyntaxKind.EqualsEqualsEqualsToken,
  ts.SyntaxKind.ExclamationEqualsEqualsToken,
  ts.SyntaxKind.EqualsEqualsToken,
  ts.SyntaxKind.ExclamationEqualsToken,
  ts.SyntaxKind.InKeyword,
]);
const JOINING = new Set([
  ts.SyntaxKind.BarBarToken,
  ts.SyntaxKind.QuestionQuestionToken,
  ts.SyntaxKind.AmpersandAmpersandToken,
  ts.SyntaxKind.PlusToken,
]);
/** Product names, codecs, encodings, units and paper sizes stay as they are
 * in every language. Keep this list closed: a single text that must stay has
 * an allow entry with its reason in i18n-baseline.json. */
const TERMS = [
  "PDF/A",
  "PDF",
  "PNG",
  "JPEG 2000",
  "JPEG",
  "TIFF",
  "BMP",
  "HTML",
  "DOCX",
  "LZW",
  "Deflate",
  "Flate",
  "UTF-8",
  "UTF-16 LE",
  "Windows-1250",
  "LibreOffice",
  "Ghostscript",
  "Tesseract",
  "RapidOCR",
  "MuPDF",
  "DPI",
  "OCR",
  "US Letter",
  "US Legal",
  "Letter",
  "Legal",
  "Tabloid",
  "kB",
  "KB",
  "MB",
  "GB",
  "dpi",
  "pt",
  "mm",
  "px",
  "ms",
  "min",
  "Arial",
  "Helvetica Neue",
  "Helvetica",
  "Times New Roman",
  "Times",
  "Courier New",
  "Courier",
  "Fira Sans",
  "sans-serif",
  "serif",
  "monospace",
];
// No term holds a character that a regular expression reads in another way.
const TERM_RE = new RegExp(`(?<![\\p{L}])(${TERMS.join("|")})(?![\\p{L}])`, "gu");
const HOLE = "\u0000";

const nameOf = (node) => (node && (ts.isIdentifier(node) || ts.isStringLiteralLike(node)) ? node.text : (node?.getText() ?? ""));

function words(text) {
  return text.replace(TERM_RE, " ").match(/\p{L}{2,}/gu) ?? [];
}

/** A path, a key, a file name or a CSS value: no space, a separator inside. */
function isIdentifier(text) {
  return !/\s/.test(text) && /[\p{L}\p{N}}\u0000][_./\\:][\p{L}\p{N}{\u0000]/u.test(text);
}

/** `flex items-center text-[var(--color-text)]` or `1px solid var(--x)`:
 * utility classes and CSS values. */
function isStyleValue(text) {
  const tokens = text.split(/\s+/).filter(Boolean);
  return (
    text.includes("var(--") ||
    (tokens.every((token) => !/^\p{Lu}/u.test(token)) &&
      tokens.some((token) => /^!?[a-z]+[-:][a-z0-9[(]|\[/.test(token)))
  );
}

/** A token that is a word, with its quotes and punctuation. */
const WORD_TOKEN = /^["'([]?\p{L}{2,}(-\p{L}+)*[\]"').,;:!?…]*$/u;

function isProse(text) {
  const trimmed = text.trim();
  if (/^\p{Lu}\p{Ll}{2,}[.…:!?]?$/u.test(trimmed)) return words(trimmed).length > 0;
  if (!/[\s\u0000]/.test(trimmed) || isStyleValue(trimmed)) return false;
  // The terms go out of the whole text first: "Fira Sans" is one of them.
  return trimmed
    .replace(TERM_RE, " ")
    .split(/[\s\u0000]+/)
    .some((token) => WORD_TOKEN.test(token));
}

function isText(text) {
  return !isIdentifier(text) && words(text).length > 0;
}

/** True when the value of `parent` can be the string of `child`. */
function passesThrough(child, parent) {
  if (ts.isConditionalExpression(parent)) return child !== parent.condition;
  if (ts.isBinaryExpression(parent)) return JOINING.has(parent.operatorToken.kind);
  if (ts.isJsxExpression(parent)) return ts.isJsxAttribute(parent.parent);
  if (ts.isArrowFunction(parent)) return child === parent.body;
  return (
    ts.isParenthesizedExpression(parent) ||
    ts.isAsExpression(parent) ||
    ts.isSatisfiesExpression(parent) ||
    ts.isNonNullExpression(parent) ||
    ts.isTemplateSpan(parent) ||
    ts.isTemplateExpression(parent) ||
    ts.isArrayLiteralExpression(parent)
  );
}

/** The node that takes the value of `node` on the way to its place: the next
 * expression out, or the function that returns it. */
function holderOf(node) {
  if (ts.isReturnStatement(node.parent)) return ts.findAncestor(node.parent, ts.isFunctionLike);
  return passesThrough(node, node.parent) ? node.parent : null;
}

function named(name, fallback = "other") {
  if (CODE_NAME.test(name)) return { place: "skip" };
  return TEXT_NAME.test(name) ? { place: "text", name } : { place: fallback };
}

function inCall(call, child) {
  const callee = call.expression.getText();
  if (TRANSLATE_CALL.test(callee)) return { place: child === call.arguments[0] ? "skip" : "other" };
  if (CODE_CALL.test(callee)) return { place: "skip" };
  return { place: TEXT_CALL.test(callee) ? "text" : "other" };
}

/** A table field: `{ label: "..." }`. `name` is a text there too, as in the
 * filters of a file dialog. So is each field of a table named `..._LABELS`. */
function inProperty(property, child) {
  if (child === property.name) return { place: "skip" };
  const name = nameOf(property.name);
  if (name === "name") return { place: "text", name };
  const table = property.parent.parent;
  const inTextTable =
    (ts.isVariableDeclaration(table) || ts.isPropertyAssignment(table)) && TEXT_NAME.test(nameOf(table.name));
  return inTextTable ? { place: "text", name } : named(name);
}

function inBinary(binary) {
  if (COMPARISON.has(binary.operatorToken.kind)) return { place: "skip" };
  if (binary.operatorToken.kind !== ts.SyntaxKind.EqualsToken) return { place: "other" };
  return named(nameOf(binary.left.name ?? binary.left));
}

/** A child of JSX. The content of `<style>` is CSS. */
function inJsxChild(expression) {
  const tag = expression.parent.openingElement?.tagName.getText();
  return { place: tag === "style" ? "skip" : "text" };
}

/** The place of a string, from the node that takes its value. */
const PLACES = [
  [ts.isJsxExpression, inJsxChild],
  [ts.isJsxAttribute, (parent) => named(nameOf(parent.name))],
  [ts.isPropertyAssignment, inProperty],
  [ts.isCallExpression, inCall],
  [ts.isBinaryExpression, inBinary],
  [ts.isVariableDeclaration, (parent) => named(nameOf(parent.name))],
  [ts.isImportDeclaration, () => ({ place: "skip" })],
  [ts.isExportDeclaration, () => ({ place: "skip" })],
  [ts.isLiteralTypeNode, () => ({ place: "skip" })],
  [ts.isCaseClause, () => ({ place: "skip" })],
  [ts.isElementAccessExpression, () => ({ place: "skip" })],
  [ts.isExpressionStatement, () => ({ place: "skip" })],
];

function placeOf(node) {
  let child = node;
  for (let holder = holderOf(child); holder; holder = holderOf(child)) child = holder;
  if (ts.isFunctionDeclaration(child)) return named(nameOf(child.name));
  const parent = child.parent;
  const entry = PLACES.find(([test]) => test(parent));
  return entry ? entry[1](parent, child) : { place: "other" };
}

/** The text of a string node, with `HOLE` for each `${}` of a template, and
 * the form that an allow entry quotes. `null` for any other node. */
function stringOf(node) {
  if (ts.isStringLiteralLike(node)) return { text: node.text, quoted: node.text };
  if (!ts.isTemplateExpression(node)) return null;
  const text = node.head.text + node.templateSpans.map((span) => HOLE + span.literal.text).join("");
  return { text, quoted: node.getText().slice(1, -1) };
}

function jsxTextFinding(node) {
  const text = node.text.replace(/&#?\w+;/g, " ").replace(/\s+/g, " ").trim();
  return words(text).length > 0 ? `text="${text}"` : null;
}

function isShownAttribute(node, text) {
  return ts.isJsxAttribute(node.parent) && ALWAYS_SHOWN.test(nameOf(node.parent.name)) && text.length >= 2;
}

function isFinding(place, node, text) {
  if (place === "text") return isShownAttribute(node, text) || isText(text);
  return place === "other" && !isIdentifier(text) && isProse(text);
}

function finding(node) {
  if (ts.isJsxText(node)) return jsxTextFinding(node);
  const string = stringOf(node);
  if (string === null) return null;
  const { place, name } = placeOf(node);
  return isFinding(place, node, string.text) ? `${name ?? "text"}="${string.quoted}"` : null;
}

/** Every hard-coded text of one source file: `{ line, literal }`. */
export function literalsIn(fileName, source) {
  const tree = ts.createSourceFile(fileName, source, ts.ScriptTarget.Latest, true);
  const found = [];
  const visit = (node) => {
    const literal = finding(node);
    if (literal !== null) {
      const { line } = tree.getLineAndCharacterOfPosition(node.getStart());
      found.push({ line: line + 1, literal });
    }
    ts.forEachChild(node, visit);
  };
  visit(tree);
  return found;
}
