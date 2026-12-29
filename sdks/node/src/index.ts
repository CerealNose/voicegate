/**
 * Voicegate Node.js SDK
 *
 * Client for the voicegate transcription API. The API follows the Rev.ai job API shape.
 *
 * @example
 * ```typescript
 * import { VoicegateClient, VoicegateStreamingClient } from 'voicegate-node-sdk';
 *
 * // REST API client
 * const client = new VoicegateClient('your_api_key');
 * const job = await client.submitJobUrl('https://example.com/audio.mp3');
 * const transcript = await client.getTranscript(job.id, { poll: true });
 *
 * // Streaming client
 * const streaming = new VoicegateStreamingClient('your_api_key');
 * const stream = await streaming.stream({ language: 'en' });
 * stream.on('final', (t) => console.log(t.text));
 * ```
 *
 * @packageDocumentation
 */

// Main clients
export { VoicegateClient, VoicegateClientOptions } from './client';
export {
  VoicegateStreamingClient,
  VoicegateStreamingClientOptions,
  StreamSession,
  StreamSessionEvents,
} from './streaming-client';

// Types
export * from './types';

// Errors
export * from './errors';

// Utilities (for advanced use)
export { transcriptToText } from './types/transcript';
