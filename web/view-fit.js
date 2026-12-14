// The views of the point list stand as buttons while they fit beside the other tools and as a
// select field when they do not. How many views there are (3 to 7) and how long their words are
// depends on the language, so the room is measured, not guessed.

const fit = (views) => {
  const seg = views.querySelector(".seg");
  if (!seg) return;
  // the buttons keep their own width even while the select field is shown (list.css)
  const compact = seg.getBoundingClientRect().width > views.clientWidth;
  if (compact === views.classList.contains("compact")) return;
  // the hidden control cannot keep the focus: it goes to the one that takes over, and back
  const focused = views.contains(document.activeElement) ? document.activeElement : null;
  const wasSelect = focused?.tagName === "SELECT";
  views.classList.toggle("compact", compact);
  if (!focused) return;
  const target = wasSelect ? views.querySelector(".seg button[aria-pressed=true], .seg button") : views.querySelector("select");
  target?.focus();
};

// Changing the class changes neither box's width, so a measurement cannot set off another one. It
// is made in the next frame, not inside the observer, where a change of layout would make the
// browser report an undelivered notification as an error.
let observer = null;
let waiting = false;
const fitAll = () => document.querySelectorAll(".toolbar .views").forEach(fit);
const observerOfViews = () => {
  observer ??= new ResizeObserver(() => {
    if (waiting) return;
    waiting = true;
    requestAnimationFrame(() => {
      waiting = false;
      fitAll();
    });
  });
  return observer;
};

/** After every drawing of the page: decides for each list of views, and follows later changes of its room. */
export function fitViews() {
  fitAll();
  // the drawing replaced the elements: let go of the old ones, or they pile up with live values
  const observer = observerOfViews();
  observer.disconnect();
  for (const views of document.querySelectorAll(".toolbar .views")) {
    observer.observe(views);
    const seg = views.querySelector(".seg");
    if (seg) observer.observe(seg);
  }
}
