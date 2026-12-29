import { createContext, useContext } from "react";
import type { OpenPathsResult } from "./openPaths";

/** Takes the files of a drop on the window. */
export type DropTaker = (paths: string[]) => void;

export interface OpenFilesContextValue {
  browseForPdfs: () => Promise<void>;
  openPaths: (paths: string[]) => Promise<OpenPathsResult>;
  /** Gives each drop to `taker` in place of opening it, until the returned
   * function runs. The place that came last wins. */
  takeDrops: (taker: DropTaker) => () => void;
}

export const OpenFilesContext = createContext<OpenFilesContextValue | null>(null);

const unavailableOpening: OpenFilesContextValue = {
  browseForPdfs: async () => {},
  openPaths: async () => ({ opened: 0, failures: [], ignored: 0, focusedPath: null }),
  takeDrops: () => () => {},
};

export function useOpenFiles(): OpenFilesContextValue {
  return useContext(OpenFilesContext) ?? unavailableOpening;
}
