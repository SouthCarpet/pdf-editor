// A small PDF for the tests of OCR: scanned pages and text pages (plan 177
// A4). A scanned page is one gray picture; a text page has the words
// "typed words". Nothing in it comes from a real document.

export type PageKind = "scan" | "text";

export const TYPED = "typed words";

const DRAW: Record<PageKind, string> = {
  scan: "q 520 0 0 700 40 50 cm /Im0 Do Q",
  text: `BT /F0 14 Tf 72 700 Td (${TYPED}) Tj ET`,
};

/** The file as bytes. Every character is one byte. */
export function scanPdf(pages: readonly PageKind[]): Buffer {
  const FIRST_PAGE = 5;
  const kids = pages.map((_, index) => `${FIRST_PAGE + index * 2} 0 R`).join(" ");
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    `<< /Type /Pages /Count ${pages.length} /Kids [${kids}] >>`,
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    stream(
      "/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8",
      "\x40\x80\xc0\xf0",
    ),
    ...pages.flatMap((kind, index) => [
      "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800]" +
        " /Resources << /Font << /F0 3 0 R >> /XObject << /Im0 4 0 R >> >>" +
        ` /Contents ${FIRST_PAGE + index * 2 + 1} 0 R >>`,
      stream("", DRAW[kind]),
    ]),
  ];
  return Buffer.from(fileOf(objects), "latin1");
}

function stream(entries: string, data: string): string {
  return `<< ${entries} /Length ${data.length} >>\nstream\n${data}\nendstream`;
}

function fileOf(objects: readonly string[]): string {
  let file = "%PDF-1.7\n";
  const offsets = objects.map((object, index) => {
    const offset = file.length;
    file += `${index + 1} 0 obj\n${object}\nendobj\n`;
    return offset;
  });
  const rows = offsets.map((offset) => `${String(offset).padStart(10, "0")} 00000 n \n`).join("");
  const size = objects.length + 1;
  return (
    `${file}xref\n0 ${size}\n0000000000 65535 f \n${rows}` +
    `trailer\n<< /Size ${size} /Root 1 0 R >>\nstartxref\n${file.length}\n%%EOF\n`
  );
}
