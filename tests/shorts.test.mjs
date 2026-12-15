import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const worker = fs.readFileSync(
  new URL("../extension/worker.js", import.meta.url),
  "utf8"
);
const visible = {
  getBoundingClientRect: () => ({
    width: 100,
    height: 200,
    left: 0,
    right: 100,
    top: 0,
    bottom: 200,
  }),
};

function fixture() {
  let receive,
    activate,
    closed = false;
  const sent = [];
  const context = vm.createContext({
    setTimeout,
    clearTimeout,
    innerWidth: 1280,
    innerHeight: 720,
    getComputedStyle: () => ({ visibility: "visible" }),
    location: {
      hostname: "www.youtube.com",
      protocol: "https:",
      pathname: "/shorts/AbC12345678",
      search: "?private=1",
    },
    document: {
      title: "Clip - YouTube",
      hidden: false,
      querySelectorAll: () => [
        {
          ...visible,
          currentTime: 3.1,
          duration: 21,
          closest: () => ({
            querySelectorAll: () => [{ ...visible, innerText: "hello" }],
          }),
        },
      ],
    },
    chrome: {
      action: { setBadgeText() {} },
      tabs: {
        query: async () => [{ id: 9 }],
        onActivated: {
          addListener: (f) => {
            activate = f;
          },
        },
        onRemoved: { addListener() {} },
      },
      scripting: {
        executeScript: async ({ func }) => [
          { result: func(), documentId: "doc1" },
        ],
      },
      runtime: {
        id: "self",
        onMessage: {
          addListener: (f) => {
            receive = f;
          },
        },
      },
    },
    WebSocket: class {
      constructor(url, protocol) {
        assert.equal(url, "ws://127.0.0.1:47821");
        assert.equal(protocol, "opendive-token." + "a".repeat(64));
        queueMicrotask(() => this.onopen());
      }
      send(raw) {
        sent.push(JSON.parse(raw));
        queueMicrotask(() => this.onmessage({ data: '{"type":"ack"}' }));
      }
      close() {
        closed = true;
        this.onclose();
      }
    },
  });
  vm.runInContext(worker, context);
  const send = (type) =>
    new Promise((resolve) =>
      receive({ type, token: "a".repeat(64) }, { id: "self" }, resolve)
    );
  return { context, activate, send, sent, closed: () => closed };
}

test("one visible Short is shared without query parameters or token", async (t) => {
  const f = fixture();
  t.after(() => f.send("stop"));
  assert.equal(await f.send("share"), "Sharing this Short.");
  assert.deepEqual(f.sent, [
    {
      type: "dom_snapshot",
      title: "Clip - YouTube",
      url: "https://www.youtube.com/shorts/AbC12345678",
      elements: [
        { tag: "time", text: "3.1s / 21.0s" },
        { tag: "caption", text: "hello" },
      ],
    },
  ]);
  f.activate({ tabId: 42 });
  assert.ok(f.closed());
});
test("non-YouTube, hidden tabs and a different Short fail closed", async (t) => {
  const f = fixture();
  t.after(() => f.send("stop"));
  f.context.location.hostname = "notyoutube.com";
  assert.match(await f.send("share"), /Open one/);
  f.context.location.hostname = "youtube.com";
  f.context.document.hidden = true;
  assert.match(await f.send("share"), /Open one/);
  f.context.document.hidden = false;
  await f.send("share");
  f.context.location.pathname = "/shorts/45678901234";
  await vm.runInContext("refresh(active)", f.context);
  assert.ok(f.closed());
  assert.equal(f.sent.length, 1);
});
