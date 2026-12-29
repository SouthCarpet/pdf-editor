// The staged plan of Organize, by document. It outlives the Organize view, so a
// change of the tool or of the tab keeps the plan, and an Undo from another
// tool still applies.
//
// A plan belongs to the pages of the open document, not to one loaded copy: the
// workspace loads the file again after each change of the tab. Only Organize
// changes the number or the order of the pages, and it clears the plan then.
import { create } from "zustand";
import {
  createOrganizeState,
  isOrganizeDirty,
  type OrganizeState,
} from "@/components/workspace/tools/organizeModel";

export interface OrganizePlan {
  /** The number of pages of the file for which the plan was made. */
  pageCount: number;
  org: OrganizeState;
}

interface OrganizeStoreState {
  byDoc: Record<string, OrganizePlan>;
  setOrg: (docPath: string, pageCount: number, org: OrganizeState) => void;
  clear: (docPath: string) => void;
}

export const useOrganizeStore = create<OrganizeStoreState>((set) => ({
  byDoc: {},
  setOrg: (docPath, pageCount, org) =>
    set((current) => ({ byDoc: { ...current.byDoc, [docPath]: { pageCount, org } } })),
  clear: (docPath) =>
    set((current) => {
      const byDoc = { ...current.byDoc };
      delete byDoc[docPath];
      return { byDoc };
    }),
}));

/** The plan for a file with `pageCount` pages, or a new one. */
export function planOf(plan: OrganizePlan | undefined, pageCount: number): OrganizeState {
  return plan?.pageCount === pageCount ? plan.org : createOrganizeState(pageCount);
}

export function isStaged(plan: OrganizePlan | undefined): boolean {
  return plan !== undefined && isOrganizeDirty(plan.org, plan.pageCount);
}
