"""Reproduce the eight stereo ambiences and the two-pulse alarm in Mimi.
Adapted from Mimi Classic 1.0.0 src/demo.js and src/alarm-sound.js (MPL-2.0).
"""
from array import array
from pathlib import Path
from math import exp, pi, sin, sqrt
import sys
import wave

RATE = 16000
DEST = Path(__file__).resolve().parents[1] / "demo"
NAMES = ['夜の雨音', '遠くの波音', '焚き火のそばで', '木々のざわめき',
         '深海のゆらぎ', '静かな小川', '夜更けの風', 'まどろみの音']


def save(name, pcm, channels):
    if sys.byteorder != 'little':
        pcm.byteswap()
    with wave.open(str(DEST / (name + '.wav')), "wb") as out:
        out.setparams((channels, 2, RATE, len(pcm)//channels, 'NONE', 'PCM'))
        out.writeframes(pcm.tobytes())


def render(i):
    seed = i + 47

    def rand():
        nonlocal seed
        seed = (seed * 16807) & 0xffffffff
        return seed / 2147483648 - 1

    n = RATE * (36 + i * 4)
    pcm = array('h', [0]) * (n * 2)
    f = [0.43, 0.07, 0.18, 0.12, 0.025, 0.28, 0.042, 0.01][i]
    gain = sqrt(f)
    for k in range(2):
        low = hit = e = 0
        for j in range(n):
            t = j / RATE
            r = rand()
            low += f * (r - low)
            if rand() > 0.9993:
                hit = rand()
            hit *= 0.992
            if j % 160 == 0:
                e = ((0.59 + 0.29 * sin(t * (0.64 + i * 0.07) + k * 0.6) + 0.12 * sin(t * 2.7 + i))
                     * (0.78 + 0.22 * sin(t * 0.39 + k)) * min(1, (n - j) / 4000, j / 3000))
            y = low * 0.16 / gain + hit * (r * 0.68 if i == 2 else sin(t * 3200) * 0.24 if i == 5 else 0)
            if i == 7:
                y += 0.12 * sin(t * 690) + 0.09 * sin(t * (1036 + k))
            pcm[j * 2 + k] = int(max(-1, min(1, e * y)) * 32000)
    save(NAMES[i], pcm, 2)


if __name__ == '__main__':
    DEST.mkdir(exist_ok=True)
    for i in range(8):
        render(i)
    pcm = array('h')
    for j in range(int(RATE * 2.1)):
        t = j / RATE
        if t >= 0.42:
            t -= 0.42
        envelope = max(0, min(1, t / 0.025, (0.38 - t) / 0.1)) * exp(-3 * t)
        pcm.append(int(32767 * 0.55 * envelope * sin(2 * pi * 660 * t)))
    save('alarm', pcm, 1)
