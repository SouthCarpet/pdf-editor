// A PDF file with empty pages, for tests that write shapes into it.
export interface BlankPage {
  media: readonly [number, number, number, number];
  crop?: readonly [number, number, number, number];
  turn?: number;
}

const box = (sides: readonly number[]) => `[${sides.join(" ")}]`;

export function blankPdf(pages: readonly BlankPage[]): string {
  const kids = pages.map((_, index) => `${index + 3} 0 R`).join(" ");
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    `<< /Type /Pages /Kids [${kids}] /Count ${pages.length} >>`,
    ...pages.map(({ media, crop = media, turn = 0 }) =>
      `<< /Type /Page /Parent 2 0 R /MediaBox ${box(media)} /CropBox ${box(crop)} /Rotate ${turn} >>`),
  ];
  let file = "%PDF-1.7\n";
  const offsets = objects.map((object, index) => {
    const offset = file.length;
    file += `${index + 1} 0 obj\n${object}\nendobj\n`;
    return String(offset).padStart(10, "0");
  });
  const rows = offsets.map((offset) => `${offset} 00000 n \n`).join("");
  return `${file}xref\n0 ${objects.length + 1}\n0000000000 65535 f \n${rows}trailer << /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${file.length}\n%%EOF\n`;
}
