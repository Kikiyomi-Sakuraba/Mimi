#!/bin/sh
set -eu
cd "$(dirname "$0")"
for n in 1 2 3; do
    ffmpeg -loglevel error -y -f lavfi -i "anoisesrc=d=90:c=pink:r=44100:a=0.03:s=$n" -f lavfi -i "anoisesrc=d=90:c=pink:r=44100:a=0.03:s=$((n+3))" -filter_complex "[0:a][1:a]join=inputs=2:channel_layout=stereo[a]" -map "[a]" -sample_fmt s16 -c:a flac "$n.flac"
done
