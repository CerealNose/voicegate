/**
 * MIME type utilities for file uploads
 */

/** Map of file extensions to MIME types */
const MIME_TYPES: Record<string, string> = {
  '.wav': 'audio/wav',
  '.wave': 'audio/wav',
  '.mp3': 'audio/mpeg',
  '.mp4': 'audio/mp4',
  '.m4a': 'audio/mp4',
  '.flac': 'audio/flac',
  '.ogg': 'audio/ogg',
  '.opus': 'audio/ogg',
  '.webm': 'audio/webm',
  '.aac': 'audio/aac',
  '.wma': 'audio/x-ms-wma',
  '.amr': 'audio/amr',
};

/**
 * Infer MIME type from filename or path
 *
 * @param filename - Filename or path
 * @returns MIME type or 'application/octet-stream' if unknown
 */
export function inferMimeType(filename: string): string {
  const ext = filename.toLowerCase().match(/\.[^.]+$/)?.[0];

  if (ext && MIME_TYPES[ext]) {
    return MIME_TYPES[ext];
  }

  return 'application/octet-stream';
}

/**
 * Get file extension from MIME type
 *
 * @param mimeType - MIME type
 * @returns File extension (with dot) or undefined if unknown
 */
export function getExtensionFromMimeType(mimeType: string): string | undefined {
  for (const [ext, mime] of Object.entries(MIME_TYPES)) {
    if (mime === mimeType) {
      return ext;
    }
  }
  return undefined;
}
