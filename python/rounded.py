"""Python bindings for Rounded, through ctypes.

Loads the shared library built by `cargo build --release` and exposes the
correctly rounded binary32 functions. Arguments are converted to binary32
(rounding to nearest, as C does for a float parameter); results are binary32
values returned as Python floats, so they are exact.

    import rounded
    rounded.expf(1.5)             # to nearest
    rounded.logf(10.0, "ru")      # rounded upward

The library is looked up in the ROUNDED_LIB environment variable, then in
target/release next to this repository.
"""

import ctypes
import os
import struct
import sys
from pathlib import Path

__all__ = ["expf", "exp2f", "logf", "log2f", "bits", "MODES"]

# Rounding directions: to nearest, downward, upward, toward zero.
MODES = {"rn": 0, "rd": 1, "ru": 2, "rz": 3}


def _find_library():
    env = os.environ.get("ROUNDED_LIB")
    if env:
        return env
    name = {"darwin": "librounded.dylib", "win32": "rounded.dll"}.get(sys.platform, "librounded.so")
    path = Path(__file__).resolve().parent.parent / "target" / "release" / name
    if not path.exists():
        raise OSError(f"{path} not found: run `cargo build --release` or set ROUNDED_LIB")
    return str(path)


_lib = ctypes.CDLL(_find_library())


def _bind(name):
    fn = getattr(_lib, f"rounded_{name}_mode")
    fn.argtypes = [ctypes.c_float, ctypes.c_int]
    fn.restype = ctypes.c_float

    def call(x, mode="rn"):
        if isinstance(mode, str):
            try:
                mode = MODES[mode]
            except KeyError:
                raise ValueError(f"unknown rounding mode {mode!r}; use one of {sorted(MODES)}") from None
        return fn(x, mode)

    call.__name__ = name
    call.__doc__ = f"Correctly rounded {name}(x) in the given mode ('rn', 'rd', 'ru', 'rz')."
    return call


expf = _bind("expf")
exp2f = _bind("exp2f")
logf = _bind("logf")
log2f = _bind("log2f")


def bits(x):
    """The binary32 bit pattern of x, as an integer."""
    return struct.unpack("<I", struct.pack("<f", x))[0]
