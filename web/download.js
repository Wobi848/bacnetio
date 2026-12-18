// Handing text to the user as a file.

/** Saves `text` as the file `name` (characters a file name may not hold become "_"). */
export function download(name, text) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([String(text)], { type: "text/plain;charset=utf-8" }));
  link.download = String(name).replace(/[\\/:*?"<>|]/g, "_");
  link.click();
  URL.revokeObjectURL(link.href);
  return null;
}
