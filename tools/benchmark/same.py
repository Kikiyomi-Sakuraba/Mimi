"""3 panes, same 90 s file, queued and playing, 10 samples per condition."""
import ast
import json
import statistics
import subprocess
import sys
import time
from pathlib import Path
from native import sample, fixture, ROOT, env


def track(binary, play):
    tag = 'native-030-same-' + ('play' if play else 'queued')
    cmd = [binary, '--diagnostics'] + (['--play'] if play else []) + [fixture / '1.flac']*3
    output = ROOT / 'results'
    (output / (tag + '.log')).write_text('')
    process = subprocess.Popen(cmd, env=dict(env, SINK_LOG=str(output / (tag + '.log'))),
                               stdout=subprocess.PIPE, text=True)
    start = time.monotonic()
    result = []
    try:
        for line in process.stdout:
            now = time.monotonic() - start
            if now > 40:
                raise RuntimeError('Analysis or playback did not finish starting')
            if 'peaks [4096, 4096, 4096]' not in line or now < 3:
                continue
            positions = ast.literal_eval(line.split(' peaks')[0].split('positions ')[1])
            if play and min(positions) < 3:
                continue
            assert play or max(positions) == 0, line
            result.append(dict(time=now, positions=positions, **sample(process.pid)))
            if len(result) == 10:
                break
        assert len(result) == 10
        if play:
            assert all(7 < b-a < 11 for a,b in zip(result[0]['positions'],result[-1]['positions']))
        print(tag, {k: statistics.median(v[k] for v in result) / 1024 for k in ('private', 'pss', 'rss')}, flush=True)
        (output / (tag+'.json')).write_text(json.dumps(result, indent=2)+'\n')
    finally:
        if process.poll() is None:
            process.terminate()
        process.wait()


if __name__ == '__main__':
    for play in (False, True):
        track(sys.argv[1], play)
