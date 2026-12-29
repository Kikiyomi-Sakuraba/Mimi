"""Consume 48 kHz stereo signed 16-bit PCM in real time; optional stats file."""
import os
import time
from array import array

stats = os.environ.get("SINK_LOG")
total = 0
peak = 0
start = deadline = time.monotonic()
while data := os.read(0, 1920):
    total += len(data)
    if stats:
        peak = max(peak, max(map(abs, array('h', data))))
    now = time.monotonic()
    deadline = max(deadline, now - 0.04) + len(data) / 192000
    if deadline > now:
        time.sleep(deadline - now)
    if stats and total % 192000 < len(data):
        with open(stats, 'a') as log:
            print(f'{os.getpid()} {time.monotonic()-start:.3f}s wall, {total / 192000:.3f}s audio, peak {peak}', file=log)
        peak = 0
