"""Load a sparse hour of PCM into all three panes. Test loading, not an hour of listening."""
from pathlib import Path
import subprocess, time, os, sys, tempfile, struct, ast
from native import sample, env, ROOT
with tempfile.TemporaryDirectory(dir=ROOT) as d:
    wav = Path(d) / "hour.wav"
    size = 48000 * 3600 * 4
    with wav.open("wb") as f:
        f.write(struct.pack("<4sI4s4sIHHIIHH4sI", b'RIFF', size+36, b'WAVE', b'fmt ', 16,
                            1, 2, 48000, 192000, 4, 16, b'data', size))
        f.write(struct.pack("<hh", 1000, -1000))
        f.seek(size+40)
        f.write(struct.pack("<hh", 1000, -1000))
    p = subprocess.Popen([sys.argv[1], "--play", "--diagnostics", *([wav]*3)], stdout=subprocess.PIPE,
                         text=True, env=dict(env,SINK_LOG=''))
    try:
        start = time.monotonic()
        observations = []
        while p.poll() is None and time.monotonic() - start < 60:
            line = p.stdout.readline().strip()
            if not line:
                raise RuntimeError("The program exited")
            readings = sample(p.pid)
            observations.append(readings['private'])
            print(line, readings['private'], 'KiB private', flush=True)
            if 'peaks [4096, 4096, 4096]' in line and min(ast.literal_eval(line.split(' peaks')[0][10:]))>4:
                print('Max sampled private memory', max(observations)/1024, 'MiB')
                break
        else:
            raise RuntimeError("Waveform or playback failed")
    finally:
        if p.poll() is None:
            p.terminate()
        p.wait()
