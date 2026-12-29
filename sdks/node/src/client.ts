/**
 * Voicegate REST API Client
 */

import * as fs from 'fs';
import * as path from 'path';

import {
  DEFAULT_BASE_URL,
  DEFAULT_TIMEOUT,
  DEFAULT_POLL_INTERVAL,
  DEFAULT_MAX_POLL_ATTEMPTS,
  CONTENT_TYPE_TRANSCRIPT_JSON,
  CONTENT_TYPE_PLAIN_TEXT,
  CONTENT_TYPE_SRT,
  CONTENT_TYPE_VTT,
} from './constants';
import { JobFailedError } from './errors';
import {
  Job,
  JobOptions,
  ListJobsOptions,
  Transcript,
  GetTranscriptOptions,
  CaptionOptions,
  CustomVocabulary,
  CreateVocabularyOptions,
  Account,
} from './types';
import { HttpClient, poll, inferMimeType, camelToSnakeObject } from './utils';

/** Client configuration options */
export interface VoicegateClientOptions {
  /** Base URL for the API (default: https://voicegate.internal/speechtotext/v1) */
  baseUrl?: string;

  /** Request timeout in milliseconds (default: 60000) */
  timeout?: number;

  /** Polling interval in milliseconds (default: 2000) */
  pollInterval?: number;

  /** Maximum polling attempts (default: 300) */
  maxPollAttempts?: number;
}

/**
 * Voicegate REST API Client
 *
 * Provides async transcription, job management, and vocabulary operations.
 *
 * @example
 * ```typescript
 * const client = new VoicegateClient('your_api_key');
 *
 * // Submit a job
 * const job = await client.submitJobUrl('https://example.com/audio.mp3', {
 *   language: 'en',
 *   speakersCount: 2,
 * });
 *
 * // Get transcript (with polling)
 * const transcript = await client.getTranscript(job.id, { poll: true });
 * ```
 */
export class VoicegateClient {
  private readonly http: HttpClient;
  private readonly pollInterval: number;
  private readonly maxPollAttempts: number;

  /**
   * Create a new Voicegate client
   *
   * @param apiKey - Your Voicegate API key
   * @param options - Client configuration options
   */
  constructor(apiKey: string, options?: VoicegateClientOptions) {
    if (!apiKey) {
      throw new Error('API key is required');
    }

    this.http = new HttpClient({
      baseUrl: options?.baseUrl ?? DEFAULT_BASE_URL,
      apiKey,
      timeout: options?.timeout ?? DEFAULT_TIMEOUT,
    });

    this.pollInterval = options?.pollInterval ?? DEFAULT_POLL_INTERVAL;
    this.maxPollAttempts = options?.maxPollAttempts ?? DEFAULT_MAX_POLL_ATTEMPTS;
  }

  // ============================================================
  // Job Methods
  // ============================================================

  /**
   * Submit a transcription job from a URL
   *
   * @param url - URL of the audio/video file
   * @param options - Job options
   * @returns The created job
   */
  async submitJobUrl(url: string, options?: JobOptions): Promise<Job> {
    const body = {
      mediaUrl: url,
      ...options,
    };

    return this.http.post<Job>('/jobs', body);
  }

  /**
   * Submit a transcription job from a file
   *
   * @param input - File path, ReadStream, or Buffer
   * @param options - Job options
   * @returns The created job
   */
  async submitJobFile(
    input: string | fs.ReadStream | Buffer,
    options?: JobOptions
  ): Promise<Job> {
    const formData = new FormData();

    // Prepare the file for upload
    let filename: string;
    let fileBlob: Blob;

    if (typeof input === 'string') {
      // File path
      const buffer = fs.readFileSync(input);
      filename = path.basename(input);
      fileBlob = new Blob([buffer], { type: inferMimeType(filename) });
    } else if (Buffer.isBuffer(input)) {
      // Buffer
      filename = 'audio';
      fileBlob = new Blob([input], { type: 'application/octet-stream' });
    } else {
      // ReadStream - read into buffer
      const chunks: Buffer[] = [];
      for await (const chunk of input) {
        chunks.push(Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk));
      }
      const buffer = Buffer.concat(chunks);
      filename = input.path ? path.basename(input.path.toString()) : 'audio';
      fileBlob = new Blob([buffer], { type: inferMimeType(filename) });
    }

    formData.append('media', fileBlob, filename);

    // Add options as JSON if provided
    if (options) {
      const optionsJson = JSON.stringify(camelToSnakeObject(options));
      formData.append('options', optionsJson);
    }

