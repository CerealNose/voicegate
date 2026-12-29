/**
 * Voicegate Streaming Client
 */

import { EventEmitter } from 'events';
import WebSocket from 'ws';

import { DEFAULT_BASE_URL } from './constants';
import { VoicegateError } from './errors';
import {
  StreamOptions,
  PartialTranscript,
  FinalTranscript,
  Element,
} from './types';
import { snakeToCamelObject } from './utils';

/** Stream session events */
export interface StreamSessionEvents {
  /** Emitted when connection is established */
  connected: (sessionId: string) => void;

  /** Emitted when a partial (interim) transcript is received */
  partial: (transcript: PartialTranscript) => void;

  /** Emitted when a final transcript segment is received */
  final: (transcript: FinalTranscript) => void;

  /** Emitted when an error occurs */
  error: (error: Error) => void;

  /** Emitted when the connection is closed */
  close: () => void;
}

/**
 * Active streaming session
 *
 * @example
 * ```typescript
 * const stream = await client.stream({ language: 'en' });
 *
 * stream.on('connected', (sessionId) => {
 *   console.log(`Connected: ${sessionId}`);
 * });
 *
 * stream.on('partial', (transcript) => {
 *   console.log('Partial:', transcript.text);
 * });
 *
 * stream.on('final', (transcript) => {
 *   console.log('Final:', transcript.text);
 * });
 *
 * // Send audio
 * stream.sendAudio(audioChunk);
 *
 * // End the stream
 * await stream.end();
 * ```
 */
export class StreamSession extends EventEmitter {
  private readonly ws: WebSocket;
  private _sessionId = '';
  private _closed = false;

  /** Session ID assigned by the server */
  get sessionId(): string {
    return this._sessionId;
  }

  /** Whether the session is closed */
  get closed(): boolean {
    return this._closed;
  }

  constructor(ws: WebSocket) {
    super();
    this.ws = ws;
    this.setupHandlers();
  }

  /**
   * Set up WebSocket event handlers
   */
  private setupHandlers(): void {
    this.ws.on('message', (data: Buffer) => {
      try {
        const message = JSON.parse(data.toString());
        this.handleMessage(message);
      } catch (error) {
        this.emit('error', new VoicegateError('parse_error', 'Failed to parse message'));
      }
    });

    this.ws.on('close', () => {
      this._closed = true;
      this.emit('close');
    });

    this.ws.on('error', (error: Error) => {
      this.emit('error', error);
    });
  }

  /**
   * Handle incoming WebSocket message
   */
  private handleMessage(message: Record<string, unknown>): void {
    const type = message.type as string;

    switch (type) {
      case 'connected':
        this._sessionId = message.id as string;
        this.emit('connected', this._sessionId);
        break;

      case 'partial':
        this.emit('partial', this.buildTranscript(message, false));
        break;

      case 'final':
        this.emit('final', this.buildTranscript(message, true));
        break;

      case 'error':
        this.emit(
          'error',
          new VoicegateError('streaming_error', message.message as string)
        );
        break;

      default:
        // Unknown message type, ignore
        break;
    }
  }

  /**
   * Build transcript object from message
   */
  private buildTranscript(
    message: Record<string, unknown>,
    isFinal: boolean
  ): PartialTranscript | FinalTranscript {
    const elements = snakeToCamelObject<Element[]>(message.elements || []);
    const text = elements
      .map((e) => e.value)
      .join('');

    const base = {
      ts: message.ts as number,
      endTs: (message.end_ts ?? message.endTs) as number,
      elements,
      text,
    };

    if (isFinal) {
      return {
        ...base,
        detectedLanguage: message.detected_language as string | undefined,
      } as FinalTranscript;
    }

    return base as PartialTranscript;
  }

