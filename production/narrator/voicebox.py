"""Abre o servidor do Voicebox e o encerra quando o Vortex termina, mesmo à força.

O Voicebox 0.7.3 tem um vigia próprio, mas ele não chega a iniciar neste modo. Sem
isto, um Vortex derrubado deixaria uns 5 GB de memória ocupados.

Uso: voicebox.py <processo do Vortex> <opções do servidor>
"""

import os
import runpy
import sys
import threading
import time


def wait_windows(parent):
    import ctypes
    from ctypes import wintypes

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    synchronize, forever = 0x00100000, 0xFFFFFFFF
    handle = kernel.OpenProcess(synchronize, False, parent)
    if handle:
        kernel.WaitForSingleObject(handle, forever)


def wait_unix(parent):
    # Quando o Vortex termina, o sistema dá outro pai a este processo.
    while os.getppid() == parent:
        time.sleep(1)


def watch(parent):
    (wait_windows if sys.platform == "win32" else wait_unix)(parent)
    os._exit(0)


if __name__ == "__main__":
    threading.Thread(target=watch, args=(int(sys.argv[1]),), daemon=True).start()
    sys.path.insert(0, os.getcwd())
    sys.argv = ["backend.server", *sys.argv[2:]]
    runpy.run_module("backend.server", run_name="__main__", alter_sys=True)
