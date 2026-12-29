/**
 * Transcript-related type definitions
 */

/** Element type in a transcript */
export type ElementType = 'text' | 'punct';

/** A transcript element (word or punctuation) */
export interface Element {
  /** Element type */
  type: ElementType;

  /** Text content */
  value: string;

  /** Start timestamp in seconds */
  ts?: number;

  /** End timestamp in seconds */
  endTs?: number;

  /** Confidence score (0.0 - 1.0) */
  confidence?: number;
}

/** A monologue is a continuous speech segment by a single speaker */
export interface Monologue {
  /** Speaker index (0-based) */
  speaker: number;

  /** Elements in this monologue */
  elements: Element[];
}

/** Transcript response (follows the Rev.ai job API shape) */
export interface Transcript {
  /** List of monologues */
  monologues: Monologue[];

  /** Detected language code (set when auto-detection is used) */
  detectedLanguage?: string;
}

/** Options for getting a transcript */
export interface GetTranscriptOptions {
  /** Whether to poll until job completes */
  poll?: boolean;

  /** Polling interval in milliseconds (default: 2000) */
  pollInterval?: number;

  /** Maximum number of poll attempts (default: 300) */
  maxAttempts?: number;
}

/** Caption format */
export type CaptionFormat = 'srt' | 'vtt';

/** Options for getting captions */
export interface CaptionOptions {
  /** Caption format (default: 'srt') */
  format?: CaptionFormat;

  /** Filter to specific speaker channel */
  speakerChannel?: number;
}

/**
 * Convert a transcript to plain text
 */
export function transcriptToText(transcript: Transcript): string {
  const parts: string[] = [];
  let currentSpeaker: number | null = null;

  for (const monologue of transcript.monologues) {
    if (currentSpeaker !== monologue.speaker) {
      if (parts.length > 0) {
        parts.push('\n\n');
      }
      parts.push(`Speaker ${monologue.speaker}: `);
      currentSpeaker = monologue.speaker;
    }

    for (const element of monologue.elements) {
      parts.push(element.value);
    }
  }

  return parts.join('');
}
