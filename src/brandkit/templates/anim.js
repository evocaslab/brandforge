/* Brand book animations: each `.anim-cell` holds data-URI SVG <img>s; a button or a scroll into view replays them.
   No network, no dependencies, no createElementNS: an <img> restarts when its data URI changes, so the script only
   appends a throw-away XML comment to the SVG text. */
(function () {
  "use strict";
  var PREFIX = "data:image/svg+xml;base64,";
  var cells = Array.prototype.slice.call(document.querySelectorAll(".anim-cell"));
  if (!cells.length) { return; }
  var reduce = window.matchMedia ? window.matchMedia("(prefers-reduced-motion: reduce)") : null;
  var root = document.documentElement;
  var started = Date.now();
  var count = 0;

  function images(cell) { return Array.prototype.slice.call(cell.querySelectorAll("img")); }

  // "play": the SVG as built. "short": reduced-motion users who press Replay get every animation in one short run.
  // "still": the end frame (print, `#still`): the animation media block never matches.
  function variant(text, mode) {
    if (mode === "short") {
      return text
        .replace(/@media\s*\(\s*prefers-reduced-motion\s*:\s*no-preference\s*\)/g, "@media all")
        .replace(/@media\s*\(\s*prefers-reduced-motion\s*:\s*reduce\s*\)/g, "@media (min-width:1000000px)")
        .replace("</style>", "*{animation-delay:0s!important;animation-duration:.9s!important;" +
          "animation-iteration-count:1!important}</style>");
    }
    if (mode === "still") {
      return text.replace(/@media\s*\(\s*prefers-reduced-motion\s*:\s*no-preference\s*\)/g, "@media (min-width:1000000px)");
    }
    return text;
  }

  // `fresh`: a new URL even for the same SVG text, which is what restarts the animation.
  function show(img, mode, fresh) {
    if (mode === "play" && !fresh) {
      if (img.getAttribute("src") !== img.__original) { img.src = img.__original; }
      return;
    }
    var text = variant(window.atob(img.__original.slice(PREFIX.length)), mode);
    count += 1;
    img.src = PREFIX + window.btoa(text + "<!" + "-- " + count + " --" + ">");
  }

  function play(cell, mode) { images(cell).forEach(function (img) { show(img, mode, true); }); }
  function setAll(mode) { cells.forEach(function (cell) { images(cell).forEach(function (img) { show(img, mode, false); }); }); }

  cells.forEach(function (cell) {
    images(cell).forEach(function (img) { img.__original = img.getAttribute("src"); });
    var button = cell.querySelector(".replay");
    if (button) {
      button.addEventListener("click", function () {
        play(cell, reduce && reduce.matches ? "short" : "play");
      });
    }
  });

  // Play when the cell scrolls into view (once per visit of the viewport); a looping loader needs no restart.
  if ("IntersectionObserver" in window) {
    var seen = new window.IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        var cell = entry.target;
        if (!entry.isIntersecting) { cell.__inView = false; return; }
        if (cell.__inView) { return; }
        cell.__inView = true;
        var atLoad = Date.now() - started < 400;
        if (!atLoad && !(reduce && reduce.matches) && !cell.classList.contains("is-loop")) { play(cell, "play"); }
      });
    }, { threshold: 0.6 });
    cells.forEach(function (cell) { seen.observe(cell); });
  }

  function stillWanted() { return root.hasAttribute("data-still"); }
  if (stillWanted()) { setAll("still"); }
  window.addEventListener("hashchange", function () {
    window.setTimeout(function () { setAll(stillWanted() ? "still" : "play"); }, 0);
  });
  window.addEventListener("beforeprint", function () { setAll("still"); });
  window.addEventListener("afterprint", function () { setAll(stillWanted() ? "still" : "play"); });
})();
