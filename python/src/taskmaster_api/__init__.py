"""Client for a Taskmaster daemon running on this machine."""

from .client import DEFAULT_BASE_URL, PROVIDER_INFO, PROVIDERS, VERSION, Taskmaster, TaskmasterError

__all__ = ["DEFAULT_BASE_URL", "PROVIDER_INFO", "PROVIDERS", "VERSION", "Taskmaster", "TaskmasterError"]
__version__ = VERSION
