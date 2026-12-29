/**
 * Base error class for Voicegate SDK
 */

/** Options for creating a Voicegate error */
export interface VoicegateErrorOptions {
  /** HTTP status code */
  statusCode?: number;

  /** Additional error details */
  details?: unknown;

  /** Original error that caused this error */
  cause?: Error;
}

/**
 * Base error class for all Voicegate SDK errors
 */
export class VoicegateError extends Error {
  /** Error code (e.g., "not_found", "unauthorized") */
  readonly error: string;

  /** HTTP status code if applicable */
  readonly statusCode?: number;

  /** Additional error details */
  readonly details?: unknown;

  constructor(error: string, message: string, options?: VoicegateErrorOptions) {
    super(message);
    this.name = 'VoicegateError';
    this.error = error;
    this.statusCode = options?.statusCode;
    this.details = options?.details;

    if (options?.cause) {
      this.cause = options.cause;
    }

    // Ensure proper prototype chain for instanceof checks
    Object.setPrototypeOf(this, new.target.prototype);
  }

  /**
   * Convert error to JSON representation
   */
  toJSON(): Record<string, unknown> {
    return {
      name: this.name,
      error: this.error,
      message: this.message,
      statusCode: this.statusCode,
      details: this.details,
    };
  }
}
