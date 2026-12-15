import type { FilePreview } from "../types";

export function createObjectUrlFromPreview(data: FilePreview): string {
  const bin = Uint8Array.from(atob(data.data_base64), (c) => c.charCodeAt(0));
  const blob = new Blob([bin], { type: data.mime_type || "image/*" });
  return URL.createObjectURL(blob);
}

export interface LoadImagePreviewOptions {
  readFilePreview: (virtualPath: string) => Promise<FilePreview>;
  createObjectUrl?: (data: FilePreview) => string;
  onStart?: () => void;
  onSuccess: (data: FilePreview, url: string) => void;
  onError: (error: unknown) => void;
  onSettled?: () => void;
}

/** Tracks the latest active preview request so stale responses and dismissed previews never update UI or leak object URLs. */
export function createImagePreviewController(
  deps: { revokeObjectUrl?: (url: string) => void } = {},
) {
  const revoke = deps.revokeObjectUrl ?? ((url: string) => URL.revokeObjectURL(url));
  let activeRequestId = 0;

  return {
    cancel(): void {
      activeRequestId += 1;
    },

    async load(virtualPath: string, options: LoadImagePreviewOptions): Promise<void> {
      const requestId = ++activeRequestId;
      const createUrl = options.createObjectUrl ?? createObjectUrlFromPreview;
      options.onStart?.();
      try {
        const data = await options.readFilePreview(virtualPath);
        if (activeRequestId !== requestId) {
          return;
        }
        const url = createUrl(data);
        if (activeRequestId !== requestId) {
          revoke(url);
          return;
        }
        options.onSuccess(data, url);
      } catch (error) {
        if (activeRequestId !== requestId) {
          return;
        }
        options.onError(error);
      } finally {
        if (activeRequestId === requestId) {
          options.onSettled?.();
        }
      }
    },
  };
}
