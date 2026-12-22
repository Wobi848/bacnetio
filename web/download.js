// Handing a file to the user.

/** Files the Android app fetches with `bacnetioTakeFile` (below), by blob: address, content in base64. */
const forApp = new Map();

// The app cannot load a blob: address, which exists only in the page. When its WebView reports such a
// download, it asks here for the content (android/…/MainActivity.kt).
globalThis.bacnetioTakeFile = (address) => {
  const file = forApp.get(address) ?? null;
  forApp.delete(address);
  return file;
};

const base64 = (blob) => new Promise((done, failed) => {
  const reader = new FileReader();
  reader.onload = () => done(reader.result.slice(reader.result.indexOf(",") + 1));
  reader.onerror = () => failed(reader.error);
  reader.readAsDataURL(blob);
});

/** Saves `blob` as the file `name` (characters a file name may not hold become "_"). */
export async function saveBlob(name, blob) {
  const link = document.createElement("a");
  link.download = String(name).replace(/[\\/:*?"<>|]/g, "_");
  link.href = URL.createObjectURL(blob);
  if (globalThis.bacnetioAndroid) forApp.set(link.href, { name: link.download, type: blob.type, data: await base64(blob) });
  link.click();
  URL.revokeObjectURL(link.href);
}

/** Saves `text` as the file `name`. */
export async function download(name, text) {
  await saveBlob(name, new Blob([String(text)], { type: "text/plain;charset=utf-8" }));
  return null;
}
