// Plan 177 A5: a saved picture stays while an unsaved item needs it. The item
// holds the path of the picture, and the next save reads the file.
import { useAnnotations } from "@/stores/annotationsStore";
import { useDocuments } from "@/stores/documentStore";

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** The names of the open documents with an unsaved item that shows `imagePath`. */
export function documentsUsingPicture(imagePath: string): string[] {
  const { byDoc } = useAnnotations.getState();
  return [...useDocuments.getState().documents.values()]
    .filter((doc) =>
      byDoc[doc.id]?.some((item) => item.type === "stamp" && item.image_path === imagePath),
    )
    .map((doc) => fileName(doc.path));
}
