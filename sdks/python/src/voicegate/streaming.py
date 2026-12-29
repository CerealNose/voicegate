"""Voicegate real-time streaming transcription client."""

import asyncio
import json
from typing import AsyncIterator, Callable, Optional

import websockets
from websockets.asyncio.client import connect

from .errors import StreamingError
from .models import FinalTranscript, PartialTranscript


class VoicegateStreamingClient:
    """Real-time streaming transcription client.

    Example:
        >>> async def transcribe_microphone():
        ...     client = VoicegateStreamingClient("your_api_key")
        ...
        ...     async def audio_generator():
        ...         # Yield audio chunks from microphone
        ...         for chunk in get_audio_chunks():
        ...             yield chunk
        ...
        ...     async for result in client.stream(audio_generator()):
        ...         if isinstance(result, FinalTranscript):
        ...             print(f"Final: {result.text}")
        ...         else:
        ...             print(f"Partial: {result.text}")
    """

    DEFAULT_BASE_URL = "wss://voicegate.internal/speechtotext/v1"

    def __init__(
        self,
        api_key: str,
        base_url: Optional[str] = None,
    ):
        """Initialize the streaming client.

        Args:
            api_key: Your Voicegate API key
            base_url: WebSocket base URL
        """
        self.api_key = api_key
        base = base_url or self.DEFAULT_BASE_URL
        self.base_url = base.replace("https://", "wss://").replace("http://", "ws://")

    async def stream(
        self,
        audio_source: AsyncIterator[bytes],
        *,
        language: str = "en",
        content_type: str = "audio/x-raw;encoding=signed-integer;bits=16;rate=16000;channels=1",
        on_partial: Optional[Callable[[PartialTranscript], None]] = None,
        on_final: Optional[Callable[[FinalTranscript], None]] = None,
    ) -> AsyncIterator[PartialTranscript | FinalTranscript]:
        """Stream audio and receive real-time transcription.

        Args:
            audio_source: Async iterator yielding audio chunks
            language: ISO 639-1 language code
            content_type: Audio format specification
            on_partial: Callback for partial transcripts
            on_final: Callback for final transcripts

        Yields:
            PartialTranscript or FinalTranscript objects
        """
        url = (
            f"{self.base_url}/stream"
            f"?access_token={self.api_key}"
            f"&language={language}"
            f"&content_type={content_type}"
        )

        async with connect(url) as websocket:
            # Wait for connection confirmation
            message = await websocket.recv()
            data = json.loads(message)
            if data.get("type") == "error":
                raise StreamingError(data.get("message", "Connection failed"))

            # Create tasks for sending and receiving
            send_complete = asyncio.Event()

            async def send_audio():
                try:
                    async for chunk in audio_source:
                        await websocket.send(chunk)
                    # Send end-of-stream marker
                    await websocket.send(json.dumps({"type": "end"}))
                finally:
                    send_complete.set()

            # Start sending in background
            send_task = asyncio.create_task(send_audio())

            try:
                # Receive transcripts
                while True:
                    try:
                        message = await asyncio.wait_for(
                            websocket.recv(),
                            timeout=1.0,
                        )
                    except asyncio.TimeoutError:
                        if send_complete.is_set():
                            # Check for any remaining messages
                            try:
                                message = await asyncio.wait_for(
                                    websocket.recv(),
                                    timeout=0.5,
                                )
                            except (asyncio.TimeoutError, websockets.ConnectionClosed):
                                break
                        continue
                    except websockets.ConnectionClosed:
                        break

                    data = json.loads(message)
                    msg_type = data.get("type")

                    if msg_type == "partial":
                        transcript = PartialTranscript.from_dict(data)
                        if on_partial:
                            on_partial(transcript)
                        yield transcript

                    elif msg_type == "final":
                        transcript = FinalTranscript.from_dict(data)
                        if on_final:
                            on_final(transcript)
                        yield transcript

                    elif msg_type == "error":
                        raise StreamingError(data.get("message", "Unknown error"))

                    elif msg_type == "end":
                        break

            finally:
                send_task.cancel()
                try:
                    await send_task
                except asyncio.CancelledError:
                    pass

    async def stream_with_callbacks(
        self,
        audio_source: AsyncIterator[bytes],
        on_partial: Callable[[PartialTranscript], None],
        on_final: Callable[[FinalTranscript], None],
        *,
        language: str = "en",
        content_type: str = "audio/x-raw;encoding=signed-integer;bits=16;rate=16000;channels=1",
    ) -> None:
        """Stream audio with callbacks (does not yield).

        Args:
            audio_source: Async iterator yielding audio chunks
            on_partial: Callback for partial transcripts
            on_final: Callback for final transcripts
            language: ISO 639-1 language code
            content_type: Audio format specification
        """
        async for _ in self.stream(
            audio_source,
            language=language,
            content_type=content_type,
            on_partial=on_partial,
            on_final=on_final,
        ):
            pass


class AudioBuffer:
    """Helper class for buffering audio samples.

    Example:
        >>> buffer = AudioBuffer(sample_rate=16000, chunk_duration_ms=100)
        >>> buffer.append(audio_samples)
        >>> for chunk in buffer.get_chunks():
        ...     await websocket.send(chunk)
    """

    def __init__(
        self,
        sample_rate: int = 16000,
        chunk_duration_ms: int = 100,
        bytes_per_sample: int = 2,
    ):
        """Initialize audio buffer.

        Args:
            sample_rate: Audio sample rate in Hz
            chunk_duration_ms: Duration of each chunk in milliseconds
            bytes_per_sample: Bytes per audio sample (2 for 16-bit)
        """
        self.sample_rate = sample_rate
        self.bytes_per_sample = bytes_per_sample
        self.chunk_size = int(sample_rate * chunk_duration_ms / 1000) * bytes_per_sample
        self._buffer = bytearray()

    def append(self, data: bytes) -> None:
        """Append audio data to buffer."""
        self._buffer.extend(data)

    def get_chunks(self) -> list[bytes]:
        """Get complete chunks from buffer."""
        chunks = []
        while len(self._buffer) >= self.chunk_size:
            chunk = bytes(self._buffer[: self.chunk_size])
            del self._buffer[: self.chunk_size]
            chunks.append(chunk)
        return chunks

    def flush(self) -> Optional[bytes]:
        """Flush remaining data from buffer."""
        if self._buffer:
            data = bytes(self._buffer)
            self._buffer.clear()
            return data
        return None

    def clear(self) -> None:
        """Clear the buffer."""
        self._buffer.clear()
