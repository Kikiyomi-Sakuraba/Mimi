set -eu
dir=${MIMI_FIXTURES:-/tmp/mimi-fixtures}
mkdir -p "$dir"
ffmpeg -loglevel error -y -f lavfi -i 'color=c=blue:s=320x180:r=12:d=12' -f lavfi -i 'sine=f=440:r=48000:d=12' -c:v libx264 -preset ultrafast -c:a aac -movflags +faststart "$dir/動画.mp4"
for ext in mov mkv m4v; do ffmpeg -loglevel error -y -i "$dir/動画.mp4" -c copy "$dir/動画.$ext"; done
ffmpeg -loglevel error -y -i "$dir/動画.mp4" -an -c copy "$dir/noaudio.mp4"
ffmpeg -loglevel error -y -i "$dir/動画.mp4" -c:v libvpx -deadline realtime -c:a libopus "$dir/動画.webm"
