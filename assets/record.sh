#!/usr/bin/env bash
# Records the images of both READMEs. Needs vhs, ffmpeg, and the FiraCode Nerd Font.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/recordings
mkdir -p "$out"
cargo build --release --locked

pids=()
for tape in comments lanes narrow; do
  vhs "assets/tapes/$tape.tape" >"$out/$tape.log" 2>&1 &
  pids+=($!)
done
for pid in "${pids[@]}"; do wait "$pid"; done

gif="split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle"
# The last picture of each part stays, so that there is time to read it.
ffmpeg -v error -y -i "$out/comments.mp4" -i "$out/lanes.mp4" -filter_complex \
  "[0:v]tpad=stop_mode=clone:stop_duration=1.8[x];[1:v]tpad=stop_mode=clone:stop_duration=2[y];[x][y]concat=n=2:v=1:a=0,fps=20,$gif" \
  assets/demo.gif
ffmpeg -v error -y -i "$out/narrow.mp4" -filter_complex "[0:v]fps=20,$gif" assets/narrow.gif
ls -l assets/*.gif
