# Python SDK

Python client for the voicegate transcription API. voicegate runs inside the firm's own cloud tenancy, so the client connects to the firm's own deployment.

Some methods on this page (vocabularies, captions, account) describe the intended client surface and are not yet in `sdks/python`. [sdks/python/README.md](../../sdks/python/README.md) lists what the client implements today.

## Installation

The SDK is not published to a package registry. Install it from a checkout of this repository:

```bash
pip install ./sdks/python
```

## Quick Start

```python
from voicegate import VoicegateClient

# Initialize client
client = VoicegateClient("your_api_key")

# Transcribe audio file
job = client.submit_job_url("https://example.com/audio.wav")

# Wait for completion
transcript = client.get_transcript(job.id, poll=True)
print(transcript.to_text())
```

## Authentication

```python
import os
from voicegate import VoicegateClient

# From environment variable (recommended)
client = VoicegateClient(os.environ["VOICEGATE_API_KEY"])

# Or directly
client = VoicegateClient("voicegate_tenant123_abc123def456")
```

## Async Transcription

### Submit Job from URL

```python
from voicegate import VoicegateClient, JobOptions

client = VoicegateClient("your_api_key")

# Basic submission
job = client.submit_job_url("https://example.com/audio.wav")
print(f"Job ID: {job.id}")
print(f"Status: {job.status}")

# With options
job = client.submit_job_url(
    "https://example.com/audio.wav",
    options=JobOptions(
        language="en",
        speakers_count=2,
        skip_diarization=False,
        remove_disfluencies=True,
        filter_profanity=True,
        callback_url="https://your-webhook.com/callback",
        metadata="call_id=12345"
    )
)
```

### Submit Job from File

```python
# Upload local file
with open("audio.wav", "rb") as f:
    job = client.submit_job_file(f)

# With options
with open("meeting.mp3", "rb") as f:
    job = client.submit_job_file(
        f,
        options=JobOptions(
            language="en",
            speakers_count=4
        )
    )
```

### Check Job Status

```python
# Get job details
job = client.get_job("job_abc123")
print(f"Status: {job.status}")  # in_progress, transcribed, failed
print(f"Duration: {job.duration_seconds} seconds")

# List all jobs
jobs = client.list_jobs(limit=50)
for job in jobs:
    print(f"{job.id}: {job.status}")
```

### Get Transcript

```python
# Get transcript as structured JSON
transcript = client.get_transcript("job_abc123")

# Access monologues and elements
for monologue in transcript.monologues:
    print(f"Speaker {monologue.speaker}:")
    for element in monologue.elements:
        if element.type == "text":
            print(f"  {element.value} ({element.ts:.2f}s - {element.end_ts:.2f}s)")

# Get as plain text
text = client.get_transcript_text("job_abc123")
print(text)

# Get with polling (waits for completion)
transcript = client.get_transcript("job_abc123", poll=True, poll_interval=2)
```

### Get Captions

```python
# Get SRT captions
srt = client.get_captions("job_abc123", format="srt")
with open("captions.srt", "w") as f:
    f.write(srt)

# Get VTT captions
vtt = client.get_captions("job_abc123", format="vtt")
```

### Delete Job

```python
# Delete completed job
client.delete_job("job_abc123")
```

## Real-time Streaming

```python
import asyncio
from voicegate import VoicegateStreamingClient

async def main():
    client = VoicegateStreamingClient("your_api_key")

    # Connect to streaming endpoint
    async with client.stream(
        language="en",
        content_type="audio/x-raw;layout=interleaved;rate=16000;format=S16LE;channels=1"
    ) as stream:
        # Connection established
        print(f"Session ID: {stream.session_id}")

        # Send audio chunks
        with open("audio.raw", "rb") as f:
            while chunk := f.read(4096):
                await stream.send_audio(chunk)

                # Receive transcripts
                async for message in stream.receive():
                    if message.type == "partial":
                        print(f"Partial: {message.text}")
                    elif message.type == "final":
                        print(f"Final: {message.text}")

        # Send end of stream
        await stream.end()

asyncio.run(main())
```

