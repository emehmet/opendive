const field = document.querySelector("#token");
const output = document.querySelector("#status");
async function send(type) {
  const token = type === "share" ? field.value.trim() : "";
  field.value = "";
  output.textContent = "Checking…";
  try {
    output.textContent = await chrome.runtime.sendMessage({
      type,
      token,
      port: document.querySelector("#port").valueAsNumber,
    });
  } catch {
    output.textContent = "Connection lost.";
  }
}
document.querySelector("#share").onclick = () => send("share");
document.querySelector("#stop").onclick = () => send("stop");
send("status");
