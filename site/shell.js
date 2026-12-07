// The home page nav: floats, then docks with the mark going incognito; on
// narrow screens a hamburger opens the rest of the links; section highlight;
// scroll line.
(() => {
const nav = document.getElementById("nav");
if (!nav) return;
const $ = s => nav.querySelector(s);
const burger = $(".burger"), more = $(".more"), moreIn = $(".more-in"), ind = $(".ind");
const tools = $(".tools"), theme = $(".theme"), cta = $(".nav-cta");

theme?.addEventListener("click", () => {
  const root = document.documentElement, next = root.dataset.theme === "dark" ? "light" : "dark";
  root.dataset.theme = next;
  localStorage.setItem("incog-theme", next);
});

// Change state without animating into place.
const still = f => { nav.classList.add("still"); f(); nav.offsetWidth; requestAnimationFrame(() => requestAnimationFrame(() => nav.classList.remove("still"))); };

/* ---------- the hamburger ---------- */
// Below this width the rest of the links sit behind the hamburger, in a panel
// that opens downward. Above it they are all in the bar.
const panel = matchMedia("(max-width: 1100px)");
const phone = matchMedia("(max-width: 560px)");
const isOpen = () => nav.hasAttribute("data-open");
function setOpen(open, { focus = false } = {}) {
  nav.toggleAttribute("data-open", open);
  burger.setAttribute("aria-expanded", String(open));
  burger.setAttribute("aria-label", open ? "Fewer links" : "More links");
  // Tucked-away links must not be reachable by keyboard or screen reader.
  more.inert = !open && panel.matches;
  if (open) { place(); if (focus) moreIn.querySelector("a")?.focus(); }
}
burger.addEventListener("click", () => setOpen(!isOpen()));
addEventListener("keydown", e => {
  if (e.key === "Escape" && isOpen()) { setOpen(false); burger.focus(); }
});
document.addEventListener("click", e => {
  if (isOpen() && !nav.contains(e.target)) setOpen(false);
});
// In the panel a link takes you somewhere, so the panel gets out of the way.
moreIn.addEventListener("click", e => {
  if (e.target.closest("a") && panel.matches) setOpen(false);
});

// On phones the theme switch and Install live in the panel; elsewhere in the bar.
let foot = null;
function arrange() {
  if (phone.matches && !foot) {
    foot = document.createElement("div");
    foot.className = "more-foot";
    foot.append(theme, cta);
    moreIn.append(foot);
  } else if (!phone.matches && foot) {
    tools.append(theme, cta);
    foot.remove();
    foot = null;
  }
}
phone.addEventListener("change", arrange);
// Crossing between the bar and the panel starts closed either way.
panel.addEventListener("change", () => still(() => setOpen(false)));

/* ---------- floating at the top, docked once you scroll ---------- */
let state = "";
function setState(s) {
  if (s === state) return;
  state = s; nav.dataset.state = s;
}
let ticking = false;
function onScroll() {
  ticking = false;
  const max = document.documentElement.scrollHeight - innerHeight;
  nav.style.setProperty("--p", max > 0 ? Math.min(1, scrollY / max).toFixed(4) : 0);
  setState(scrollY > 8 ? "dock" : "float");
}
addEventListener("scroll", () => { if (!ticking) { ticking = true; requestAnimationFrame(onScroll); } }, { passive: true });

/* ---------- the highlight slides to the section you are reading ---------- */
const spy = [...moreIn.querySelectorAll("a[data-spy]")];
let active = null;
function place() {
  for (const a of moreIn.querySelectorAll("a")) {
    a.classList.toggle("on", a === active);
    if (a === active) a.setAttribute("aria-current", "true"); else a.removeAttribute("aria-current");
  }
  // The dot on the closed hamburger: you are in a section listed inside.
  nav.toggleAttribute("data-here", !!active);
  const show = active && !panel.matches;
  ind.classList.toggle("on", !!show);
  if (show) {
    ind.style.width = active.offsetWidth + "px";
    ind.style.transform = `translateX(${active.offsetLeft}px)`;
  }
}
if (spy.length && "IntersectionObserver" in window) {
  const seen = new Map();
  const io = new IntersectionObserver(es => {
    for (const e of es) seen.set(e.target.id, e.isIntersecting);
    const id = spy.map(a => a.dataset.spy).filter(id => seen.get(id)).pop();
    const next = spy.find(a => a.dataset.spy === id) || null;
    if (next !== active) { active = next; place(); }
  }, { rootMargin: "-40% 0px -55% 0px" });
  for (const a of spy) { const s = document.getElementById(a.dataset.spy); if (s) io.observe(s); }
}

// first paint
still(() => { arrange(); setOpen(false); onScroll(); });
addEventListener("resize", place);
})();

// Other open Incog tabs follow a theme change.
addEventListener("storage", e => {
  if (e.key === "incog-theme" && e.newValue) document.documentElement.dataset.theme = e.newValue;
});
