// The views of the point list stand as buttons while they fit beside the other tools and as a
// select field when they do not. How many views there are (3 to 7) and how long their words are
// depends on the language, so the room is measured, not guessed.

const fit = (views) => {
  const seg = views.querySelector(".seg");
  if (!seg) return;
  // the buttons keep their own width even while the select field is shown (list.css)
  views.classList.toggle("compact", seg.getBoundingClientRect().width > views.clientWidth);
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
  for (const views of document.querySelectorAll(".toolbar .views")) {
    const observer = observerOfViews();
    observer.observe(views);
    const seg = views.querySelector(".seg");
    if (seg) observer.observe(seg);
  }
}
