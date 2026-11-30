// Works out what the current page is, so Asena gets the right link: a video, a playlist, or a video
// that is open inside a playlist (then you choose).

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
  // YouTube's own mixes and the watch-later queue are not real playlists
  if (list && (list.startsWith("RD") || list === "WL" || list === "LL")) list = null;
  const videoUrl = video ? `https://www.youtube.com/watch?v=${video}` : null;
  const playlistUrl = list ? `https://www.youtube.com/playlist?list=${list}` : null;
  return { video: videoUrl, playlist: playlistUrl };
}

// -> { kind: "video" | "playlist" | "both" | "page", video, playlist, url }
function classify(raw) {
  const yt = parseYouTube(raw);
  if (yt && yt.video && yt.playlist) return { kind: "both", ...yt, url: yt.video };
  if (yt && yt.video) return { kind: "video", ...yt, url: yt.video };
  if (yt && yt.playlist) return { kind: "playlist", ...yt, url: yt.playlist };
  return { kind: "page", video: null, playlist: null, url: raw };
}

function asenaLink(url) {
  return "asena://download?url=" + encodeURIComponent(url);
}

// Opens asena:// from inside the page, so the tab stays where it is.
async function openInAsena(tabId, url) {
  const api = typeof browser !== "undefined" ? browser : chrome;
  await api.scripting.executeScript({
    target: { tabId },
    func: (link) => {
      const a = document.createElement("a");
      a.href = link;
      a.style.display = "none";
      document.body.appendChild(a);
      a.click();
      a.remove();
    },
    args: [asenaLink(url)],
  });
}
