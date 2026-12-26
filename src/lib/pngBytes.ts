import i18n from "@/i18n";

/** The picture of a canvas as the bytes of a PNG. */
export async function pngBytes(canvas: HTMLCanvasElement): Promise<number[]> {
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/png"));
  // The browser gives null when it has no memory for the picture.
  if (blob === null) throw new Error(i18n.t("workspace:signature.no_memory"));
  return Array.from(new Uint8Array(await blob.arrayBuffer()));
}
