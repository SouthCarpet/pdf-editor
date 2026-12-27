// Certificates of invented people for the tests of the list.
import type { CertificateInfo } from "@/bindings";

/** A certificate that can sign today, from "Test Office". */
export function certificate(name: string, change: Partial<CertificateInfo> = {}): CertificateInfo {
  return {
    hash: name.padEnd(64, "0"),
    name,
    issuer: "Test Office",
    starts_at_ms: Date.UTC(2025, 0, 1, 12),
    ends_at_ms: Date.UTC(2028, 0, 1, 12),
    date: "valid",
    problem: null,
    ...change,
  };
}
