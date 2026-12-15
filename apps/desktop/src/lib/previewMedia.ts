export type PreviewKind = "image" | "pdf" | "video" | "unsupported";

const IMAGE_EXTENSIONS = [
  ".png",
  ".jpg",
  ".jpeg",
  ".gif",
  ".webp",
  ".bmp",
  ".svg",
  ".heic",
  ".avif",
];

const PDF_EXTENSIONS = [".pdf"];

const VIDEO_EXTENSIONS = [
  ".mp4",
  ".webm",
  ".mov",
  ".m4v",
  ".ogv",
  ".ogg",
  ".mkv",
  ".avi",
];

export function classifyPreviewKind(file: {
  name: string;
  is_directory?: boolean;
  mime_type?: string | null;
}): PreviewKind {
  if (file.is_directory) return "unsupported";

  const mime = (file.mime_type ?? "").toLowerCase().trim();
  const name = (file.name ?? "").toLowerCase().trim();

  if (mime.startsWith("image/") || IMAGE_EXTENSIONS.some((ext) => name.endsWith(ext))) {
    return "image";
  }
  if (mime === "application/pdf" || PDF_EXTENSIONS.some((ext) => name.endsWith(ext))) {
    return "pdf";
  }
  if (mime.startsWith("video/") || VIDEO_EXTENSIONS.some((ext) => name.endsWith(ext))) {
    return "video";
  }
  return "unsupported";
}

export function buildMountedDrivePath(driveLetter: string, virtualPath: string): string {
  const cleanLetter = driveLetter.trim().replace(/[:\\]+$/g, "") || "V";
  const cleanRel = virtualPath.replace(/^[\\/]+/, "").replace(/\//g, "\\");
  return cleanRel ? `${cleanLetter}:\\${cleanRel}` : `${cleanLetter}:\\`;
}