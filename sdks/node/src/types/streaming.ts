/**
 * Streaming type definitions
 */

import { Element } from './transcript';

/** Options for streaming connection */
export interface StreamOptions {
  /** ISO 639-1 language code (default: "en") */
  language?: string;

  /** Audio content type (e.g., "audio/x-raw;encoding=signed-integer;bits=16;rate=16000;endianness=1234") */
  contentType?: string;

  /** ID of pre-created custom vocabulary */
  customVocabularyId?: string;
}

/** Partial (interim) transcript from streaming */
export interface PartialTranscript {
  /** Start timestamp in seconds */
  ts: number;

  /** End timestamp in seconds */
  endTs: number;

  /** Elements in this partial result */
  elements: Element[];

  /** Convenience text representation */
  text: string;
}

/** Final transcript segment from streaming */
export interface FinalTranscript {
  /** Start timestamp in seconds */
  ts: number;

  /** End timestamp in seconds */
  endTs: number;

  /** Elements in this final result */
  elements: Element[];

  /** Convenience text representation */
  text: string;

  /** Detected language code (when auto-detection is used) */
  detectedLanguage?: string;
}

/** Stream message types */
export type StreamMessageType = 'connected' | 'partial' | 'final' | 'error';
