"""Voicegate SDK error types."""

from typing import Optional


class VoicegateError(Exception):
    """Base exception for Voicegate SDK errors."""

    def __init__(self, message: str, status_code: Optional[int] = None):
        super().__init__(message)
        self.message = message
        self.status_code = status_code


class AuthenticationError(VoicegateError):
    """Raised when authentication fails (invalid or missing API key)."""

    def __init__(self, message: str = "Invalid or missing API key"):
        super().__init__(message, status_code=401)


class NotFoundError(VoicegateError):
    """Raised when a requested resource is not found."""

    def __init__(self, message: str = "Resource not found"):
        super().__init__(message, status_code=404)


class RateLimitError(VoicegateError):
    """Raised when rate limit is exceeded."""

    def __init__(
        self,
        message: str = "Rate limit exceeded",
        retry_after: Optional[int] = None,
    ):
        super().__init__(message, status_code=429)
        self.retry_after = retry_after


class ValidationError(VoicegateError):
    """Raised when request validation fails."""

    def __init__(self, message: str, field: Optional[str] = None):
        super().__init__(message, status_code=400)
        self.field = field


class JobFailedError(VoicegateError):
    """Raised when a transcription job fails."""

    def __init__(self, message: str, job_id: str, detail: Optional[str] = None):
        super().__init__(message)
        self.job_id = job_id
        self.detail = detail


class ConnectionError(VoicegateError):
    """Raised when connection to the API fails."""

    def __init__(self, message: str = "Failed to connect to Voicegate API"):
        super().__init__(message)


class StreamingError(VoicegateError):
    """Raised when streaming transcription encounters an error."""

    def __init__(self, message: str):
        super().__init__(message)
