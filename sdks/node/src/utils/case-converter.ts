/**
 * Case conversion utilities for API request/response handling
 *
 * The Voicegate API uses snake_case, while the SDK uses camelCase.
 */

/**
 * Convert a string from snake_case to camelCase
 */
export function snakeToCamel(str: string): string {
  return str.replace(/_([a-z])/g, (_, letter) => letter.toUpperCase());
}

/**
 * Convert a string from camelCase to snake_case
 */
export function camelToSnake(str: string): string {
  return str.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`);
}

/**
 * Date field names that should be converted to Date objects
 */
const DATE_FIELDS = new Set(['createdOn', 'completedOn', 'created_on', 'completed_on']);

/**
 * Convert an object's keys from snake_case to camelCase (deep conversion)
 */
export function snakeToCamelObject<T>(obj: unknown): T {
  if (obj === null || obj === undefined) {
    return obj as T;
  }

  if (Array.isArray(obj)) {
    return obj.map((item) => snakeToCamelObject(item)) as T;
  }

  if (typeof obj !== 'object') {
    return obj as T;
  }

  const result: Record<string, unknown> = {};

  for (const [key, value] of Object.entries(obj as Record<string, unknown>)) {
    const camelKey = snakeToCamel(key);

    // Convert date strings to Date objects
    if (DATE_FIELDS.has(key) || DATE_FIELDS.has(camelKey)) {
      if (typeof value === 'string') {
        result[camelKey] = new Date(value);
      } else {
        result[camelKey] = value;
      }
    } else if (value !== null && typeof value === 'object') {
      result[camelKey] = snakeToCamelObject(value);
    } else {
      result[camelKey] = value;
    }
  }

  return result as T;
}

/**
 * Convert an object's keys from camelCase to snake_case (deep conversion)
 */
export function camelToSnakeObject<T>(obj: unknown): T {
  if (obj === null || obj === undefined) {
    return obj as T;
  }

  if (Array.isArray(obj)) {
    return obj.map((item) => camelToSnakeObject(item)) as T;
  }

  if (typeof obj !== 'object') {
    return obj as T;
  }

  // Handle Date objects
  if (obj instanceof Date) {
    return obj.toISOString() as T;
  }

  const result: Record<string, unknown> = {};

  for (const [key, value] of Object.entries(obj as Record<string, unknown>)) {
    const snakeKey = camelToSnake(key);

    if (value !== null && typeof value === 'object') {
      result[snakeKey] = camelToSnakeObject(value);
    } else {
      result[snakeKey] = value;
    }
  }

  return result as T;
}
