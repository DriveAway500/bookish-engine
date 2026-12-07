class MosaicStressError(Exception):
    """Base exception for expected CLI failures."""


class GenerationError(MosaicStressError):
    """Raised when a project cannot be generated safely."""


class InspectionError(MosaicStressError):
    """Raised when a project cannot be inspected."""
