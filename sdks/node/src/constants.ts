/**
 * SDK constants
 */

/** Default API base URL */
export const DEFAULT_BASE_URL = 'https://voicegate.internal/speechtotext/v1';

/** Default request timeout in milliseconds */
export const DEFAULT_TIMEOUT = 60000;

/** Default polling interval in milliseconds */
export const DEFAULT_POLL_INTERVAL = 2000;

/** Default maximum polling attempts */
export const DEFAULT_MAX_POLL_ATTEMPTS = 300;

/** Content type for JSON transcripts */
export const CONTENT_TYPE_TRANSCRIPT_JSON = 'application/vnd.rev.transcript.v1.0+json';

/** Content type for plain text */
export const CONTENT_TYPE_PLAIN_TEXT = 'text/plain';

/** Content type for SRT captions */
export const CONTENT_TYPE_SRT = 'application/x-subrip';

/** Content type for VTT captions */
export const CONTENT_TYPE_VTT = 'text/vtt';
