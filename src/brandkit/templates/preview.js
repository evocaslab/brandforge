/* Brand page: language and theme menus, print button, replay button. No network, no dependencies. */
(function () {
  "use strict";
  var LANGS = __LANGS__;
  var DEFAULT_LANG = __DEFAULT__;
  var THEMES = ["light", "dark", "system"];
  var KEY = "brandkit-preview";
  var root = document.documentElement;
  var state = { theme: "system", lang: DEFAULT_LANG, still: false };

  function read() {
    try { return JSON.parse(localStorage.getItem(KEY) || "{}"); } catch (e) { return {}; }
  }
  function write() {
    try { localStorage.setItem(KEY, JSON.stringify({ theme: state.theme, lang: state.lang })); } catch (e) { /* storage may be blocked */ }
  }
  function fromHash() {
    var out = {};
    location.hash.replace(/^#/, "").split(/[,;&]/).forEach(function (token) {
      token = token.trim();
      if (THEMES.indexOf(token) >= 0) { out.theme = token; }
      else if (LANGS.indexOf(token) >= 0) { out.lang = token; }
      else if (token === "still") { out.still = true; }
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
    if (state.still) { root.setAttribute("data-still", ""); } else { root.removeAttribute("data-still"); }
  }

  // Initial state, before first paint: URL hash, then the stored choice, then the browser (language) and system (theme).
  var stored = read();
  var hash = fromHash();
  state.theme = hash.theme || (THEMES.indexOf(stored.theme) >= 0 ? stored.theme : "system");
  state.lang = hash.lang || (LANGS.indexOf(stored.lang) >= 0 ? stored.lang : fromBrowser());
  state.still = !!hash.still;
  apply();

  function sync() {
    Array.prototype.forEach.call(document.querySelectorAll("[data-menu]"), function (menu) {
      var current = state[keyOf(menu.getAttribute("data-menu"))];
      Array.prototype.forEach.call(menu.querySelectorAll("[role=menuitemradio]"), function (item) {
        item.setAttribute("aria-checked", item.getAttribute("data-value") === current ? "true" : "false");
      });
    });
    var base = location.pathname + location.search;
    var tail = state.theme + "," + state.lang + (state.still ? ",still" : "");
    try { history.replaceState(null, "", base + "#" + tail); } catch (e) { /* file: URLs */ }
  }
  function keyOf(group) { return group === "language" ? "lang" : group; }
  function choose(group, value) {
    state[keyOf(group)] = value;
    apply(); write(); sync();
  }

  var menus = [];
  function closeAll(except) {
    menus.forEach(function (m) { if (m !== except) { m.close(false); } });
  }
  function wireMenu(menu) {
    var group = menu.getAttribute("data-menu");
    var button = menu.querySelector(".mbtn");
    var list = menu.querySelector(".mlist");
    var items = Array.prototype.slice.call(list.querySelectorAll("[role=menuitemradio]"));
    function focusItem(item) {
      items.forEach(function (it) { it.tabIndex = it === item ? 0 : -1; });
      item.focus();
    }
    function current() {
      for (var i = 0; i < items.length; i++) { if (items[i].getAttribute("aria-checked") === "true") { return items[i]; } }
      return items[0];
    }
    var api = {
      node: menu,
      open: function (where) {
        closeAll(api);
        list.hidden = false;
        button.setAttribute("aria-expanded", "true");
        focusItem(where === "last" ? items[items.length - 1] : (where === "first" ? items[0] : current()));
      },
      close: function (refocus) {
        if (list.hidden) { return; }
        list.hidden = true;
        button.setAttribute("aria-expanded", "false");
        if (refocus) { button.focus(); }
      },
      isOpen: function () { return !list.hidden; }
    };
    menus.push(api);
    button.addEventListener("click", function () { if (api.isOpen()) { api.close(true); } else { api.open("current"); } });
    button.addEventListener("keydown", function (event) {
      if (event.key === "ArrowDown") { event.preventDefault(); api.open("current"); }
      else if (event.key === "ArrowUp") { event.preventDefault(); api.open("last"); }
    });
    items.forEach(function (item, index) {
      item.addEventListener("click", function () { choose(group, item.getAttribute("data-value")); api.close(true); });
      item.addEventListener("keydown", function (event) {
        var next = null;
        if (event.key === "ArrowDown") { next = (index + 1) % items.length; }
        else if (event.key === "ArrowUp") { next = (index - 1 + items.length) % items.length; }
        else if (event.key === "Home") { next = 0; }
        else if (event.key === "End") { next = items.length - 1; }
        else if (event.key === " ") { event.preventDefault(); choose(group, item.getAttribute("data-value")); api.close(true); return; }
        else if (event.key === "Escape") { event.preventDefault(); api.close(true); return; }
        else if (event.key === "Tab") { api.close(false); return; }
        if (next !== null) { event.preventDefault(); focusItem(items[next]); }
      });
    });
  }

  function wirePrint() {
    var button = document.getElementById("print");
    var note = document.getElementById("print-note");
    if (!button) { return; }
    var fired = false;
    window.addEventListener("beforeprint", function () { fired = true; });
    button.addEventListener("click", function () {
      fired = false;
      if (note) { note.hidden = true; }
      try { window.print(); } catch (e) { /* blocked */ }
      // A sandboxed viewer may swallow window.print(): when no beforeprint arrives, say what to do instead.
      window.setTimeout(function () { if (!fired && note) { note.hidden = false; } }, 600);
    });
  }

  function wire() {
    Array.prototype.forEach.call(document.querySelectorAll("[data-menu]"), wireMenu);
    document.addEventListener("click", function (event) {
      menus.forEach(function (m) { if (m.isOpen() && !m.node.contains(event.target)) { m.close(false); } });
    });
    window.addEventListener("hashchange", function () {
      var h = fromHash();
      if (h.theme) { state.theme = h.theme; }
      if (h.lang) { state.lang = h.lang; }
      state.still = !!h.still;
      apply(); sync();
    });
    wirePrint();
    var anim = document.getElementById("anim");
    var replay = document.getElementById("replay");
    if (anim && replay) {
      var original = anim.innerHTML;
      replay.addEventListener("click", function () {
        if (state.still) { state.still = false; apply(); sync(); }
        anim.innerHTML = ""; void anim.offsetWidth; anim.innerHTML = original;
      });
      var note = document.getElementById("motion-note");
      if (note && window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches) { note.hidden = false; }
    }
    sync();
  }
  if (document.readyState === "loading") { document.addEventListener("DOMContentLoaded", wire); } else { wire(); }
})();
