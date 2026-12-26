// Plan 177 A5 (controller call 16): the form "From text" keeps its last values
// while the app runs, so the stamp of the next day is one click. Nothing goes
// to the disk.
import { create } from "zustand";

interface StampFormValues {
  /** Null until the user types: the first preset in the app language. */
  text: string | null;
  secondLine: string;
  hasDate: boolean;
  color: string;
  framed: boolean;
}

interface StampFormState extends StampFormValues {
  change: (values: Partial<StampFormValues>) => void;
}

export const useStampForm = create<StampFormState>((set) => ({
  text: null,
  secondLine: "",
  hasDate: false,
  color: "#dc2626",
  framed: true,
  change: (values) => set(values),
}));
