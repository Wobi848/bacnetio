// A device's File object saved on this computer: read whole from the device, never written back.

import { api } from "./api.js";
import { saveBlob } from "./download.js";
import { render, state, toast } from "./store.js";

/** Reads the chosen File object and hands it to the browser to save under the object's name. */
export async function saveFile() {
  const object = state.object;
  state.savingFile = true;
  render();
  try {
    const content = await api.file(state.device.instance, object.type, object.instance);
    await saveBlob(object.name || `file-${state.device.instance}-${object.instance}`, content);
  } catch (error) {
    toast(error.message, true);
  }
  state.savingFile = false;
  render();
}