    return this.http.postForm<Job>('/jobs', formData);
  }

  /**
   * Get a job by ID
   *
   * @param jobId - Job ID
   * @returns The job
   */
  async getJob(jobId: string): Promise<Job> {
    return this.http.get<Job>(`/jobs/${jobId}`);
  }

  /**
   * List jobs
   *
   * @param options - Listing options
   * @returns Array of jobs
   */
  async listJobs(options?: ListJobsOptions): Promise<Job[]> {
    const params = new URLSearchParams();

    if (options?.limit) {
      params.set('limit', options.limit.toString());
    }
    if (options?.startingAfter) {
      params.set('starting_after', options.startingAfter);
    }

    const query = params.toString();
    const path = query ? `/jobs?${query}` : '/jobs';

    return this.http.get<Job[]>(path);
  }

  /**
   * Delete a job
   *
   * @param jobId - Job ID
   */
  async deleteJob(jobId: string): Promise<void> {
    await this.http.delete(`/jobs/${jobId}`);
  }

  // ============================================================
  // Transcript Methods
  // ============================================================

  /**
   * Get transcript for a job
   *
   * @param jobId - Job ID
   * @param options - Options including polling
   * @returns The transcript
   */
  async getTranscript(
    jobId: string,
    options?: GetTranscriptOptions
  ): Promise<Transcript> {
    // Poll for job completion if requested
    if (options?.poll) {
      const job = await poll(
        () => this.getJob(jobId),
        {
          interval: options.pollInterval ?? this.pollInterval,
          maxAttempts: options.maxAttempts ?? this.maxPollAttempts,
          shouldStop: (j) => j.status !== 'in_progress',
          operationName: 'Job completion',
        }
      );

      if (job.status === 'failed') {
        throw new JobFailedError(
          jobId,
          job.failure ?? 'Job failed',
          job.failureDetail
        );
      }
    }

    return this.http.get<Transcript>(`/jobs/${jobId}/transcript`, {
      headers: {
        Accept: CONTENT_TYPE_TRANSCRIPT_JSON,
      },
    });
  }

  /**
   * Get transcript as plain text
   *
   * @param jobId - Job ID
   * @returns Plain text transcript
   */
  async getTranscriptText(jobId: string): Promise<string> {
    return this.http.get<string>(`/jobs/${jobId}/transcript`, {
      headers: {
        Accept: CONTENT_TYPE_PLAIN_TEXT,
      },
    });
  }

  /**
   * Get captions for a job
   *
   * @param jobId - Job ID
   * @param options - Caption options
   * @returns Captions as string (SRT or VTT format)
   */
  async getCaptions(jobId: string, options?: CaptionOptions): Promise<string> {
    const params = new URLSearchParams();

    if (options?.speakerChannel !== undefined) {
      params.set('speaker_channel', options.speakerChannel.toString());
    }

    const query = params.toString();
    const path = query ? `/jobs/${jobId}/captions?${query}` : `/jobs/${jobId}/captions`;

    const accept = options?.format === 'vtt' ? CONTENT_TYPE_VTT : CONTENT_TYPE_SRT;

    return this.http.get<string>(path, {
      headers: {
        Accept: accept,
      },
    });
  }

  // ============================================================
  // Vocabulary Methods
  // ============================================================

  /**
   * Create a custom vocabulary
   *
   * @param options - Vocabulary options
   * @returns The created vocabulary
   */
  async createVocabulary(options: CreateVocabularyOptions): Promise<CustomVocabulary> {
    return this.http.post<CustomVocabulary>('/vocabularies', options);
  }

  /**
   * List custom vocabularies
   *
   * @returns Array of vocabularies
   */
  async listVocabularies(): Promise<CustomVocabulary[]> {
    return this.http.get<CustomVocabulary[]>('/vocabularies');
  }

  /**
   * Get a vocabulary by ID
   *
   * @param vocabId - Vocabulary ID
   * @returns The vocabulary
   */
  async getVocabulary(vocabId: string): Promise<CustomVocabulary> {
    return this.http.get<CustomVocabulary>(`/vocabularies/${vocabId}`);
  }

  /**
   * Delete a vocabulary
   *
   * @param vocabId - Vocabulary ID
   */
  async deleteVocabulary(vocabId: string): Promise<void> {
    await this.http.delete(`/vocabularies/${vocabId}`);
  }

  // ============================================================
  // Account Methods
  // ============================================================

  /**
   * Get account information
   *
   * @returns Account details
   */
  async getAccount(): Promise<Account> {
    return this.http.get<Account>('/account');
  }
}
