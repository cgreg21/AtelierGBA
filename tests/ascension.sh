#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export GDK_BACKEND=x11 GSK_RENDERER=cairo ATELIER_TEST=1
target/debug/atelier-gba --project ascension &
pid=$!
sleep 2
mkdir -p docs/apercus
import -window root docs/apercus/apercu-ascension.png
wait "$pid"
magick docs/apercus/apercu-ascension.png -resize 800 /tmp/atelier-ascension.png
