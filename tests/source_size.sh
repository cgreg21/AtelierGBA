#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
find src plugin/src exemples/plugins tests packaging -type f \
    \( -name '*.rs' -o -name '*.hpp' -o -name '*.css' -o -name '*.py' -o -name '*.sh' \) -print0 |
    xargs -0 awk 'FNR == 401 { print FILENAME " dépasse 400 lignes"; failed=1 } END { exit failed }'
