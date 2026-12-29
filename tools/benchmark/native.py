"""Measure a release binary on Linux/X11 with the baseline FLAC fixtures."""
import ast
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parent
fixture = Path(os.environ.get('MIMI_FIXTURES', ROOT / 'basetest'))
sink = ROOT / 'results' / 'native-sink.log'
env = dict(os.environ, SINK_LOG=str(sink))
env.setdefault('ALSA_CONFIG_PATH', str(ROOT / 'sink' / 'alsa.conf'))

def sample(pid):
    data = Path(f'/proc/{pid}/smaps_rollup').read_text().splitlines()
    s = {l.split(':')[0]: int(l.split()[1]) for l in data[1:] if ':' in l}
    return dict(private=s['Private_Clean'] + s['Private_Dirty'], rss=s['Rss'], pss=s['Pss'])

def run(binary, play):
    label = 'native-playback' if play else 'native-idle'
    args = [binary, '--diagnostics']
    if play:
        args.extend(['--play', *(fixture / f'{i}.flac' for i in range(1, 4))])
    p = subprocess.Popen(args, env=env, stdout=subprocess.PIPE, text=True)
    try:
        start = time.monotonic()
        for line in p.stdout:
            print(label, line.strip(), flush=True)
            position = ast.literal_eval(line.split(' peaks')[0].split('positions ')[1])
            if time.monotonic() - start > 20:
                raise RuntimeError("No playback")
            if play:
                if min(position) >= 3 and 'peaks [4096, 4096, 4096]' in line:
                    break
            elif time.monotonic() - start >= 3:
                break
        else:
            raise RuntimeError("The program exited before the requested state was reached")
        t = time.monotonic()
        readings = []
        for i in range(10):
            time.sleep(max(0, t + i - time.monotonic()))
            readings.append(dict(time=time.monotonic()-t, **sample(p.pid)))
        if play:
            for _ in range(10):
                line = p.stdout.readline()
                print(label, line.strip(), flush=True)
            end = ast.literal_eval(line.split(' peaks')[0].split('positions ')[1])
            assert all(8 < b-a < 12 for a,b in zip(position,end)), (position,end)
        summary = {k: statistics.median(r[k] for r in readings) / 1024 for k in ('private','rss','pss')}
        print(label, 'median MiB', summary, flush=True)
        (ROOT / 'results' / (label+'.json')).write_text(json.dumps(readings, indent=2)+'\n')
    finally:
        if p.poll() is None:
            p.terminate()
        p.wait()

if __name__ == '__main__':
    run(sys.argv[1], False)
    run(sys.argv[1], True)
