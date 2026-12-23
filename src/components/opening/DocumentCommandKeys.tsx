import { useEffect } from "react";
import { useNavigate } from "@tanstack/react-router";
import { shortcutFocus, type ShortcutAction } from "@/components/workspace/shortcuts";
import { TOOLS } from "@/config/tools";
import { commandForEvent } from "@/lib/shortcutRegistry";
import { useDocuments } from "@/stores/documentStore";
import { useOpenFiles } from "./openFilesContext";
import { useTabActions } from "./useTabActions";

type DocumentCommand = Extract<ShortcutAction, { type: "open-file" | "close-tab" | "open-tool" }>;

function isDocumentCommand(action: ShortcutAction): action is DocumentCommand {
  return action.type === "open-file" || action.type === "close-tab" || action.type === "open-tool";
}

/** A dialog asks its own question; no tab changes under it. */
const hasOpenDialog = () => document.querySelector('[role="dialog"], [role="alertdialog"]') !== null;

/** The keys that open and close documents and tools, on every screen. */
export function DocumentCommandKeys() {
  const navigate = useNavigate();
  const { browseForPdfs } = useOpenFiles();
  const { closeTab } = useTabActions();

  useEffect(() => {
    function run(command: DocumentCommand) {
      if (command.type === "open-file") {
        void browseForPdfs();
      } else if (command.type === "close-tab") {
        const { activeDocId } = useDocuments.getState();
        if (activeDocId !== null) closeTab(activeDocId);
      } else {
        const tool = TOOLS.find((candidate) => candidate.id === command.tool);
        if (tool) void navigate({ to: tool.route as never });
      }
    }

    function onKeyDown(event: KeyboardEvent) {
      const action = commandForEvent(event, shortcutFocus(event.target));
      if (!action || !isDocumentCommand(action)) return;
      // Also with nothing to do: the webview must not take the key.
      event.preventDefault();
      if (!event.repeat && !hasOpenDialog()) run(action);
    }

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [browseForPdfs, closeTab, navigate]);

  return null;
}
