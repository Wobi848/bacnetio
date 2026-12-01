// The script of the package plugin, loaded from its own file. It reads a data file of its package
// through `file(path)` and shows that it cannot reach bacnetio's server.

let next = 0;
const waiting = new Map();
addEventListener("message", (event) => {
  if (event.source !== parent) return;
  const { call, result, error } = event.data ?? {};
  const asked = waiting.get(call);
  if (!asked) return;
  waiting.delete(call);
  if (error) asked.reject(new Error(error));
  else asked.resolve(result);
});
const ask = (method, ...args) => new Promise((resolve, reject) => {
  const call = ++next;
  waiting.set(call, { resolve, reject });
  parent.postMessage({ call, method, args }, "*");
});
const out = (id, text) => {
  const line = document.createElement("p");
  line.id = id;
  line.textContent = text;
  document.body.append(line);
};

(async () => {
  out("script", `loaded after ${document.body.dataset.inline}`);
  out("text", JSON.parse(await ask("file", "texts/hello.json")).hello);
  try {
    await ask("file", "../../info");
    out("outside", "read");
  } catch (error) {
    out("outside", error.message);
  }
  try {
    await fetch("/api/info");
    out("server", "reached");
  } catch {
    out("server", "blocked");
  }
  out("done", "yes");
})().catch((error) => out("failed", error.message));
