#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export GDK_BACKEND=x11 GSK_RENDERER=cairo ATELIER_TEST=1
target/debug/atelier-gba --project luciole &
pid=$!
sleep 4
mkdir -p docs/apercus
import -window root docs/apercus/apercu-dock.png
wait "$pid"
magick docs/apercus/apercu-dock.png -resize 960 /tmp/atelier-dock.png
