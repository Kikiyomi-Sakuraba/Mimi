mkdir -p /tmp/mimi-fixtures
ffmpeg -v error -y -f lavfi -i "aevalsrc=0.10*sin(2*PI*440*t)*(1+sin(3*t))|0.12*sin(2*PI*1000*t)*(1+cos(4*t)):s=48000:d=12" /tmp/mimi-fixtures/一章.flac
ffmpeg -v error -y -i /tmp/mimi-fixtures/一章.flac /tmp/mimi-fixtures/二章.mp3
ffmpeg -v error -y -f lavfi -i "sine=frequency=550:duration=1.2" /tmp/mimi-fixtures/短.wav
ffmpeg -v error -y -f lavfi -i "sine=frequency=550:duration=3600" -ac 2 /tmp/mimi-fixtures/長.flac
