import type { AccountInfo, NodeInfo } from "../types";

export type SearchFileTypeFilter =
  | "all"
  | "folders"
  | "documents"
  | "images"
  | "videos"
  | "audio"
  | "archives"
  | "other";

export type SearchFilters = {
  accountId: string;
  fileType: SearchFileTypeFilter;
  includeFolders: boolean;
};

export const DEFAULT_SEARCH_FILTERS: SearchFilters = {
  accountId: "all",
  fileType: "all",
  includeFolders: true,
};

export const SEARCH_FILE_TYPE_OPTIONS: ReadonlyArray<{
  value: SearchFileTypeFilter;
  label: string;
}> = [
  { value: "all", label: "All types" },
  { value: "folders", label: "Folders" },
  { value: "documents", label: "Documents" },
  { value: "images", label: "Images" },
  { value: "videos", label: "Videos" },
  { value: "audio", label: "Audio" },
  { value: "archives", label: "Archives" },
  { value: "other", label: "Other files" },
];

const DOCUMENT_EXTENSIONS = new Set([
  "pdf",
  "doc",
  "docx",
  "txt",
  "md",
  "rtf",
  "odt",
  "csv",
  "tsv",
  "xls",
  "xlsx",
  "ods",
  "ppt",
  "pptx",
  "odp",
  "json",
  "xml",
  "yaml",
  "yml",
]);

const IMAGE_EXTENSIONS = new Set([
  "png",
  "jpg",
  "jpeg",
  "gif",
  "webp",
  "svg",
  "bmp",
  "ico",
  "tif",
  "tiff",
  "heic",
  "avif",
]);

const VIDEO_EXTENSIONS = new Set([
  "mp4",
  "mov",
  "mkv",
  "webm",
  "avi",
  "wmv",
  "flv",
  "m4v",
]);

const AUDIO_EXTENSIONS = new Set([
  "mp3",
  "wav",
  "flac",
  "m4a",
  "ogg",
  "aac",
  "wma",
  "opus",
]);

const ARCHIVE_EXTENSIONS = new Set([
  "zip",
  "tar",
  "gz",
  "tgz",
  "bz2",
  "xz",
  "7z",
  "rar",
]);

const DOCUMENT_MIME_PREFIXES = [
  "application/pdf",
  "application/msword",
  "application/vnd.openxmlformats-officedocument",
  "application/vnd.ms-",
  "application/vnd.oasis.opendocument",
  "application/vnd.google-apps.document",
  "application/vnd.google-apps.spreadsheet",
  "application/vnd.google-apps.presentation",
  "application/rtf",
  "application/json",
  "text/",
];

const ARCHIVE_MIMES = new Set([
  "application/zip",
  "application/x-zip-compressed",
  "application/x-tar",
  "application/gzip",
  "application/x-gzip",
  "application/x-7z-compressed",
  "application/x-rar-compressed",
  "application/vnd.rar",
]);

function fileExtension(name: string): string {
  const trimmed = name.trim().toLowerCase();
  const dot = trimmed.lastIndexOf(".");
  if (dot <= 0 || dot === trimmed.length - 1) return "";
  return trimmed.slice(dot + 1);
}

export function classifyNodeFileType(
  node: Pick<NodeInfo, "is_directory" | "mime_type" | "name">,
): Exclude<SearchFileTypeFilter, "all"> {
  if (node.is_directory) return "folders";

  const mime = (node.mime_type ?? "").trim().toLowerCase();
  const ext = fileExtension(node.name);

  if (mime.startsWith("image/") || IMAGE_EXTENSIONS.has(ext)) return "images";
  if (mime.startsWith("video/") || VIDEO_EXTENSIONS.has(ext)) return "videos";
  if (mime.startsWith("audio/") || AUDIO_EXTENSIONS.has(ext)) return "audio";
  if (ARCHIVE_MIMES.has(mime) || ARCHIVE_EXTENSIONS.has(ext)) return "archives";
  if (
    DOCUMENT_MIME_PREFIXES.some((prefix) => mime.startsWith(prefix)) ||
    DOCUMENT_EXTENSIONS.has(ext)
  ) {
    return "documents";
  }
  return "other";
}

export function hasActiveSearchFilters(filters: SearchFilters): boolean {
  if (filters.accountId !== "all") return true;
  if (filters.fileType !== "all") return true;
  return false;
}

export function filterSearchResults<
  T extends Pick<NodeInfo, "account_id" | "is_directory" | "mime_type" | "name">,
>(nodes: readonly T[], filters: SearchFilters): T[] {
  const accountId = filters.accountId;
  const fileType = filters.fileType;
  const includeFolders = filters.includeFolders;

  if (accountId === "all" && fileType === "all") {
    return [...nodes];
  }

  return nodes.filter((node) => {
    if (accountId !== "all" && node.account_id !== accountId) {
      return false;
    }

    if (fileType === "all") {
      return true;
    }

    if (fileType === "folders") {
      return node.is_directory;
    }

    if (node.is_directory) {
      return includeFolders;
    }

    return classifyNodeFileType(node) === fileType;
  });
}

export function describeActiveSearchFilters(
  filters: SearchFilters,
  accounts: readonly Pick<AccountInfo, "id" | "email">[],
): string[] {
  const parts: string[] = [];
  if (filters.accountId !== "all") {
    const email = accounts.find((a) => a.id === filters.accountId)?.email ?? filters.accountId;
    parts.push(`Account: ${email}`);
  }
  if (filters.fileType !== "all") {
    const label =
      SEARCH_FILE_TYPE_OPTIONS.find((opt) => opt.value === filters.fileType)?.label ??
      filters.fileType;
    if (filters.fileType === "folders") {
      parts.push("Type: Folders only");
    } else if (filters.includeFolders) {
      parts.push(`Type: ${label} + Folders`);
    } else {
      parts.push(`Type: ${label} only`);
    }
  }
  return parts;
}
