// The homepage nav: floats, then docks with the mark going incognito; section highlight; scroll line.
(() => {
const nav = document.getElementById("nav");
if (!nav) return;
nav.querySelector(".theme")?.addEventListener("click", () => {
  const root = document.documentElement, next = root.dataset.theme === "dark" ? "light" : "dark";
  root.dataset.theme = next;
  localStorage.setItem("incog-theme", next);
});
const brand = nav.querySelector(".brand"), links = nav.querySelector(".links"), ind = nav.querySelector(".ind");
const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;

/* ---------- the nav is as wide as its content, to the even pixel so it centres sharp ---------- */
function measure() {
  let w = Math.ceil(8 + brand.getBoundingClientRect().width + links.getBoundingClientRect().width + 8);
  w = Math.min(w + (w % 2), innerWidth - 16 - (innerWidth % 2));
  nav.style.setProperty("--tabw", w + "px");
  place();
}

/* ---------- floating at the top, docked once you scroll ---------- */
let state = "";
function setState(s) {
  if (s === state) return;
  state = s; nav.dataset.state = s;
  place();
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
const spy = [...links.querySelectorAll("a[data-spy]")];
let active = null;
function place() {
  for (const a of links.querySelectorAll("a")) a.classList.toggle("on", a === active);
  const show = active && active.offsetParent !== null;
  ind.classList.toggle("on", !!show);
  if (show) {
    const r = active.getBoundingClientRect(), l = links.getBoundingClientRect();
    ind.style.width = r.width + "px"; ind.style.transform = `translateX(${r.left - l.left}px)`;
  }
}
if (spy.length) {
  const seen = new Map();
  const io = new IntersectionObserver(es => {
    for (const e of es) seen.set(e.target.id, e.isIntersecting);
    const id = spy.map(a => a.dataset.spy).filter(id => seen.get(id)).pop();
    const next = spy.find(a => a.dataset.spy === id) || null;
    if (next !== active) { active = next; place(); }
  }, { rootMargin: "-40% 0px -55% 0px" });
  for (const a of spy) { const s = document.getElementById(a.dataset.spy); if (s) io.observe(s); }
}

// first paint, without animating into place
const still = f => { nav.classList.add("still"); f(); nav.offsetWidth; requestAnimationFrame(() => requestAnimationFrame(() => nav.classList.remove("still"))); };
still(() => { onScroll(); measure(); });
if (document.fonts && document.fonts.status !== "loaded") document.fonts.ready.then(() => still(measure));
addEventListener("resize", measure);
})();

// Other open Incog tabs follow a theme change.
addEventListener("storage", e => {
  if (e.key === "incog-theme" && e.newValue) document.documentElement.dataset.theme = e.newValue;
});