  /**
   * Send audio data to the stream
   *
   * @param chunk - Audio data buffer
   */
  async sendAudio(chunk: Buffer): Promise<void> {
    if (this._closed) {
      throw new VoicegateError('stream_closed', 'Stream is closed');
    }

    return new Promise((resolve, reject) => {
      this.ws.send(chunk, (error) => {
        if (error) {
          reject(error);
        } else {
          resolve();
        }
      });
    });
  }

  /**
   * Signal end of audio stream
   *
   * The server will finish processing and send final results.
   */
  async end(): Promise<void> {
    if (this._closed) {
      return;
    }

    return new Promise((resolve, reject) => {
      this.ws.send(JSON.stringify({ type: 'end' }), (error) => {
        if (error) {
          reject(error);
        } else {
          resolve();
        }
      });
    });
  }

  /**
   * Close the WebSocket connection
   */
  close(): void {
    if (!this._closed) {
      this._closed = true;
      this.ws.close();
    }
  }

  // Type-safe event emitter overrides
  override on<K extends keyof StreamSessionEvents>(
    event: K,
    listener: StreamSessionEvents[K]
  ): this {
    return super.on(event, listener);
  }

  override once<K extends keyof StreamSessionEvents>(
    event: K,
    listener: StreamSessionEvents[K]
  ): this {
    return super.once(event, listener);
  }

  override emit<K extends keyof StreamSessionEvents>(
    event: K,
    ...args: Parameters<StreamSessionEvents[K]>
  ): boolean {
    return super.emit(event, ...args);
  }
}

/** Streaming client options */
export interface VoicegateStreamingClientOptions {
  /** Base URL for the API (default: https://voicegate.internal/speechtotext/v1) */
  baseUrl?: string;
}

/**
 * Voicegate Streaming Client
 *
 * Provides real-time streaming transcription via WebSocket.
 *
 * @example
 * ```typescript
 * const client = new VoicegateStreamingClient('your_api_key');
 *
 * const stream = await client.stream({
 *   language: 'en',
 *   contentType: 'audio/x-raw;encoding=signed-integer;bits=16;rate=16000;endianness=1234',
 * });
 *
 * stream.on('final', (transcript) => {
 *   console.log('Transcribed:', transcript.text);
 * });
 *
 * // Stream audio from microphone or file
 * audioSource.on('data', (chunk) => stream.sendAudio(chunk));
 * audioSource.on('end', () => stream.end());
 * ```
 */
export class VoicegateStreamingClient {
  private readonly baseUrl: string;
  private readonly apiKey: string;

  /**
   * Create a new streaming client
   *
   * @param apiKey - Your Voicegate API key
   * @param options - Client options
   */
  constructor(apiKey: string, options?: VoicegateStreamingClientOptions) {
    if (!apiKey) {
      throw new Error('API key is required');
    }

    this.apiKey = apiKey;
    this.baseUrl = (options?.baseUrl ?? DEFAULT_BASE_URL).replace(/\/$/, '');
  }

  /**
   * Create a new streaming session
   *
   * @param options - Stream options
   * @returns A streaming session
   */
  async stream(options?: StreamOptions): Promise<StreamSession> {
    const params = new URLSearchParams({
      access_token: this.apiKey,
      language: options?.language ?? 'en',
    });

    if (options?.contentType) {
      params.set('content_type', options.contentType);
    }

    if (options?.customVocabularyId) {
      params.set('custom_vocabulary_id', options.customVocabularyId);
    }

    // Convert HTTPS URL to WSS
    const wsUrl = this.baseUrl
      .replace(/^https:\/\//, 'wss://')
      .replace(/^http:\/\//, 'ws://');

    const url = `${wsUrl}/stream?${params.toString()}`;

    return new Promise((resolve, reject) => {
      const ws = new WebSocket(url);

      ws.on('open', () => {
        resolve(new StreamSession(ws));
      });

      ws.on('error', (error) => {
        reject(new VoicegateError('connection_failed', `Failed to connect: ${error.message}`));
      });
    });
  }
}
