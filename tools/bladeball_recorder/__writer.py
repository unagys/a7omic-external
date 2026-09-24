"""Bounded, compressed recording with independently recoverable gzip members."""

import gzip
import json
import os
from pathlib import Path
import queue
import threading
import time


def save_json(path, value):
    path = Path(path)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=2, allow_nan=False), encoding="utf-8")
    os.replace(temporary, path)


class Writer:
    def __init__(self, directory, rotate_seconds=300, rotate_bytes=64 * 1024 * 1024):
        self.directory = Path(directory)
        self.rotate_seconds = rotate_seconds
        self.rotate_bytes = rotate_bytes
        self.queue = queue.Queue(2048)
        self.dropped = 0
        self.written = 0
        self.bytes = 0
        self.chunks = 0
        self.error = None
        self.thread = threading.Thread(target=self.run, name="record-writer", daemon=True)
        self.thread.start()

    def put(self, record):
        if self.error:
            raise RuntimeError(self.error)
        try:
            self.queue.put_nowait(record)
        except queue.Full:
            self.dropped += 1

    def run(self):
        stream = None
        member = None
        try:
            opened = flushed = 0.0
            while True:
                record = self.queue.get()
                if record is None:
                    break
                now = time.monotonic()
                if stream is None or now - opened >= self.rotate_seconds or stream.tell() >= self.rotate_bytes:
                    if member:
                        member.close()
                        stream.flush()
                        os.fsync(stream.fileno())
                        stream.close()
                    self.chunks += 1
                    stream = (self.directory / f"telemetry_{self.chunks:05d}.jsonl.gz").open("xb")
                    member = gzip.GzipFile(fileobj=stream, mode="wb", compresslevel=1, mtime=0)
                    opened = flushed = now
                data = (json.dumps(record, separators=(",", ":"), allow_nan=False) + "\n").encode()
                member.write(data)
                self.written += 1
                if now - flushed >= 1.0:
                    before = stream.tell()
                    member.close()
                    stream.flush()
                    os.fsync(stream.fileno())
                    self.bytes += stream.tell() - before
                    member = gzip.GzipFile(fileobj=stream, mode="wb", compresslevel=1, mtime=0)
                    flushed = now
                # file sizes are refreshed by the status writer without scanning records.
            if member:
                member.close()
            if stream:
                stream.flush()
                os.fsync(stream.fileno())
        except BaseException as error:
            self.error = f"{type(error).__name__}: {error}"
        finally:
            if stream:
                stream.close()

    def close(self):
        while self.thread.is_alive():
            try:
                self.queue.put(None, timeout=0.2)
                break
            except queue.Full:
                continue
        self.thread.join(timeout=15)
        if self.thread.is_alive():
            raise RuntimeError("Writer did not drain within 15 seconds")
        if self.error:
            raise RuntimeError(self.error)
