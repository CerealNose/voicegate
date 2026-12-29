/**
 * HTTP client wrapper for Voicegate API
 */

import { createErrorFromResponse, VoicegateError } from '../errors';
import { camelToSnakeObject, snakeToCamelObject } from './case-converter';

/** HTTP client options */
export interface HttpClientOptions {
  /** Base URL for the API */
  baseUrl: string;

  /** API key for authentication */
  apiKey: string;

  /** Request timeout in milliseconds */
  timeout: number;
}

/** Request options */
export interface RequestOptions {
  /** Additional headers */
  headers?: Record<string, string>;

  /** Request timeout override */
  timeout?: number;
}

/**
 * HTTP client for making API requests
 */
export class HttpClient {
  private readonly baseUrl: string;
  private readonly apiKey: string;
  private readonly timeout: number;

  constructor(options: HttpClientOptions) {
    this.baseUrl = options.baseUrl.replace(/\/$/, ''); // Remove trailing slash
    this.apiKey = options.apiKey;
    this.timeout = options.timeout;
  }

  /**
   * Make a GET request
   */
  async get<T>(path: string, options?: RequestOptions): Promise<T> {
    return this.request<T>('GET', path, undefined, options);
  }

  /**
   * Make a POST request with JSON body
   */
  async post<T>(
    path: string,
    body?: unknown,
    options?: RequestOptions
  ): Promise<T> {
    return this.request<T>('POST', path, body, options);
  }

  /**
   * Make a POST request with FormData
   */
  async postForm<T>(
    path: string,
    formData: FormData,
    options?: RequestOptions
  ): Promise<T> {
    const url = `${this.baseUrl}${path}`;
    const timeout = options?.timeout ?? this.timeout;

    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), timeout);

    try {
      const response = await fetch(url, {
        method: 'POST',
        headers: {
          Authorization: `Bearer ${this.apiKey}`,
          ...options?.headers,
        },
        body: formData,
        signal: controller.signal,
      });

      return this.handleResponse<T>(response);
    } catch (error) {
      if (error instanceof Error && error.name === 'AbortError') {
        throw new VoicegateError('timeout', 'Request timed out');
      }
      throw error;
    } finally {
      clearTimeout(timeoutId);
    }
  }

  /**
   * Make a DELETE request
   */
  async delete(path: string, options?: RequestOptions): Promise<void> {
    await this.request<void>('DELETE', path, undefined, options);
  }

  /**
   * Make an HTTP request
   */
  private async request<T>(
    method: string,
    path: string,
    body?: unknown,
    options?: RequestOptions
  ): Promise<T> {
    const url = `${this.baseUrl}${path}`;
    const timeout = options?.timeout ?? this.timeout;

    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), timeout);

    const headers: Record<string, string> = {
      Authorization: `Bearer ${this.apiKey}`,
      ...options?.headers,
    };

    if (body !== undefined) {
      headers['Content-Type'] = 'application/json';
    }

    try {
      const response = await fetch(url, {
        method,
        headers,
        body: body !== undefined ? JSON.stringify(camelToSnakeObject(body)) : undefined,
        signal: controller.signal,
      });

      return this.handleResponse<T>(response);
    } catch (error) {
      if (error instanceof Error && error.name === 'AbortError') {
        throw new VoicegateError('timeout', 'Request timed out');
      }
      throw error;
    } finally {
      clearTimeout(timeoutId);
    }
  }

  /**
   * Handle HTTP response
   */
  private async handleResponse<T>(response: Response): Promise<T> {
    // Handle no content responses
    if (response.status === 204) {
      return undefined as T;
    }

    // Check content type
    const contentType = response.headers.get('content-type') || '';

    // Handle text responses (captions, plain text transcripts)
    if (contentType.includes('text/')) {
      const text = await response.text();
      if (!response.ok) {
        throw new VoicegateError(
          'request_failed',
          text || `Request failed with status ${response.status}`,
          { statusCode: response.status }
        );
      }
      return text as T;
    }

    // Handle JSON responses
    let body: Record<string, unknown>;
    try {
      body = await response.json();
    } catch {
      if (!response.ok) {
        throw new VoicegateError(
          'request_failed',
          `Request failed with status ${response.status}`,
          { statusCode: response.status }
        );
      }
      return undefined as T;
    }

    if (!response.ok) {
      throw createErrorFromResponse(response.status, body as {
        error?: string;
        message?: string;
        details?: unknown;
      });
    }

    // Convert snake_case to camelCase
    return snakeToCamelObject<T>(body);
  }
}
