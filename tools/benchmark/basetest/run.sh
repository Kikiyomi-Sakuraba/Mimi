#!/bin/sh
set -eu
cd "$(dirname "$0")"
export TMPDIR=$PWD/tmp XDG_CONFIG_HOME=$PWD/config XDG_CACHE_HOME=$PWD/cache HOME=$PWD/home
export DISPLAY=${DISPLAY:-:103} SINK_LOG=$PWD/old.log
export ALSA_CONFIG_PATH=${ALSA_CONFIG_PATH:-$PWD/../sink/alsa.conf}
mkdir -p "$TMPDIR" "$HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
exec python3 bench.py "$@"
