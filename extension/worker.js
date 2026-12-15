// The token stays in the WebSocket handshake. Only this function runs in the tab.
function readShort() {
  const id = location.pathname.match(/^\/shorts\/([a-zA-Z0-9_-]{11})\/?$/);
  if (
    document.hidden ||
    location.protocol !== "https:" ||
    !["youtube.com", "www.youtube.com", "m.youtube.com"].includes(
      location.hostname
    ) ||
    !id
  )
    return null;
  const visible = (el) => {
    const r = el.getBoundingClientRect();
    return (
      r.width > 0 &&
      r.height > 0 &&
      r.bottom > 0 &&
      r.top < innerHeight &&
      r.right > 0 &&
      r.left < innerWidth &&
      getComputedStyle(el).visibility === "visible"
    );
  };
  const videos = [...document.querySelectorAll("video")].filter(visible);
  if (videos.length !== 1) return null;
  const video = videos[0];
  const container = video.closest(".html5-video-player");
  const captions = [
    ...(container?.querySelectorAll(".ytp-caption-segment") ?? []),
  ]
    .filter(visible)
    .map((el) => el.innerText)
    .join(" ")
    .slice(0, 160);
  const time = Number.isFinite(video.duration)
    ? video.currentTime.toFixed(1) + "s / " + video.duration.toFixed(1) + "s"
    : "unknown";
  return {
    type: "dom_snapshot",
    title: document.title.slice(0, 120),
    url: "https://www.youtube.com/shorts/" + id[1],
    elements: [
      { tag: "time", text: time },
      ...(captions ? [{ tag: "caption", text: captions }] : []),
    ],
  };
}

let active;
function stop(session) {
  if (!session || active !== session) return;
  active = undefined;
  clearTimeout(session.timer);
  clearTimeout(session.expiration);
  session.socket?.close();
  chrome.action.setBadgeText({ text: "" });
}
async function sample(session) {
  const [{ result, documentId }] = await chrome.scripting.executeScript({
    target: { tabId: session.tabId },
    func: readShort,
  });
  if (
    active !== session ||
    !result ||
    !documentId ||
    (session.documentId &&
      (session.documentId !== documentId || session.url !== result.url))
  ) {
    throw Error("Page changed");
  }
  session.documentId = documentId;
  session.url = result.url;
  return result;
}
async function refresh(session) {
  try {
    const snapshot = await sample(session);
    if (active !== session) return;
    session.socket.send(JSON.stringify(snapshot));
    session.timer = setTimeout(() => refresh(session), 2000);
  } catch {
    stop(session);
  }
}
async function handle({ type, token, port = 47821 }) {
  if (type === "status")
    return active?.connected ? "Sharing this Short." : "Sharing is off.";
  stop(active);
  if (type === "stop") return "Sharing stopped.";
  if (type !== "share" || !/^[a-f0-9]{64}$/.test(token))
    return "Check the session token.";
  if (!Number.isInteger(port) || port < 1024 || port > 65535)
    return "Check the OpenDive port.";
  const session = {};
  active = session;
  try {
    const [tab] = await chrome.tabs.query({
      active: true,
      currentWindow: true,
    });
    session.tabId = tab.id;
    await sample(session);
    if (active !== session) return "Sharing stopped.";
    const socket = new WebSocket(
      "ws://127.0.0.1:" + port,
      "opendive-token." + token
    );
    session.socket = socket;
    session.expiration = setTimeout(() => stop(session), 120000);
    return await new Promise((resolve) => {
      const timeout = setTimeout(() => stop(session), 5000);
      socket.onopen = () => refresh(session);
      socket.onmessage = ({ data }) => {
        if (
          active !== session ||
          session.connected ||
          JSON.parse(data).type !== "ack"
        )
          return;
        clearTimeout(timeout);
        session.connected = true;
        chrome.action.setBadgeText({ text: "ON" });
        resolve("Sharing this Short.");
      };
      socket.onclose = () => {
        clearTimeout(timeout);
        stop(session);
        resolve("Check OpenDive and the session token.");
      };
    });
  } catch {
    stop(session);
    return "Open one visible YouTube Short first.";
  }
}
chrome.tabs.onActivated.addListener(({ tabId }) => {
  if (active && tabId !== active.tabId) stop(active);
});
chrome.tabs.onRemoved.addListener((id) => {
  if (active?.tabId === id) stop(active);
});
chrome.runtime.onMessage.addListener((request, sender, respond) => {
  if (sender.id !== chrome.runtime.id) return false;
  handle(request).then(respond);
  return true;
});