### Streaming with Microphone (PyAudio)

```python
import asyncio
import pyaudio
from voicegate import VoicegateStreamingClient

async def stream_from_microphone():
    client = VoicegateStreamingClient("your_api_key")

    # Initialize PyAudio
    p = pyaudio.PyAudio()
    stream = p.open(
        format=pyaudio.paInt16,
        channels=1,
        rate=16000,
        input=True,
        frames_per_buffer=1024
    )

    async with client.stream(language="en") as ws:
        try:
            while True:
                # Read audio chunk
                audio_chunk = stream.read(1024, exception_on_overflow=False)
                await ws.send_audio(audio_chunk)

                # Check for transcripts (non-blocking)
                async for message in ws.receive(timeout=0.01):
                    if message.type == "final":
                        print(f">> {message.text}")
                    elif message.type == "partial":
                        print(f"   {message.text}", end="\r")

        except KeyboardInterrupt:
            pass
        finally:
            stream.stop_stream()
            stream.close()
            p.terminate()

asyncio.run(stream_from_microphone())
```

## Custom Vocabulary

```python
# Create vocabulary
vocab = client.create_vocabulary(
    phrases=["voicegate", "SONIA", "gilt", "MiFID"]
)
print(f"Vocabulary ID: {vocab.id}")

# Use vocabulary in job
job = client.submit_job_url(
    "https://example.com/audio.wav",
    options=JobOptions(
        custom_vocabulary_id=vocab.id
    )
)

# Or use inline vocabulary
job = client.submit_job_url(
    "https://example.com/audio.wav",
    options=JobOptions(
        custom_vocabularies=[
            {"phrases": ["Voicegate", "Distil-Whisper"]}
        ]
    )
)

# List vocabularies
vocabs = client.list_vocabularies()

# Delete vocabulary
client.delete_vocabulary(vocab.id)
```

## Account Information

```python
# Get account info
account = client.get_account()
print(f"Email: {account.email}")
print(f"Remaining allowance: {account.balance_minutes} minutes")
```

## Error Handling

```python
from voicegate import VoicegateClient, VoicegateError

client = VoicegateClient("your_api_key")

try:
    job = client.get_job("job_nonexistent")
except VoicegateError as e:
    print(f"Error: {e.error}")
    print(f"Message: {e.message}")
    if e.details:
        print(f"Details: {e.details}")

# Specific error types
from voicegate.errors import (
    AuthenticationError,
    NotFoundError,
    RateLimitError,
)

try:
    job = client.submit_job_url("https://example.com/audio.wav")
except AuthenticationError:
    print("Invalid API key")
except RateLimitError:
    print("Too many requests, please wait")
```

## Using an existing Rev.ai-style client

The REST API follows the Rev.ai job API shape, so a client written for that API can point at a voicegate deployment by changing its base URL and using a voicegate API key:

```python
from rev_ai import apiclient

client = apiclient.RevAiAPIClient("your_voicegate_api_key")
client.base_url = "https://voicegate.internal/speechtotext/v1"
```

Only the endpoints listed in [docs/api-specification.yaml](../api-specification.yaml) are implemented.

## Configuration

```python
from voicegate import VoicegateClient

# Base URL of the firm's deployment
client = VoicegateClient(
    "your_api_key",
    base_url="https://voicegate.internal/speechtotext/v1"
)

# Custom timeouts
client = VoicegateClient(
    "your_api_key",
    timeout=60,  # seconds
    poll_interval=2  # seconds for get_transcript(poll=True)
)

# Custom HTTP client (httpx)
import httpx
client = VoicegateClient(
    "your_api_key",
    http_client=httpx.Client(verify="/etc/ssl/certs/firm-internal-ca.pem")  # the firm's internal CA
)
```

## Type Hints

The SDK is fully typed for IDE autocomplete and type checking:

```python
from voicegate import VoicegateClient, JobOptions, Job, Transcript

client: VoicegateClient = VoicegateClient("your_api_key")
job: Job = client.submit_job_url("https://example.com/audio.wav")
transcript: Transcript = client.get_transcript(job.id, poll=True)
```
