import { createFileRoute } from "@tanstack/react-router";
import { ConvertTool } from "@/components/tools/ConvertTool";
import { convertSearch } from "@/lib/convertSearch";

export const Route = createFileRoute("/tools/convert/")({
  component: ConvertTool,
  validateSearch: convertSearch,
});
