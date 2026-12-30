import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { TopBar } from "./TopBar";
import { ThemeProvider } from "./ThemeProvider";
import { FirstStartUpdateLine } from "./FirstStartUpdateLine";
import { SessionRestorePrompt } from "./SessionRestorePrompt";
import { Onboarding } from "./Onboarding";
import { CloseGuardDialog } from "./CloseGuardDialog";
import { SignedTargetDialog } from "./SignedTargetDialog";
import { DocumentCommandKeys } from "./opening/DocumentCommandKeys";
import { DocumentTabs } from "./opening/DocumentTabs";
import { OpenFilesProvider } from "./opening/OpenFilesProvider";
import { HelpPanel } from "./shell/HelpPanel";
import { replayTour } from "./shell/tour";
import { useShellKeys } from "./shell/useShellKeys";
import { useUpdateStore } from "@/stores/updateStore";
import { PrintShortcutStatus } from "./workspace/PrintShortcutStatus";
import { useFileChecks } from "@/hooks/useFileChecks";
import { stopOcrOfClosedDocuments } from "@/lib/documentOcr";
import { startJobListener } from "@/lib/jobs";
import { startBaseCopyCleanup, startFileAutosave } from "@/lib/fileAutosave";
import { startOlderVersions } from "@/lib/fileNews";
import { useWorkFilesLeftNote } from "@/lib/workFilesNote";

export function Layout({ children }: { children: ReactNode }) {
  const { t } = useTranslation("common");
  const navigate = useNavigate();
  const checkForUpdate = useUpdateStore((state) => state.check);
  const [helpOpen, setHelpOpen] = useState(false);
  const mainRegion = useRef<HTMLElement>(null);

  // Waits in the store until the user has answered `FirstStartUpdateLine`,
  // and runs only with the check on. The backend tests the setting again.
  // A start check is silent: it only shows the quiet update line in the header.
  useEffect(() => {
    void checkForUpdate("start");
  }, [checkForUpdate]);

  // Plan 177 A3 P4: for all open documents, not only the one on screen.
  useEffect(() => startFileAutosave(), []);
  useEffect(() => startBaseCopyCleanup(), []);
  useEffect(() => startOlderVersions(), []);
  useFileChecks();
  useEffect(() => stopOcrOfClosedDocuments(), []);
  // Plan 177 A6, call 14: a job reports its share with no tool page open.
  useEffect(() => startJobListener(), []);

  const toggleHelp = useCallback(() => setHelpOpen((open) => !open), []);
  const openSettings = useCallback(() => void navigate({ to: "/settings" }), [navigate]);
  useShellKeys(toggleHelp, openSettings);
  useWorkFilesLeftNote();

  const showTour = () => {
    setHelpOpen(false);
    void navigate({ to: "/" }).then(() => replayTour(t));
  };

  return (
    <ThemeProvider>
      <OpenFilesProvider>
        <div className="flex h-screen min-h-0 flex-col">
          <TopBar onOpenHelp={toggleHelp} />
          <FirstStartUpdateLine moveFocus={() => mainRegion.current?.focus()} />
          <DocumentTabs />
          <SessionRestorePrompt />
          <Onboarding />
          <CloseGuardDialog />
          <SignedTargetDialog />
          <DocumentCommandKeys />
          <PrintShortcutStatus />
          {/* tabIndex: the first-start line hands its focus to this region.
              relative: a hidden text far down a page stays inside this region,
              else the whole window scrolls. */}
          <main
            ref={mainRegion}
            tabIndex={-1}
            className="relative min-h-0 flex-1 overflow-auto p-6 outline-none"
          >
            {children}
          </main>
          <HelpPanel open={helpOpen} onOpenChange={setHelpOpen} onShowTour={showTour} />
        </div>
      </OpenFilesProvider>
    </ThemeProvider>
  );
}
