// Plan 177 A5 part C, controller calls 33 to 36: the certificates that Windows
// links to a private key, and the one that the user chose.
import { useEffect, useState } from "react";
import { commands, type CertificateInfo } from "@/bindings";
import { caught, stepOf, type SignOrder } from "@/lib/newCopy";
import type { CommandError } from "@/lib/workFiles";

export type CertificateList =
  | { step: "reading" }
  | { step: "ready"; certificates: CertificateInfo[] }
  | { step: "failed"; error: CommandError };

export interface CertificateChoiceState {
  list: CertificateList;
  /** For a card that the user connects while the list is open. */
  readAgain: () => void;
  chosen: CertificateInfo | null;
  choose: (hash: string) => void;
  dateIsFine: boolean;
  setDateIsFine: (isFine: boolean) => void;
  /** Null until everything that a signature needs is decided. */
  order: Pick<SignOrder, "certificate" | "outOfDateIsFine"> | null;
}

/** Reads the list when `isWanted` turns true. No key opens for it. */
export function useCertificateChoice(isWanted: boolean): CertificateChoiceState {
  const [list, setList] = useState<CertificateList>({ step: "reading" });
  const [round, setRound] = useState(0);
  const [picked, setPicked] = useState<string | null>(null);
  const [dateIsFine, setDateIsFine] = useState(false);

  useEffect(() => {
    if (!isWanted) return;
    let isCurrent = true;
    void readList().then((next) => {
      if (isCurrent) setList(next);
    });
    return () => {
      isCurrent = false;
      setList({ step: "reading" });
    };
  }, [isWanted, round]);

  const chosen = chosenOf(list, picked);
  const isDecided = chosen !== null && (chosen.date === "valid" || dateIsFine);
  return {
    list,
    readAgain: () => setRound((count) => count + 1),
    chosen,
    choose: (hash) => {
      setPicked(hash);
      setDateIsFine(false);
    },
    dateIsFine,
    setDateIsFine,
    order: isDecided ? { certificate: chosen.hash, outOfDateIsFine: dateIsFine } : null,
  };
}

async function readList(): Promise<CertificateList> {
  const read = await caught(async () => stepOf(await commands.listCertificatesCmd()));
  return read.ok
    ? { step: "ready", certificates: read.value }
    : { step: "failed", error: read.error };
}

/** The one that the user picked. Nobody has to pick when only one certificate
 * can sign and its date is right. */
function chosenOf(list: CertificateList, picked: string | null): CertificateInfo | null {
  if (list.step !== "ready") return null;
  const able = list.certificates.filter(({ problem }) => problem === null);
  if (picked !== null) return able.find(({ hash }) => hash === picked) ?? null;
  const [only] = able;
  return able.length === 1 && only?.date === "valid" ? only : null;
}
