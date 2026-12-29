"""Shared socket convention for native and legacy Python clients."""
import os
from pathlib import Path


def socket_path():
    custom = os.environ.get("ROSTRO_SOCKET")
    if custom is not None:
        return custom
    root = os.environ.get("XDG_RUNTIME_DIR")
    if root is None:
        root = str(Path.home() / ".cache")
    return str(Path(root) / "rostro" / "rostro.sock")
