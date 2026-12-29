# Electron Mimi memory baseline

This Linux test uses the public source of Mimi 1.0.0 at Git commit `789c643ca33cd1134aeadfa8468620ec33a45975`, a separate profile and a 1× virtual X11 display. It does not measure a Windows build.

## Reproduce on Linux x86-64

Use Node.js 24, Python 3, procps, Xvfb, FFmpeg and the standard runtime libraries required by Electron 45.8.2. Choose any empty working directory. Place the harness files together in a directory named basetest. In a sibling directory named baseline, check out the public repository. Set up an ALSA default PCM device consuming 48 kHz stereo audio in real time, using the same setup for both programs. The sibling file sink/alsa.conf must refer to the absolute location of sink/drain.py on this system. The harness defaults to that ALSA configuration, or accepts ALSA_CONFIG_PATH.

```sh
git clone https://github.com/Kikiyomi-Sakuraba/Mimi.git baseline
(cd baseline && git checkout --detach 789c643ca33cd1134aeadfa8468620ec33a45975 && npm ci && npm run build)
cd basetest
sh fixtures.sh
curl -fsSL -o electron.zip https://github.com/electron/electron/releases/download/v45.8.2/electron-v45.8.2-linux-x64.zip
echo 'fac4e412c83c71d4fe78c098aba46486db84e76e7511bce28dfe914ee2c737a3  electron.zip' | sha256sum -c -
unzip -q electron.zip -d linux
Xvfb :103 -screen 0 1600x1000x24 -nolisten tcp -noreset &
xpid=$!
sleep 1
DISPLAY=:103 sh run.sh
kill "$xpid"
```

The checksum came from the official electron@45.8.2 npm package. The supplied program starts electron directly with X11, GPU acceleration disabled and ALSA default output. As in the upstream native test, it drives the real controls and substitutes the result of the file picker. It restores a temporary three-pane empty session, so the built-in demo WAVs are never generated. The session is independent of previous runs. No source edits or forced garbage collection are used.

## Sampling

- After the 1236 × 720 client is visible with three empty queues, wait 3 seconds. Read 10 snapshots at one-second intervals.
- Add distinct tracks to each pane. All three are synthetic 90-second stereo 16-bit FLACs at 44,100 Hz with independent seeded pink noise. The test waits for all three waveforms to finish before starting group playback.
- After each track reaches 3 seconds, read another 10 snapshots at the same intervals. Check that all three playheads advanced during the sample period and that the external PCM log contains nonzero samples.
- For each snapshot, enumerate the main Electron PID and all descendant Electron processes using parent PIDs. Exclude Xvfb, the Python observer and the external ALSA sink. Read /proc/PID/smaps_rollup for each. Sum Private_Clean + Private_Dirty across processes per snapshot and take the median of the 10 totals. The files idle.json and playback.json store counters in KiB. Divide by 1024 for MiB. PSS (shared pages charged proportionally) is also recorded. Avoid comparing summed RSS, which repeatedly counts shared pages.
- A visible software-rendered virtual screen, Linux drivers, background services, cache warm-up, and the small test script running in the Electron main process can all affect the result. This is a short steady-playback test, not a peak-memory or long-duration leak test.
