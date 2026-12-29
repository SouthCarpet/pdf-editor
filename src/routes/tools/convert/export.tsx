import { createFileRoute, redirect } from "@tanstack/react-router";
import { convertSearch } from "@/lib/convertSearch";

/** The address of 1.1.0. It goes on to the one Convert tool. */
export const Route = createFileRoute("/tools/convert/export")({
  validateSearch: (search: Record<string, unknown>) =>
    convertSearch({ ...search, direction: "export" }),
  beforeLoad: ({ search }) => {
    throw redirect({ to: "/tools/convert", search, replace: true });
  },
});
