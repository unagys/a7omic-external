"""Read-only Windows process and gameplay input access."""

import ctypes as ct
from ctypes import wintypes as wt
import math
import struct

__kernel = ct.WinDLL("kernel32", use_last_error=True)
__user = ct.WinDLL("user32", use_last_error=True)


def bind(dll, name, result, *args):
    fn = getattr(dll, name)
    fn.restype = result
    fn.argtypes = args
    return fn


__open = bind(__kernel, "OpenProcess", wt.HANDLE, wt.DWORD, wt.BOOL, wt.DWORD)
__close = bind(__kernel, "CloseHandle", wt.BOOL, wt.HANDLE)
__read = bind(__kernel, "ReadProcessMemory", wt.BOOL, wt.HANDLE, ct.c_void_p,
              ct.c_void_p, ct.c_size_t, ct.POINTER(ct.c_size_t))
__times = bind(__kernel, "GetProcessTimes", wt.BOOL, wt.HANDLE,
               *([ct.POINTER(wt.FILETIME)] * 4))
__image = bind(__kernel, "QueryFullProcessImageNameW", wt.BOOL, wt.HANDLE,
               wt.DWORD, wt.LPWSTR, ct.POINTER(wt.DWORD))
__exit = bind(__kernel, "GetExitCodeProcess", wt.BOOL, wt.HANDLE, ct.POINTER(wt.DWORD))
__snapshot = bind(__kernel, "CreateToolhelp32Snapshot", wt.HANDLE, wt.DWORD, wt.DWORD)
__foreground = bind(__user, "GetForegroundWindow", wt.HWND)
__window_pid = bind(__user, "GetWindowThreadProcessId", wt.DWORD, wt.HWND, ct.POINTER(wt.DWORD))
__key = bind(__user, "GetAsyncKeyState", ct.c_short, ct.c_int)
__cursor = bind(__user, "GetCursorPos", wt.BOOL, ct.POINTER(wt.POINT))
__client = bind(__user, "ScreenToClient", wt.BOOL, wt.HWND, ct.POINTER(wt.POINT))


class Module(ct.Structure):
    _fields_ = [("size", wt.DWORD), ("module_id", wt.DWORD), ("pid", wt.DWORD),
                ("global_count", wt.DWORD), ("process_count", wt.DWORD),
                ("base", ct.c_void_p), ("base_size", wt.DWORD), ("module", wt.HMODULE),
                ("name", wt.WCHAR * 256), ("path", wt.WCHAR * 260)]


__module_first = bind(__kernel, "Module32FirstW", wt.BOOL, wt.HANDLE, ct.POINTER(Module))
__module_next = bind(__kernel, "Module32NextW", wt.BOOL, wt.HANDLE, ct.POINTER(Module))
__keys = {1: "mouse1", 2: "mouse2", 32: "space", 16: "shift", 49: "1", 50: "2",
          51: "3", 52: "4", 65: "a", 68: "d", 69: "e", 70: "f", 81: "q",
          82: "r", 83: "s", 87: "w"}


def foreground(pid):
    window = __foreground()
    owner = wt.DWORD()
    __window_pid(window, ct.byref(owner))
    return window if owner.value == pid else None


def input_state(window):
    keys = [name for code, name in __keys.items() if __key(code) & 0x8000]
    point = wt.POINT()
    cursor = None
    if __cursor(ct.byref(point)) and __client(window, ct.byref(point)):
        cursor = [point.x, point.y]
    return keys, cursor


class Process:
    def __init__(self, pid, creation):
        self.pid = pid
        self.reads = 0
        self.failures = 0
        self.handle = globals()["__open"](0x1010, False, pid)
        if not self.handle:
            raise ct.WinError(ct.get_last_error())
        try:
            times = [wt.FILETIME() for _ in range(4)]
            if not globals()["__times"](self.handle, *(ct.byref(t) for t in times)):
                raise ct.WinError(ct.get_last_error())
            self.creation = (times[0].dwHighDateTime << 32) | times[0].dwLowDateTime
            if self.creation != creation:
                raise RuntimeError("Target process creation time changed")
            path, size = ct.create_unicode_buffer(32768), wt.DWORD(32768)
            if not globals()["__image"](self.handle, 0, path, ct.byref(size)):
                raise ct.WinError(ct.get_last_error())
            self.path = path.value
            self.base = self.module_base()
        except BaseException:
            self.close()
            raise

    def module_base(self):
        snapshot = globals()["__snapshot"](0x18, self.pid)
        if snapshot == ct.c_void_p(-1).value:
            raise ct.WinError(ct.get_last_error())
        try:
            item = Module()
            item.size = ct.sizeof(item)
            present = globals()["__module_first"](snapshot, ct.byref(item))
            while present:
                if item.name.lower() == "robloxplayerbeta.exe":
                    self.module_size = item.base_size
                    return item.base
                present = globals()["__module_next"](snapshot, ct.byref(item))
            raise RuntimeError("Roblox main module not found")
        finally:
            globals()["__close"](snapshot)

    def alive(self):
        code = wt.DWORD()
        return bool(globals()["__exit"](self.handle, ct.byref(code))) and code.value == 259

    def read(self, address, size):
        if not isinstance(address, int) or not 0x1000 <= address < 0x800000000000 or not 0 < size <= 1048576:
            return None
        buffer = ct.create_string_buffer(size)
        count = ct.c_size_t()
        self.reads += 1
        if not globals()["__read"](self.handle, address, buffer, size, ct.byref(count)) or count.value != size:
            self.failures += 1
            return None
        return buffer.raw

    def number(self, address, fmt="Q"):
        data = self.read(address, struct.calcsize(fmt))
        if data is None:
            return None
        value = struct.unpack("<" + fmt, data)[0]
        return value if not isinstance(value, float) or math.isfinite(value) else None

    def ptr(self, address):
        return self.number(address) or 0

    def string(self, address):
        data = self.read(address, 24)
        if data is None:
            return None
        length = struct.unpack_from("<Q", data, 16)[0]
        if length > 255:
            return None
        content = self.read(struct.unpack_from("<Q", data)[0], length) if length >= 16 else data[:length]
        try:
            return content.decode("utf-8") if content is not None else None
        except UnicodeDecodeError:
            return None

    def floats(self, address, count=3):
        data = self.read(address, count * 4)
        if data is None:
            return None
        values = struct.unpack("<" + "f" * count, data)
        return [round(v, 6) for v in values] if all(math.isfinite(v) for v in values) else None

    def close(self):
        if self.handle:
            globals()["__close"](self.handle)
            self.handle = None
