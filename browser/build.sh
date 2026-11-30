#!/bin/sh
# Packs the extension: asena-chromium.zip (Chrome, Edge, Brave, Opera...) and asena-firefox.zip (Firefox).
set -e
cd "$(dirname "$0")/extension"
rm -rf ../dist && mkdir -p ../dist /tmp/asena-ext
for t in chromium firefox; do
  rm -rf /tmp/asena-ext/$t && mkdir -p /tmp/asena-ext/$t
  cp -r icons link.js background.js popup.html popup.css popup.js /tmp/asena-ext/$t/
  if [ "$t" = firefox ]; then cp manifest.firefox.json /tmp/asena-ext/$t/manifest.json; else cp manifest.json /tmp/asena-ext/$t/manifest.json; fi
  (cd /tmp/asena-ext/$t && zip -qr "$OLDPWD/../dist/asena-$t.zip" .)
done
ls -la ../dist
