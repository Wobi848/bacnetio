// A module beside the page: fetched with CORS from the frame's opaque origin, and it imports a
// second module by a relative address, as a plugin built with a bundler or by hand would.
import { word } from "./word.js";

const line = document.createElement("p");
line.id = "module";
line.textContent = word;
document.body.append(line);
