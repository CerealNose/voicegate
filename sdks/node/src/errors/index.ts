/**
 * Error exports for Voicegate SDK
 */

export { VoicegateError, VoicegateErrorOptions } from './base';
export {
  AuthenticationError,
  NotFoundError,
  BadRequestError,
  ConflictError,
  RateLimitError,
  InsufficientBalanceError,
  TimeoutError,
  JobFailedError,
  createErrorFromResponse,
} from './errors';
