/**
 * Custom vocabulary type definitions
 */

/** Vocabulary status */
export type VocabularyStatus = 'in_progress' | 'complete' | 'failed';

/** Custom vocabulary (follows the Rev.ai job API shape) */
export interface CustomVocabulary {
  /** Vocabulary ID (format: vocab_xxx) */
  id: string;

  /** Vocabulary status */
  status: VocabularyStatus;

  /** Creation timestamp */
  createdOn: Date;

  /** List of phrases */
  phrases: string[];

  /** Custom metadata */
  metadata?: string;
}

/** Options for creating a custom vocabulary */
export interface CreateVocabularyOptions {
  /** List of custom phrases/terms (max 50) */
  phrases: string[];

  /** Custom metadata (max 512 chars) */
  metadata?: string;
}
