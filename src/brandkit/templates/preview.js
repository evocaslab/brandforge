/* brandkit preview: language and theme switchers, replay button. No network, no dependencies. */
(function () {
  "use strict";
  var LANGS = __LANGS__;
  var DEFAULT_LANG = __DEFAULT__;
  var THEMES = ["light", "dark", "system"];
  var KEY = "brandkit-preview";
  var root = document.documentElement;
  var state = { theme: "system", lang: DEFAULT_LANG };

  function read() {
    try { return JSON.parse(localStorage.getItem(KEY) || "{}"); } catch (e) { return {}; }
  }
  function write() {
    try { localStorage.setItem(KEY, JSON.stringify(state)); } catch (e) { /* storage may be blocked */ }
  }
  function fromHash() {
    var out = {};
    location.hash.replace(/^#/, "").split(/[,;&]/).forEach(function (token) {
      token = token.trim();
      if (THEMES.indexOf(token) >= 0) { out.theme = token; }
      else if (LANGS.indexOf(token) >= 0) { out.lang = token; }
    });
    return out;
  }
  function fromBrowser() {
    var prefs = (navigator.languages && navigator.languages.length) ? navigator.languages : [navigator.language || ""];
    for (var i = 0; i < prefs.length; i++) {
      var base = String(prefs[i]).toLowerCase().split("-")[0];
      for (var j = 0; j < LANGS.length; j++) {
        if (LANGS[j].toLowerCase().split("-")[0] === base) { return LANGS[j]; }
      }
    }
    return DEFAULT_LANG;
  }
  function apply() {
    root.lang = state.lang;
    if (state.theme === "system") { root.removeAttribute("data-theme"); }
    else { root.setAttribute("data-theme", state.theme); }
  }

  // Initial state, before first paint: URL hash, then the stored choice, then the browser (language) and system (theme).
  var stored = read();
  var hash = fromHash();
  state.theme = hash.theme || (THEMES.indexOf(stored.theme) >= 0 ? stored.theme : "system");
  state.lang = hash.lang || (LANGS.indexOf(stored.lang) >= 0 ? stored.lang : fromBrowser());
  apply();

  function sync() {
    var groups = document.querySelectorAll("[data-group]");
    Array.prototype.forEach.call(groups, function (group) {
      var current = state[group.getAttribute("data-group")];
      Array.prototype.forEach.call(group.querySelectorAll("[role=radio]"), function (radio) {
        var on = radio.getAttribute("data-value") === current;
        radio.setAttribute("aria-checked", on ? "true" : "false");
        radio.tabIndex = on ? 0 : -1;
      });
    });
    var base = location.pathname + location.search;
    try { history.replaceState(null, "", base + "#" + state.theme + "," + state.lang); } catch (e) { /* file: URLs */ }
  }
  function choose(group, value, focus) {
    state[group] = value;
    apply(); write(); sync();
    if (focus) {
      var el = document.querySelector("[data-group=" + group + "] [data-value=\"" + value + "\"]");
      if (el) { el.focus(); }
    }
  }
  function wire() {
    Array.prototype.forEach.call(document.querySelectorAll("[data-group]"), function (group) {
      var name = group.getAttribute("data-group");
      var radios = Array.prototype.slice.call(group.querySelectorAll("[role=radio]"));
      radios.forEach(function (radio, index) {
        radio.addEventListener("click", function () { choose(name, radio.getAttribute("data-value"), false); });
        radio.addEventListener("keydown", function (event) {
          var next = null;
          if (event.key === "ArrowRight" || event.key === "ArrowDown") { next = (index + 1) % radios.length; }
          else if (event.key === "ArrowLeft" || event.key === "ArrowUp") { next = (index - 1 + radios.length) % radios.length; }
          else if (event.key === "Home") { next = 0; }
          else if (event.key === "End") { next = radios.length - 1; }
          if (next !== null) {
            event.preventDefault();
            choose(name, radios[next].getAttribute("data-value"), true);
          }
        });
      });
    });
    window.addEventListener("hashchange", function () {
      var h = fromHash();
      if (h.theme) { state.theme = h.theme; }
      if (h.lang) { state.lang = h.lang; }
      apply(); sync();
    });
    var anim = document.getElementById("anim");
    var replay = document.getElementById("replay");
    if (anim && replay) {
      var original = anim.innerHTML;
      replay.addEventListener("click", function () { anim.innerHTML = ""; void anim.offsetWidth; anim.innerHTML = original; });
      var note = document.getElementById("motion-note");
      if (note && window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches) { note.hidden = false; }
    }
    sync();
  }
  if (document.readyState === "loading") { document.addEventListener("DOMContentLoaded", wire); } else { wire(); }
})();
