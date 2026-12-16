/* Brand page: language and theme menus, print button. (The animation replay is anim.js.) No network, no dependencies. */
(function () {
  "use strict";
  var LANGS = __LANGS__;
  var DEFAULT_LANG = __DEFAULT__;
  var THEMES = ["light", "dark", "system"];
  var KEY = "brandforge-preview";
  var root = document.documentElement;
  var HAS_DEV = __DEV__;
  var state = { theme: "system", lang: DEFAULT_LANG, still: false, tab: "brand" };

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
      else if (HAS_DEV && (token === "dev" || token === "explorations" || token === "brand")) { out.tab = token === "explorations" ? "dev" : token; }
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
    if (state.tab === "dev") { root.setAttribute("data-tab", "dev"); } else { root.removeAttribute("data-tab"); }
  }

  // Initial state, before first paint: URL hash, then the stored choice, then the browser (language) and system (theme).
  var stored = read();
  var hash = fromHash();
  state.theme = hash.theme || (THEMES.indexOf(stored.theme) >= 0 ? stored.theme : "system");
  state.lang = hash.lang || (LANGS.indexOf(stored.lang) >= 0 ? stored.lang : fromBrowser());
  state.still = !!hash.still;
  state.tab = hash.tab || "brand";
  apply();

  function sync() {
    Array.prototype.forEach.call(document.querySelectorAll("[data-menu]"), function (menu) {
      var current = state[keyOf(menu.getAttribute("data-menu"))];
      Array.prototype.forEach.call(menu.querySelectorAll("[role=menuitemradio]"), function (item) {
        item.setAttribute("aria-checked", item.getAttribute("data-value") === current ? "true" : "false");
      });
    });
    var base = location.pathname + location.search;
    Array.prototype.forEach.call(document.querySelectorAll("[role=tab]"), function (tab) {
      var on = tab.getAttribute("data-tab") === state.tab;
      tab.setAttribute("aria-selected", on ? "true" : "false");
      tab.tabIndex = on ? 0 : -1;
    });
    var tail = state.theme + "," + state.lang + (state.still ? ",still" : "") + (state.tab === "dev" ? ",dev" : "");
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

  // Tabs (APG pattern): arrows, Home and End move and activate; Tab leaves the tablist into the panel.
  function wireTabs() {
    var tabs = Array.prototype.slice.call(document.querySelectorAll("[role=tab]"));
    tabs.forEach(function (tab, index) {
      function go(i) {
        var target = tabs[i];
        state.tab = target.getAttribute("data-tab");
        apply(); sync();
        if (state.tab === "dev") { // an image that animates played while hidden; reload it so the tab shows it from the start
          Array.prototype.forEach.call(document.querySelectorAll("[data-animated] img"), function (img) { img.src = img.src; });
        }
        target.focus();
      }
      tab.addEventListener("click", function () { go(index); });
      tab.addEventListener("keydown", function (event) {
        var next = null;
        if (event.key === "ArrowRight") { next = (index + 1) % tabs.length; }
        else if (event.key === "ArrowLeft") { next = (index - 1 + tabs.length) % tabs.length; }
        else if (event.key === "Home") { next = 0; }
        else if (event.key === "End") { next = tabs.length - 1; }
        if (next !== null) { event.preventDefault(); go(next); }
      });
    });
  }

  // Filters of the "Explorations" tab: pressed chips of one group are OR-ed, the groups are AND-ed; none pressed = all.
  function wireFilters() {
    var bar = document.querySelector(".dv-filter");
    if (!bar) { return; }
    bar.hidden = false;
    var chips = Array.prototype.slice.call(bar.querySelectorAll(".chip"));
    function pressed(group) {
      return chips.filter(function (c) { return c.getAttribute("data-filter") === group && c.getAttribute("aria-pressed") === "true"; })
        .map(function (c) { return c.getAttribute("data-value"); });
    }
    function filter() {
      var kinds = pressed("kind"), statuses = pressed("status"), shown = 0;
      Array.prototype.forEach.call(document.querySelectorAll(".dv-item"), function (item) {
        var ok = (!kinds.length || kinds.indexOf(item.getAttribute("data-kind")) >= 0) &&
          (!statuses.length || statuses.indexOf(item.getAttribute("data-status")) >= 0);
        item.hidden = !ok;
        if (ok) { shown += 1; }
      });
      Array.prototype.forEach.call(document.querySelectorAll(".dv-group"), function (group) {
        var n = group.querySelectorAll(".dv-item:not([hidden])").length;
        group.hidden = n === 0;
        group.querySelector(".dv-count").textContent = String(n);
      });
      bar.querySelector(".dv-n").textContent = String(shown);
    }
    chips.forEach(function (chip) {
      chip.addEventListener("click", function () {
        chip.setAttribute("aria-pressed", chip.getAttribute("aria-pressed") === "true" ? "false" : "true");
        filter();
      });
    });
  }

  function wire() {
    wireTabs();
    wireFilters();
    Array.prototype.forEach.call(document.querySelectorAll("[data-menu]"), wireMenu);
    document.addEventListener("click", function (event) {
      menus.forEach(function (m) { if (m.isOpen() && !m.node.contains(event.target)) { m.close(false); } });
    });
    window.addEventListener("hashchange", function () {
      var h = fromHash();
      if (h.theme) { state.theme = h.theme; }
      if (h.lang) { state.lang = h.lang; }
      state.still = !!h.still;
      if (h.tab) { state.tab = h.tab; }
      apply(); sync();
    });
    wirePrint();
    sync();
  }
  if (document.readyState === "loading") { document.addEventListener("DOMContentLoaded", wire); } else { wire(); }
})();
