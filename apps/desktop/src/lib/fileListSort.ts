import type { NodeInfo } from "../types";

export type FileSortColumn = "name" | "modified" | "type" | "size";

export type FileSort = {
  column: FileSortColumn;
  direction: "ascending" | "descending";
};

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

export function fileTypeLabel(node: NodeInfo) {
  if (node.is_directory) return "File folder";
  const mime = node.mime_type ?? "";
  if (mime.includes("image")) return "Image";
  if (mime.includes("video")) return "Video";
  if (mime.includes("audio")) return "Audio";
  if (mime.includes("pdf")) return "PDF";
  if (mime.includes("zip") || mime.includes("compressed")) return "Compressed folder";
  if (mime.includes("spreadsheet") || mime.includes("excel")) return "Spreadsheet";
  if (mime.includes("document") || mime.includes("word")) return "Document";
  const ext = node.name.includes(".") ? node.name.split(".").pop()?.toUpperCase() : null;
  return ext ? `${ext} File` : "File";
}

function columnValue(node: NodeInfo, column: FileSortColumn) {
  switch (column) {
    case "name":
      return node.name;
    case "type":
      return fileTypeLabel(node);
    case "modified": {
      const timestamp = node.modified_at ? Date.parse(node.modified_at) : NaN;
      return Number.isFinite(timestamp) ? timestamp : null;
    }
    case "size":
      return node.size != null && Number.isFinite(node.size) && node.size >= 0 ? node.size : null;
  }
}

export function sortFileList(nodes: readonly NodeInfo[], { column, direction }: FileSort): NodeInfo[] {
  const entries = nodes.map((node) => ({ node, value: columnValue(node, column) }));
  const order = direction === "ascending" ? 1 : -1;
  entries.sort((a, b) => {
    if (a.node.is_directory !== b.node.is_directory) return a.node.is_directory ? -1 : 1;
    if (a.value === null) return b.value === null ? 0 : 1;
    if (b.value === null) return -1;
    if (typeof a.value === "number" && typeof b.value === "number") {
      return order * (a.value - b.value);
    }
    return order * collator.compare(String(a.value), String(b.value));
  });
  return entries.map(({ node }) => node);
}
