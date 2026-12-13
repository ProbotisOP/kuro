#!/bin/sh
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
LIB=${LIB:-/c/Users/satna/lemo-opuscar}
export LIB
[ -f "$LIB/core/render/video.mjs" ] || { echo "set LIB to the Lemo-Opuscar library folder"; exit 1; }

mkdir -p "$HERE/out"
cd "$LIB"
node core/render/events.mjs "$HERE" --out "$HERE/events.json"
"$LIB/.venv/bin/python" "$HERE/mix.py"
"$LIB/.venv/bin/python" core/render/srt.py "$HERE/out/cues.json" "$HERE/subtitles_en.srt"
node core/render/video.mjs "$HERE" --fps 24 --workers 2 --out "$HERE/out/video.mp4"
sh core/render/mux.sh "$HERE/out/video.mp4" "$HERE/out/mix.wav" "$HERE/kuro-trailer.mp4" 24 0
node core/render/still.mjs "$HERE" 34.0 --out "$HERE/out" --prefix poster_
cp "$HERE/out/poster_34.00.jpg" "$HERE/poster.jpg" 2>/dev/null || cp "$HERE/out/poster_34.jpg" "$HERE/poster.jpg" 2>/dev/null || true
