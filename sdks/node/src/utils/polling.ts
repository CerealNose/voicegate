/**
 * Polling utilities for async operations
 */

import { TimeoutError } from '../errors';

/** Polling options */
export interface PollOptions<T> {
  /** Polling interval in milliseconds */
  interval: number;

  /** Maximum number of polling attempts */
  maxAttempts: number;

  /** Function to determine if polling should stop */
  shouldStop: (result: T) => boolean;

  /** Operation name for error messages */
  operationName?: string;
}

/**
 * Sleep for a specified duration
 */
export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/**
 * Poll a function until a condition is met
 */
export async function poll<T>(
  fn: () => Promise<T>,
  options: PollOptions<T>
): Promise<T> {
  const { interval, maxAttempts, shouldStop, operationName = 'Polling' } = options;

  let attempts = 0;

  while (attempts < maxAttempts) {
    const result = await fn();

    if (shouldStop(result)) {
      return result;
    }

    attempts++;
    await sleep(interval);
  }

  throw new TimeoutError(operationName);
}
