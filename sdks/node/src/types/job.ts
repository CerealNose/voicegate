/**
 * Job-related type definitions
 */

/** Job status */
export type JobStatus = 'in_progress' | 'transcribed' | 'failed';

/** Job type */
export type JobType = 'async' | 'stream';

/** Job priority level */
export type JobPriority = 'realtime' | 'high' | 'standard' | 'low' | 'batch';

/** Inline vocabulary for job submission */
export interface InlineVocabulary {
  phrases: string[];
}

/** Options for submitting a transcription job */
export interface JobOptions {
  /** ISO 639-1 language code (default: "en"), or "auto" for auto-detection */
  language?: string;

  /** Expected number of speakers (for diarization) */
  speakersCount?: number;

  /** Number of audio channels with separate speakers */
  speakerChannelsCount?: number;

  /** ID of pre-created custom vocabulary */
  customVocabularyId?: string;

  /** Inline custom vocabularies (max 10, each with max 50 phrases) */
  customVocabularies?: InlineVocabulary[];

  /** Skip speaker diarization */
  skipDiarization?: boolean;

  /** Skip automatic punctuation */
  skipPunctuation?: boolean;

  /** Remove filler words (um, uh, etc.) */
  removeDisfluencies?: boolean;

  /** Replace profanity with asterisks */
  filterProfanity?: boolean;

  /** Webhook URL for job completion notification */
  callbackUrl?: string;

  /** Custom metadata string (max 512 chars) */
  metadata?: string;

  /** Auto-delete job after N seconds (max 30 days = 2592000) */
  deleteAfterSeconds?: number;

  /** Job priority */
  priority?: JobPriority;
}

/** Transcription job (follows the Rev.ai job API shape) */
export interface Job {
  /** Job ID (format: job_xxx) */
  id: string;

  /** Job status */
  status: JobStatus;

  /** Job type */
  type: JobType;

  /** Detected/specified language (ISO 639-1 code) */
  language?: string;

  /** Job creation timestamp */
  createdOn: Date;

  /** Job completion timestamp */
  completedOn?: Date;

  /** Audio duration in seconds */
  durationSeconds?: number;

  /** Source media URL */
  mediaUrl?: string;

  /** Custom metadata */
  metadata?: string;

  /** Error message if status is failed */
  failure?: string;

  /** Detailed error information */
  failureDetail?: string;
}

/** Options for listing jobs */
export interface ListJobsOptions {
  /** Maximum number of jobs to return (default: 100, max: 1000) */
  limit?: number;

  /** Cursor for pagination (job ID to start after) */
  startingAfter?: string;
}
