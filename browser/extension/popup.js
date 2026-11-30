const api = typeof browser !== "undefined" ? browser : chrome;
const $ = (id) => document.getElementById(id);

const LABELS = {
  video: "Video",
  playlist: "Playlist",
  both: "Video in a playlist",
  page: "Page",
};

let tab, info;

function chosenUrl() {
  if (info.kind === "both") {
    return document.querySelector('input[name="which"]:checked').value === "playlist" ? info.playlist : info.video;
  }
  return info.url;
}

function render() {
  $("kind").textContent = LABELS[info.kind];
  $("title").textContent = tab.title || "";
  $("choice").hidden = info.kind !== "both";
  $("url").textContent = chosenUrl();
}

async function init() {
  [tab] = await api.tabs.query({ active: true, currentWindow: true });
  if (!tab || !tab.url || !/^https?:/.test(tab.url)) {
    $("kind").textContent = "Nothing to send on this page";
    $("send").disabled = true;
    $("copy").disabled = true;
    return;
  }
  info = classify(tab.url);
  render();
  document.querySelectorAll('input[name="which"]').forEach((r) => r.addEventListener("change", render));
  $("send").addEventListener("click", async () => {
    await openInAsena(tab.id, chosenUrl());
    $("note").textContent = "Opening Asena. If nothing happens, Asena is not installed on this device.";
  });
  $("copy").addEventListener("click", async () => {
    await navigator.clipboard.writeText(chosenUrl());
    $("note").textContent = "Link copied.";
  });
}

init();
