// Incog docs: search (Ctrl/Cmd+K or /), outline highlight, copy buttons,
// copy-as-markdown, theme switch and the mobile menu. Pages work without it.
(() => {
  const $ = (s, el = document) => el.querySelector(s);
  const $$ = (s, el = document) => [...el.querySelectorAll(s)];
  const root = document.documentElement;

  // Theme
  $(".theme")?.addEventListener("click", () => {
    const next = root.dataset.theme === "dark" ? "light" : "dark";
    root.dataset.theme = next;
    localStorage.setItem("incog-theme", next);
  });

  // Mobile menu
  const menu = $(".menu");
  menu?.addEventListener("click", () => {
    const open = document.body.classList.toggle("nav-open");
    menu.setAttribute("aria-expanded", String(open));
  });
  document.addEventListener("click", e => {
    if (document.body.classList.contains("nav-open") && !e.target.closest(".side, .menu")) {
      document.body.classList.remove("nav-open");
      menu?.setAttribute("aria-expanded", "false");
    }
  });

  // One copy icon per command line in terminal blocks, so a single command
  // can be taken without the rest of the block or its trailing comment.
  const LINE_ICON = '<svg viewBox="0 0 256 256" aria-hidden="true"><path d="M216,32H88a8,8,0,0,0-8,8V80H40a8,8,0,0,0-8,8V216a8,8,0,0,0,8,8H168a8,8,0,0,0,8-8V176h40a8,8,0,0,0,8-8V40A8,8,0,0,0,216,32ZM160,208H48V96H160Zm48-48H176V88a8,8,0,0,0-8-8H96V48H208Z"/></svg>';
  for (const fig of $$(".code")) {
    if ($("figcaption span", fig)?.textContent !== "Terminal") continue;
    const code = $("pre code", fig);
    const lines = code.textContent.replace(/\n$/, "").split("\n");
    if (lines.filter(l => l.trim() && !l.trim().startsWith("#")).length < 2) continue;
    code.textContent = "";
    for (let i = 0; i < lines.length; i++) {
      // A command continued with a trailing backslash is one unit.
      const group = [lines[i]];
      while (/\\\s*$/.test(group[group.length - 1]) && i + 1 < lines.length) group.push(lines[++i]);
      const row = document.createElement("span");
      row.className = "ln";
      const text = document.createElement("span");
      text.textContent = group.join("\n");
      row.append(text);
      const first = group[0].trim();
      if (first && !first.startsWith("#")) {
        const cmd = group.map(l => l.replace(/\s+#\s.*$/, "").replace(/^\s*\$\s+/, "")).join("\n").trim();
        const b = document.createElement("button");
        b.type = "button"; b.className = "lc"; b.innerHTML = LINE_ICON;
        b.setAttribute("aria-label", "Copy: " + cmd);
        b.dataset.cmd = cmd;
        row.append(b);
      }
      code.append(row);
    }
  }

  // Copy buttons
  const flash = (btn, label) => {
    btn.classList.add("done");
    const span = $("span", btn), old = span?.textContent;
    if (span && label) span.textContent = label;
    setTimeout(() => { btn.classList.remove("done"); if (span && label) span.textContent = old; }, 1400);
  };
  document.addEventListener("click", e => {
    const line = e.target.closest(".lc");
    if (line) navigator.clipboard?.writeText(line.dataset.cmd).then(() => flash(line));
    const btn = e.target.closest(".copy");
    if (btn) {
      // The whole block: each line's text, without the per-line buttons.
      const pre = btn.closest(".code")?.querySelector("pre");
      const rows = pre ? [...pre.querySelectorAll(".ln > span")] : [];
      const code = rows.length ? rows.map(r => r.textContent).join("\n") : pre?.innerText ?? "";
      navigator.clipboard?.writeText(code.replace(/\n$/, "")).then(() => flash(btn));
    }
    const md = e.target.closest(".copy-md");
    if (md) navigator.clipboard?.writeText($("#md").textContent).then(() => flash(md, "Copied"));
  });

  // Outline: highlight the section in view
  const links = $$(".outline a");
  if (links.length && "IntersectionObserver" in window) {
    const byId = new Map(links.map(a => [a.dataset.id, a]));
    let current;
    const io = new IntersectionObserver(entries => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        const a = byId.get(e.target.id);
        if (!a || a === current) continue;
        current?.classList.remove("on");
        a.classList.add("on");
        current = a;
        const box = a.closest(".outline");
        if (box && (a.offsetTop < box.scrollTop || a.offsetTop > box.scrollTop + box.clientHeight - 40)) {
          box.scrollTo({ top: a.offsetTop - box.clientHeight / 3 });
        }
      }
    }, { rootMargin: "-80px 0px -70% 0px" });
    byId.forEach((_, id) => { const el = document.getElementById(id); el && io.observe(el); });
  }

  // Search
  const dialog = $(".finder"), input = $(".finder input"), list = $(".finder .results");
  const index = window.INCOG_INDEX || [];
  let hits = [], sel = 0;
  const esc = t => t.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  function score(item, words) {
    const t = item.t.toLowerCase(), s = item.s.toLowerCase();
    let n = 0;
    for (const w of words) {
      if (t.startsWith(w) || t.includes(" " + w)) n += 3;
      else if (t.includes(w)) n += 2;
      else if (s.includes(w)) n += 1;
      else return 0;
    }
    return n + (item.g === "Page" ? 1 : 0);
  }
  function draw() {
    const q = input.value.trim().toLowerCase();
    const words = q.split(/\s+/).filter(Boolean);
    hits = words.length
      ? index.map(i => [score(i, words), i]).filter(([n]) => n).sort((a, b) => b[0] - a[0]).slice(0, 40).map(([, i]) => i)
      : index.filter(i => i.g === "Page");
    sel = 0;
    list.innerHTML = hits.length
      ? hits.map((h, n) => `<li role="option" aria-selected="${n === 0}"><a href="${h.u}"><b>${esc(h.t)}</b><small>${esc(h.g === "Page" ? h.s : h.s)}</small></a></li>`).join("")
      : `<li class="empty">No results for “${esc(input.value)}”</li>`;
  }
  function move(d) {
    const items = $$("li[role=option]", list);
    if (!items.length) return;
    items[sel]?.setAttribute("aria-selected", "false");
    sel = (sel + d + items.length) % items.length;
    items[sel].setAttribute("aria-selected", "true");
    items[sel].scrollIntoView({ block: "nearest" });
  }
  function open() {
    if (!dialog || dialog.open) return;
    dialog.showModal();
    input.value = "";
    draw();
    input.focus();
  }
  $(".search")?.addEventListener("click", open);
  document.addEventListener("keydown", e => {
    if ((e.key === "k" && (e.metaKey || e.ctrlKey)) || (e.key === "/" && !/input|textarea/i.test(document.activeElement.tagName))) {
      e.preventDefault();
      open();
    }
  });
  input?.addEventListener("input", draw);
  input?.addEventListener("keydown", e => {
    if (e.key === "ArrowDown") { e.preventDefault(); move(1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); move(-1); }
    else if (e.key === "Enter") {
      e.preventDefault();
      const h = hits[sel];
      if (h) { dialog.close(); location.href = h.u; }
    }
  });
  list?.addEventListener("click", e => { if (e.target.closest("a")) dialog.close(); });
  dialog?.addEventListener("click", e => { if (e.target === dialog) dialog.close(); });
})();

// Other open Incog tabs follow a theme change.
addEventListener("storage", e => {
  if (e.key === "incog-theme" && e.newValue) document.documentElement.dataset.theme = e.newValue;
});
