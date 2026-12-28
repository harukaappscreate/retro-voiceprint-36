#!/bin/bash
# Builds docs/index.html from web/src. Needs node; downloads three.js and esbuild into a temporary folder.
set -e; cd "$(dirname "$0")/src"; T=${BUILD_DIR:-$(mktemp -d)}; [ -d "$T/node_modules/three" ] || (cd "$T" && npm init -y > /dev/null && npm i three@0.186.1 esbuild@0.28.2 > /dev/null)
cp build.mjs "$T/build_page.mjs"; NODE_PATH="$T/node_modules" SRC="$PWD" node "$T/build_page.mjs"
