if (typeof importScripts === "function") importScripts("link.js");

const api = typeof browser !== "undefined" ? browser : chrome;

// A right click on a link, a video or the page sends that to Asena.
function addMenu() {
  const menus = api.contextMenus || api.menus;
  if (!menus) return; // Firefox for Android has no context menus; the toolbar button works there
  menus.removeAll(() => {
    menus.create({
      id: "asena-send",
      title: "Send to Asena",
      contexts: ["link", "video", "audio", "page"],
    });
  });
}

api.runtime.onInstalled.addListener(addMenu);
api.runtime.onStartup?.addListener(addMenu);

(api.contextMenus || api.menus)?.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId !== "asena-send" || !tab) return;
  const raw = info.linkUrl || info.srcUrl || info.pageUrl || tab.url;
  await openInAsena(tab.id, classify(raw).url);
});
