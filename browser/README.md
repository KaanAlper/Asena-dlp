# Asena in the browser

Both send the page you are on to the Asena app through `asena://download?url=<link>`, which the app registers. Asena then opens its download sheet with that link filled in.

On YouTube they know what the page is:

| Page | What is sent |
|---|---|
| a video (`/watch?v=`, `youtu.be`, `/shorts/`) | that video |
| a playlist (`/playlist?list=`) | the playlist; Asena then opens its playlist selection page |
| a video opened inside a playlist | you choose: this video, or the whole playlist |

YouTube's own mixes (`list=RD…`), Watch later and Liked videos are not treated as playlists.

## Extension (Chrome, Edge, Brave, Opera, Firefox)

`./build.sh` writes `dist/asena-chromium.zip` and `dist/asena-firefox.zip`.

- Chromium based: `chrome://extensions` → Developer mode → Load unpacked → pick the unzipped `asena-chromium` folder.
- Firefox: `about:debugging` → This Firefox → Load Temporary Add-on → pick `manifest.json` of the unzipped `asena-firefox` folder.

Click the toolbar button for the popup (it shows what will be sent), or right click a link, video or page → **Send to Asena**. Firefox for Android has no context menus; the toolbar button works there.

## Userscript (Tampermonkey, Violentmonkey)

Install `userscript/asena.user.js`. It adds a **Send to Asena** button on video sites and three entries in the script manager's menu. It works in any browser that runs userscripts on the phone.

## Needs

Asena installed on the device the browser runs on. Chrome for Android has no extensions, so there use Firefox (extension or userscript), Kiwi (userscript) or the browser's Share sheet, which Asena also accepts.
