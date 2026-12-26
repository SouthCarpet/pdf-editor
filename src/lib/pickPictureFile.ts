import { open } from "@tauri-apps/plugin-dialog";

/** Asks for a picture file. Rust checks the content, not the ending. */
export async function pickPictureFile(filterName: string): Promise<string | null> {
  const picked = await open({
    multiple: false,
    directory: false,
    filters: [{ name: filterName, extensions: ["png", "jpg", "jpeg", "bmp", "webp"] }],
  });
  return typeof picked === "string" ? picked : null;
}
