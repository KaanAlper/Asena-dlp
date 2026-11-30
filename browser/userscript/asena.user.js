// ==UserScript==
// @name         Send to Asena
// @namespace    https://github.com/KaanAlper/Asena-dlp
// @version      0.1.0
// @description  A button on video pages that sends the video, or the playlist, to the Asena app (Android).
// @match        *://*.youtube.com/*
// @match        *://youtu.be/*
// @match        *://*.vimeo.com/*
// @match        *://*.dailymotion.com/*
// @match        *://*.twitch.tv/*
// @match        *://*.tiktok.com/*
// @match        *://*.instagram.com/*
// @match        *://*.facebook.com/*
// @match        *://x.com/*
// @match        *://twitter.com/*
// @match        *://*.reddit.com/*
// @match        *://*.soundcloud.com/*
// @match        *://*.bilibili.com/*
// @grant        GM_registerMenuCommand
// @grant        GM_setClipboard
// @run-at       document-idle
// ==/UserScript==

(function () {
  "use strict";

  // ---- what is this page? (the same logic as the browser extension) ----
  const YT_HOSTS = /^(www\.|m\.|music\.)?youtube\.com$/;

  function parseYouTube(raw) {
    let u;
    try { u = new URL(raw); } catch { return null; }
    let video = null;
    let list = u.searchParams.get("list");
    if (u.hostname === "youtu.be") {
      video = u.pathname.slice(1).split("/")[0] || null;
    } else if (YT_HOSTS.test(u.hostname)) {
      if (u.pathname === "/watch") video = u.searchParams.get("v");
      else if (u.pathname.startsWith("/shorts/") || u.pathname.startsWith("/live/")) video = u.pathname.split("/")[2] || null;
    } else {
      return null;
    }
    if (list && (list.startsWith("RD") || list === "WL" || list === "LL")) list = null;
    return {
      video: video ? "https://www.youtube.com/watch?v=" + video : null,
      playlist: list ? "https://www.youtube.com/playlist?list=" + list : null,
    };
  }

  function classify(raw) {
    const yt = parseYouTube(raw);
    if (yt && yt.video && yt.playlist) return { kind: "both", ...yt, url: yt.video };
    if (yt && yt.video) return { kind: "video", ...yt, url: yt.video };
    if (yt && yt.playlist) return { kind: "playlist", ...yt, url: yt.playlist };
    return { kind: "page", video: null, playlist: null, url: raw };
  }

  function send(url) {
    const a = document.createElement("a");
    a.href = "asena://download?url=" + encodeURIComponent(url);
    a.style.display = "none";
    document.body.appendChild(a);
    a.click();
    a.remove();
  }

  // ---- menu entries of Tampermonkey and Violentmonkey ----
  if (typeof GM_registerMenuCommand === "function") {
    GM_registerMenuCommand("Send this page to Asena", () => send(classify(location.href).url));
    GM_registerMenuCommand("Send the playlist to Asena", () => {
      const c = classify(location.href);
      if (c.playlist) send(c.playlist);
    });
    GM_registerMenuCommand("Copy the link", () => {
      if (typeof GM_setClipboard === "function") GM_setClipboard(classify(location.href).url);
    });
  }

  // ---- the button ----
  const root = document.createElement("div");
  root.id = "asena-send";
  root.style.cssText = "position:fixed;right:14px;bottom:84px;z-index:2147483647;font:14px system-ui,sans-serif;display:none;";
  const shadow = root.attachShadow({ mode: "open" });
  shadow.innerHTML = `
    <style>
      button { height: 40px; padding: 0 18px; border: 0; border-radius: 20px; background: #c6c6c6; color: #1a1a1a;
               font: 500 14px system-ui, sans-serif; cursor: pointer; box-shadow: none; }
      .menu { display: none; margin-bottom: 8px; background: #2f3033; border-radius: 12px; overflow: hidden; }
      .menu button { display: block; width: 100%; height: 44px; border-radius: 0; background: transparent; color: #e8e8ea; text-align: left; }
      .menu button:hover { background: #3a3b40; }
      .open .menu { display: block; }
    </style>
    <div class="wrap">
      <div class="menu">
        <button data-which="video">This video</button>
        <button data-which="playlist">The whole playlist</button>
      </div>
      <button class="main">Send to Asena</button>
    </div>`;
  const wrap = shadow.querySelector(".wrap");
  let current = classify(location.href);

  function refresh() {
    current = classify(location.href);
    // on YouTube show the button on videos and playlists only; elsewhere on every matched page
    const onYt = !!parseYouTube(location.href);
    root.style.display = onYt && current.kind === "page" ? "none" : "block";
    wrap.classList.remove("open");
  }

  shadow.querySelector(".main").addEventListener("click", () => {
    if (current.kind === "both") wrap.classList.toggle("open");
    else send(current.url);
  });
  shadow.querySelectorAll(".menu button").forEach((b) =>
    b.addEventListener("click", () => {
      send(b.dataset.which === "playlist" ? current.playlist : current.video);
      wrap.classList.remove("open");
    })
  );

  document.documentElement.appendChild(root);
  refresh();

  // single page sites change the address without reloading
  window.addEventListener("yt-navigate-finish", refresh);
  window.addEventListener("popstate", refresh);
  let last = location.href;
  setInterval(() => { if (location.href !== last) { last = location.href; refresh(); } }, 800);
})();
