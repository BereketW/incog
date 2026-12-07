#!/usr/bin/env python3
"""Build the documentation pages of the website from the markdown in the repo.

    ./scripts/gen-site-docs.py        (also run by scripts/gen-cli-docs.sh)

Every page shares one shell: a top bar, a sidebar listing all pages with
search (Ctrl/Cmd+K), the page itself, and an "On this page" outline. Pages
are rendered to HTML here, so they load without JavaScript; the script in
site/docs.js only adds search, the outline highlight, copy buttons and the
theme switch. The command reference turns each `--help` text into usage,
argument and option tables.
"""
from __future__ import annotations

import html
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
REPO = "https://github.com/BereketW/incog"
BLOB = REPO + "/blob/main/"

# (group, [(file in repo, page, sidebar title, description)])
NAV = [
    ("Get started", [
        ("docs/user/install.md", "install.html", "Install", "Packages, the install script, and building from source."),
        ("docs/user/guide.md", "docs.html", "Guide", "Sessions, profiles, policies, shells, secrets and integrations: how they work and the commands for each."),
    ]),
    ("Reference", [
        ("docs/user/cli.md", "cli.html", "Commands", "Every command and option, as printed by `--help`. Also installed as man pages: `man incog`, `man incog-run`, `man incog-profile-create` and so on."),
        ("docs/user/compatibility.md", "compatibility.html", "Compatibility", "Shells, terminals, distributions and programs that build their own sandbox."),
        ("docs/user/troubleshooting.md", "troubleshooting.html", "Troubleshooting", "Common errors and what to do about them."),
    ]),
    ("Security", [
        ("docs/user/security-model.md", "security.html", "Security model", "What a session can and cannot reach, per policy, what survives it, and what happens on a crash. Measured, and checkable on your machine."),
        ("docs/user/threat-model.md", "threat-model.html", "Threat model", "What Incog defends against, and what it does not."),
    ]),
    ("Project", [
        ("CHANGELOG.md", "changelog.html", "Changelog", "Every release, newest first."),
    ]),
]
PAGES = [p for _, items in NAV for p in items]

# What search results and link previews show: (title, description). The
# sidebar title and the line under the heading stay short; these say what the
# page is about to someone who has not heard of Incog.
SEO = {
    "install.html": ("Install Incog on Linux: apt, AUR or a one-line script",
                     "Install Incog on Debian and Ubuntu from the signed APT repository, on Arch from the AUR, or anywhere with a prebuilt release, cargo install or a source build."),
    "docs.html": ("Incog guide: sessions, profiles and sandbox policies",
                  "How Incog's incognito sessions, profiles and sandbox policies work on Linux, with the commands for shells, secrets, git identities and AI coding agents."),
    "cli.html": ("Incog command reference: every command and option",
                 "Every incog command and option as printed by --help: run, profile, policy, sessions, inspect, doctor, recover and more. Also installed as man pages."),
    "compatibility.html": ("Incog compatibility: shells, terminals and distros",
                           "Which shells, terminals and Linux distributions Incog works with, and how it behaves with Docker, Podman, Flatpak and other programs that sandbox themselves."),
    "troubleshooting.html": ("Troubleshooting Incog: common errors and fixes",
                             "Fixes for common Incog errors: Bubblewrap missing, user namespaces off, AppArmor limits on Ubuntu, Landlock or seccomp unsupported, and locked profiles."),
    "security.html": ("Incog security model: what a sandboxed session can reach",
                      "What an Incog session can and cannot read, write and connect to under each policy, what survives it, and how to check all of it on your own machine."),
    "threat-model.html": ("Incog threat model: what the sandbox does not stop",
                          "What Incog defends against and what it does not: kernel exploits, the writable project directory, and when to use a virtual machine instead."),
    "changelog.html": ("Incog changelog: every release, newest first",
                       "What changed in each Incog release, newest first: new features, fixes, and packaging for Debian, Ubuntu, Arch and Nix."),
}
GROUP_OF = {page: group for group, items in NAV for _, page, _, _ in items}
PAGE_OF_FILE = {f: page for f, page, _, _ in PAGES}


ORIGIN = "https://incog.bereketw.me"


def write_crawler_files() -> None:
    """sitemap.xml and robots.txt: every page, at its clean URL."""
    import subprocess

    def changed(path: str) -> str:
        # The day the page's source last changed, from git.
        out = subprocess.run(["git", "log", "-1", "--format=%cs", "--", path], cwd=ROOT, capture_output=True, text=True)
        return out.stdout.strip()

    urls = [(ORIGIN + "/", changed("site/index.html"))]
    urls += [(f"{ORIGIN}/{page_url(page)}", changed(src)) for src, page, _, _ in PAGES]
    body = "".join(
        f"  <url><loc>{u}</loc>{f'<lastmod>{d}</lastmod>' if d else ''}</url>\n" for u, d in urls
    )
    (SITE / "sitemap.xml").write_text(
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        f'<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{body}</urlset>\n'
    )
    (SITE / "robots.txt").write_text(f"User-agent: *\nAllow: /\n\nSitemap: {ORIGIN}/sitemap.xml\n")
    print("wrote site/sitemap.xml, site/robots.txt")


def page_url(page: str) -> str:
    """The address of a page: its file name without `.html` (the site is
    served with clean URLs; `docs.html` redirects to `docs`)."""
    return page[:-5] if page.endswith(".html") else page


def version() -> str:
    m = re.search(r'^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text(), re.M)
    return m.group(1) if m else ""


# ------------------------------------------------------------------ markdown

def slugify(text: str) -> str:
    t = re.sub(r"<[^>]+>", "", text).lower()
    t = re.sub(r"[`*]", "", t)
    t = re.sub(r"[^\w\s-]", "", t).strip()
    return re.sub(r"\s", "-", t)


def link_target(url: str, src: str) -> str:
    """Relative links in the markdown point at files in the repo."""
    if re.match(r"^(https?:|mailto:)", url) or url.startswith("#"):
        return url
    path, _, frag = url.partition("#")
    base = Path(src).parent
    parts: list[str] = []
    for p in (str(base / path) if path else src).split("/"):
        if p == "..":
            parts and parts.pop()
        elif p not in (".", ""):
            parts.append(p)
    full = "/".join(parts)
    local = PAGE_OF_FILE.get(full)
    if local:
        return page_url(local) + (f"#{frag}" if frag else "")
    return BLOB + full + (f"#{frag}" if frag else "")


def inline(text: str, src: str) -> str:
    codes: list[str] = []

    def keep(m: re.Match) -> str:
        codes.append(f"<code>{html.escape(m.group(1))}</code>")
        return f"\x00{len(codes) - 1}\x00"

    t = re.sub(r"`([^`]+)`", keep, text)
    t = html.escape(t, quote=False)
    t = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", t)
    t = re.sub(r"(^|[\s(])\*([^*\s][^*]*)\*(?=[\s.,;:)]|$)", r"\1<em>\2</em>", t)
    t = re.sub(
        r"\[([^\]]+)\]\(([^)\s]+)\)",
        lambda m: f'<a href="{html.escape(link_target(html.unescape(m.group(2)), src))}">{m.group(1)}</a>',
        t,
    )
    t = re.sub(r"(?<![\"'>=])(https?://[^\s<)]+[^\s<).,])", r'<a href="\1">\1</a>', t)
    return re.sub(r"\x00(\d+)\x00", lambda m: codes[int(m.group(1))], t)


STATUS = {"blocked": "ok", "open": "open"}


def cell(raw: str, src: str) -> str:
    t = raw.strip()
    bare = t.replace("**", "")
    if bare in STATUS:
        hard = " hard" if bare == "open" and t != bare else ""
        return f'<span class="chip {STATUS[bare]}{hard}">{bare}</span>'
    return inline(t, src)


def table(rows: list[str], src: str) -> str:
    def split(r: str) -> list[str]:
        return re.sub(r"^\||\|$", "", r.strip()).split("|")

    head, body = split(rows[0]), [split(r) for r in rows[2:]]
    status = any(c.strip().replace("**", "") in STATUS for r in body for c in r)
    legend = (
        '<p class="legend"><span><span class="chip ok">blocked</span>the session tried and failed</span>'
        '<span><span class="chip open">open</span>allowed by this policy</span>'
        '<span><span class="chip open hard">open</span>open, and worth knowing</span></p>'
        if status else ""
    )
    th = "".join(f"<th>{inline(c.strip(), src)}</th>" for c in head)
    trs = "".join("<tr>" + "".join(f"<td>{cell(c, src)}</td>" for c in r) + "</tr>" for r in body)
    cls = " status" if status else ""
    return f'{legend}<div class="table{cls}"><table><thead><tr>{th}</tr></thead><tbody>{trs}</tbody></table></div>'


def code_block(code: str, lang: str = "", label: str = "") -> str:
    label = label or ("Terminal" if lang in ("", "bash", "sh", "console") else lang.upper() if lang == "toml" else lang)
    icon = '<svg viewBox="0 0 256 256" aria-hidden="true"><path d="M117.31,134l-72,64a8,8,0,1,1-10.63-12L100,128,34.69,70A8,8,0,1,1,45.32,58l72,64a8,8,0,0,1,0,12ZM216,184H120a8,8,0,0,0,0,16h96a8,8,0,0,0,0-16Z"/></svg>' if label == "Terminal" else ""
    return (
        f'<figure class="code"><figcaption>{icon}<span>{html.escape(label)}</span>'
        '<button class="copy" type="button" aria-label="Copy"><svg viewBox="0 0 256 256" aria-hidden="true"><path d="M216,32H88a8,8,0,0,0-8,8V80H40a8,8,0,0,0-8,8V216a8,8,0,0,0,8,8H168a8,8,0,0,0,8-8V176h40a8,8,0,0,0,8-8V40A8,8,0,0,0,216,32ZM160,208H48V96H160Zm48-48H176V88a8,8,0,0,0-8-8H96V48H208Z"/></svg></button></figcaption>'
        f"<pre><code>{html.escape(code)}</code></pre></figure>"
    )


def blocks(md: str, src: str, toc: list) -> str:
    lines = md.split("\n")
    out: list[str] = []
    i = 0
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            i += 1
            continue
        if line.startswith("```"):
            lang = line[3:].strip()
            code = []
            i += 1
            while i < len(lines) and not lines[i].startswith("```"):
                code.append(lines[i])
                i += 1
            i += 1
            out.append(code_block("\n".join(code), lang))
        elif m := re.match(r"^(#{2,4}) (.*)$", line):
            level, title = len(m.group(1)), m.group(2).strip()
            sid = slugify(inline(title, src))
            if level <= 3:
                toc.append((level, sid, inline(title, src)))
            out.append(
                f'<h{level} id="{sid}"><a class="anchor" href="#{sid}" aria-hidden="true">#</a>{inline(title, src)}</h{level}>'
            )
            i += 1
        elif line.startswith("|"):
            rows = []
            while i < len(lines) and lines[i].startswith("|"):
                rows.append(lines[i])
                i += 1
            out.append(table(rows, src))
        elif re.match(r"^(\d+\.|[-*]) ", line):
            ordered = bool(re.match(r"^\d+\.", line))
            items: list[str] = []
            while i < len(lines) and (re.match(r"^(\d+\.|[-*]) ", lines[i]) or re.match(r"^\s{2,}\S", lines[i])):
                if re.match(r"^\s{2,}\S", lines[i]) and items:
                    items[-1] += " " + lines[i].strip()
                else:
                    items.append(re.sub(r"^(\d+\.|[-*]) ", "", lines[i]))
                i += 1
            tag = "ol" if ordered else "ul"
            out.append(f"<{tag}>" + "".join(f"<li>{inline(x, src)}</li>" for x in items) + f"</{tag}>")
        else:
            para = []
            while i < len(lines) and lines[i].strip() and not re.match(r"^(#|\||```|(\d+\.|[-*]) )", lines[i]):
                para.append(lines[i].strip())
                i += 1
            out.append(f"<p>{inline(' '.join(para), src)}</p>")
    return "\n".join(out)


# ------------------------------------------------------------- --help pages

def help_to_html(text: str, src: str, known: set[str], cmd: str) -> str:
    """One `incog X --help` text as description, usage and option tables."""
    lines = text.split("\n")
    out: list[str] = []
    i = 0
    desc: list[str] = []
    while i < len(lines) and not lines[i].startswith("Usage:"):
        desc.append(lines[i])
        i += 1
    paras = [p.strip().replace("\n", " ") for p in "\n".join(desc).split("\n\n") if p.strip()]
    for n, p in enumerate(paras):
        out.append(f'<p class="{"about" if n == 0 else ""}">{inline(p, src)}</p>')
    if i < len(lines):
        out.append(code_block(lines[i][len("Usage: "):].strip(), label="Usage"))
        i += 1
    while i < len(lines):
        line = lines[i]
        m = re.match(r"^([A-Z][A-Za-z ]+):$", line)
        if not m:
            if line.strip():
                rest = []
                while i < len(lines) and not re.match(r"^([A-Z][A-Za-z ]+):$", lines[i]):
                    rest.append(lines[i])
                    i += 1
                body = "\n".join(rest).strip()
                if body:
                    out.append(f"<p>{inline(' '.join(body.split()), src)}</p>")
                continue
            i += 1
            continue
        section = m.group(1)
        i += 1
        body = []
        # Entries are indented; text at column 0 (an after_help footer) ends the section.
        while i < len(lines) and not re.match(r"^([A-Z][A-Za-z ]+):$", lines[i]):
            if lines[i].strip() and not lines[i][0].isspace():
                break
            body.append(lines[i])
            i += 1
        while body and not body[-1].strip():
            body.pop()
        if section == "Examples":
            out.append(f'<h3 class="sub">{section}</h3>')
            out.append(code_block("\n".join(b.strip() for b in body if b.strip())))
            continue
        rows = parse_rows(body)
        if not rows:
            continue
        out.append(f'<h3 class="sub">{section}</h3>')
        trs = []
        for name, help_text in rows:
            label = html.escape(name)
            if section == "Commands" and name != "help":
                target = slugify(f"{cmd} {name}")
                if target in known:
                    label = f'<a href="#{target}">{label}</a>'
            default = ""
            dm = re.search(r"\s*\[(default|possible values): ([^\]]+)\]\s*$", help_text)
            if dm:
                help_text = help_text[: dm.start()]
                default = f'<span class="default">{html.escape(dm.group(1))}: <code>{html.escape(dm.group(2))}</code></span>'
            trs.append(f"<tr><td><code>{label}</code></td><td>{inline(help_text, src)}{default}</td></tr>")
        out.append(f'<div class="table opts"><table><tbody>{"".join(trs)}</tbody></table></div>')
    return "\n".join(out)


def parse_rows(body: list[str]) -> list[tuple[str, str]]:
    """clap's short format (`  -x, --xx <V>  Help`) and long format (flag on
    its own line, help indented below it, blank lines between entries)."""
    rows: list[list[str]] = []
    for line in body:
        if not line.strip():
            continue
        indent = len(line) - len(line.lstrip())
        stripped = line.strip()
        is_entry = indent <= 6 and (stripped.startswith("-") or stripped.startswith("<") or indent == 2)
        if is_entry:
            parts = re.split(r"\s{2,}", stripped, maxsplit=1)
            rows.append([parts[0], parts[1] if len(parts) > 1 else ""])
        elif rows:
            rows[-1][1] = (rows[-1][1] + " " + stripped).strip()
    return [(a, b) for a, b in rows]


def cli_body(md: str, src: str, toc: list) -> str:
    """docs/user/cli.md: an intro, then `## \\`incog X\\`` + a ```text help block."""
    # The intro says what the page description already says.
    _intro, *chunks = re.split(r"^## ", md, flags=re.M)
    out: list[str] = []
    known = set()
    parsed = []
    for chunk in chunks:
        title = chunk.split("\n", 1)[0].strip()
        cmd = title.strip("`")
        known.add(slugify(cmd))
        m = re.search(r"```text\n(.*?)\n```", chunk, re.S)
        parsed.append((cmd, m.group(1) if m else ""))
    for cmd, help_text in parsed:
        sid = slugify(cmd)
        short = cmd[len("incog "):] if cmd.startswith("incog ") else cmd
        toc.append((2 if cmd.count(" ") <= 1 else 3, sid, f"<code>{html.escape(short)}</code>"))
        out.append(
            f'<section class="command"><h2 id="{sid}"><a class="anchor" href="#{sid}" aria-hidden="true">#</a>'
            f"<code>{html.escape(cmd)}</code></h2>{help_to_html(help_text, src, known, cmd)}</section>"
        )
    return "\n".join(out)


# ----------------------------------------------------------------- changelog

KIND = {"Added": "add", "Changed": "chg", "Fixed": "fix", "Security": "sec", "Removed": "chg", "Deprecated": "chg"}


def changelog_body(md: str, src: str, toc: list) -> str:
    """CHANGELOG.md: `## 0.1.10 — 2026-12-06` per release, `### Added` etc."""
    scratch: list = []
    body = blocks(md, src, scratch)

    def release(m: re.Match) -> str:
        ver, date = m.group(2), m.group(3)
        rid = "v" + ver
        toc.append((2, rid, rid))
        return (
            f'<h2 id="{rid}" class="release"><a class="anchor" href="#{rid}" aria-hidden="true">#</a>'
            f'{rid}<span class="date">{date}</span></h2>'
        )

    body = re.sub(
        r'<h2 id="([^"]*)"><a class="anchor"[^>]*>#</a>(\d[\w.]*) — (\d{4}-\d{2}-\d{2})</h2>',
        release,
        body,
    )
    for kind, cls in KIND.items():
        body = re.sub(
            rf'<h3 id="[^"]*"><a class="anchor"[^>]*>#</a>{kind}</h3>',
            f'<h3 class="kind {cls}">{kind}</h3>',
            body,
        )
    return body


# --------------------------------------------------------------------- shell

ICONS = {
    "Get started": '<path d="M221.66,133.66l-72,72a8,8,0,0,1-11.32-11.32L196.69,136H40a8,8,0,0,1,0-16H196.69L138.34,61.66a8,8,0,0,1,11.32-11.32l72,72A8,8,0,0,1,221.66,133.66Z"/>',
    "Reference": '<path d="M88,64a8,8,0,0,1,8-8H216a8,8,0,0,1,0,16H96A8,8,0,0,1,88,64Zm128,56H96a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Zm0,64H96a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16ZM56,56H40a8,8,0,0,0,0,16H56a8,8,0,0,0,0-16Zm0,64H40a8,8,0,0,0,0,16H56a8,8,0,0,0,0-16Zm0,64H40a8,8,0,0,0,0,16H56a8,8,0,0,0,0-16Z"/>',
    "Security": '<path d="M208,40H48A16,16,0,0,0,32,56v56c0,52.72,25.52,84.67,46.93,102.19,23.06,18.86,46,25.27,47,25.53a8,8,0,0,0,4.2,0c1-.26,23.91-6.67,47-25.53C198.48,196.67,224,164.72,224,112V56A16,16,0,0,0,208,40Zm0,72c0,37.07-13.66,67.16-40.6,89.42A129.3,129.3,0,0,1,128,223.62a128.25,128.25,0,0,1-38.92-21.81C61.82,179.51,48,149.3,48,112l0-56,160,0Z"/>',
    "Project": '<path d="M136,80v43.47l36.12,21.67a8,8,0,0,1-8.24,13.72l-40-24A8,8,0,0,1,120,128V80a8,8,0,0,1,16,0Zm-8-48A95.44,95.44,0,0,0,60.08,60.15C52.81,67.51,46.35,74.59,40,82V64a8,8,0,0,0-16,0v40a8,8,0,0,0,8,8H72a8,8,0,0,0,0-16H49c7.15-8.42,14.27-16.35,22.39-24.57a80,80,0,1,1,1.66,114.75,8,8,0,1,0-11,11.64A96,96,0,1,0,128,32Z"/>',
}
LOGO = (
    '<svg viewBox="0 0 256 256" aria-hidden="true"><path d="M256,120a8,8,0,0,1-8,8H8a8,8,0,0,1,0-16H35.92l47.5-65.41a16,16,0,0,1,25.31-.72l12.85,14.9.2.23a7.95,7.95,0,0,0,12.44,0l.2-.23,12.85-14.9a16,16,0,0,1,25.31.72L220.08,112H248A8,8,0,0,1,256,120Z"/>'
    '<path d="M180,144a36,36,0,0,0-35.77,32H111.77a36,36,0,1,0-1.83,16h36.12A36,36,0,1,0,180,144Z"/></svg>'
)
FAVICON = (
    "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256'%3E%3Crect width='256' height='256' rx='56' fill='%23ff8700'/%3E"
    "%3Cg transform='translate(48 44) scale(0.625)' fill='%23141416'%3E%3Cpath d='M256,120a8,8,0,0,1-8,8H8a8,8,0,0,1,0-16H35.92l47.5-65.41a16,16,0,0,1,25.31-.72l12.85,14.9.2.23a7.95,7.95,0,0,0,12.44,0l.2-.23,12.85-14.9a16,16,0,0,1,25.31.72L220.08,112H248A8,8,0,0,1,256,120Z'/%3E"
    "%3Cpath d='M180,144a36,36,0,0,0-35.77,32H111.77a36,36,0,1,0-1.83,16h36.12A36,36,0,1,0,180,144Z'/%3E%3C/g%3E%3C/svg%3E"
)
TABS = [("Docs", "docs.html", {"install.html", "docs.html", "compatibility.html", "troubleshooting.html"}),
        ("Commands", "cli.html", {"cli.html"}),
        ("Security", "security.html", {"security.html", "threat-model.html"}),
        ("Changelog", "changelog.html", {"changelog.html"})]


def sidebar(current: str) -> str:
    groups = []
    for group, items in NAV:
        links = "".join(
            f'<a href="{page_url(page)}"{" aria-current=\"page\"" if page == current else ""}>{html.escape(title)}</a>'
            for _, page, title, _ in items
        )
        is_open = " open" if any(page == current for _, page, _, _ in items) or group in ("Get started", "Reference") else ""
        groups.append(
            f'<details class="group"{is_open}><summary><svg viewBox="0 0 256 256" aria-hidden="true">{ICONS[group]}</svg>'
            f'<span>{group}</span><svg class="chev" viewBox="0 0 256 256" aria-hidden="true"><path d="M213.66,101.66l-80,80a8,8,0,0,1-11.32,0l-80-80A8,8,0,0,1,53.66,90.34L128,164.69l74.34-74.35a8,8,0,0,1,11.32,11.32Z"/></svg></summary>'
            f'<div class="links">{links}</div></details>'
        )
    return "".join(groups)


def page_html(src: str, page: str, title: str, desc: str, body: str, toc: list, index: list) -> str:
    v = version()
    tabs = "".join(
        f'<a href="{page_url(href)}"{" class=\"on\"" if page in pages else ""}>{name}</a>' for name, href, pages in TABS
    )
    def plain(label: str) -> str:
        # Links can't nest inside the outline's links; keep their text.
        return re.sub(r"</?a\b[^>]*>", "", label)

    toc_html = "".join(
        f'<a href="#{sid}" data-id="{sid}" class="l{lvl}">{plain(label)}</a>' for lvl, sid, label in toc
    )
    order = [p for _, p, _, _ in PAGES]
    n = order.index(page)
    prev_next = ""
    for k, cls, word in ((n - 1, "prev", "Previous"), (n + 1, "next", "Next")):
        if 0 <= k < len(PAGES):
            _, p, t, _ = PAGES[k]
            prev_next += f'<a class="{cls}" href="{page_url(p)}"><small>{word}</small><span>{html.escape(t)}</span></a>'
        else:
            prev_next += "<span></span>"
    seo_title, seo_desc = SEO[page]
    url = f"{ORIGIN}/{page_url(page)}"
    for label, text, limit in (("title", seo_title, 60), ("description", seo_desc, 160)):
        if len(text) > limit:
            sys.exit(f"{page}: SEO {label} is {len(text)} characters, over {limit}")
    crumbs = [("Incog", ORIGIN + "/"), ("Docs", ORIGIN + "/docs"), (title, url)]
    if page == "docs.html":
        crumbs = [crumbs[0], crumbs[2]]
    ld = json.dumps({"@context": "https://schema.org", "@graph": [
        {"@type": "TechArticle", "headline": seo_title, "description": seo_desc, "url": url,
         "inLanguage": "en", "articleSection": GROUP_OF[page],
         "isPartOf": {"@type": "WebSite", "name": "Incog", "url": ORIGIN + "/"},
         "about": {"@type": "SoftwareApplication", "name": "Incog", "operatingSystem": "Linux",
                   "applicationCategory": "SecurityApplication"},
         "author": {"@type": "Person", "name": "Bereket Wolde", "url": "https://github.com/BereketW"}},
        {"@type": "BreadcrumbList", "itemListElement": [
            {"@type": "ListItem", "position": i, "name": n, "item": u} for i, (n, u) in enumerate(crumbs, 1)]},
    ]}, separators=(",", ":")).replace("</", "<\\/")
    raw = (ROOT / src).read_text()
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(seo_title)}</title>
<meta name="description" content="{html.escape(seo_desc)}">
<link rel="canonical" href="{url}">
<meta property="og:type" content="article">
<meta property="og:site_name" content="Incog">
<meta property="og:title" content="{html.escape(seo_title)}">
<meta property="og:description" content="{html.escape(seo_desc)}">
<meta property="og:url" content="{url}">
<meta property="og:image" content="{ORIGIN}/og.png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="Incog: incognito mode for your terminal">
<meta name="twitter:card" content="summary_large_image">
<script type="application/ld+json">{ld}</script>
<link rel="icon" href="{FAVICON}">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Schibsted+Grotesk:wght@400;500;600;700&family=JetBrains+Mono:wght@400;500&display=swap" rel="stylesheet">
<link rel="stylesheet" href="tokens.css">
<link rel="stylesheet" href="docs.css">
<script>document.documentElement.dataset.theme=localStorage.getItem("incog-theme")||(matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light")</script>
</head>
<body>
<a class="skip" href="#content">Skip to content</a>
<header class="top">
  <a class="brand" href="./"><span class="mark">{LOGO}</span><span>Incog</span></a>
  <nav class="tabs" aria-label="Sections">{tabs}</nav>
  <a class="gh" href="{REPO}" aria-label="Incog on GitHub"><svg viewBox="0 0 256 256" aria-hidden="true"><path d="M208.31,75.68A59.78,59.78,0,0,0,202.93,28,8,8,0,0,0,196,24a59.75,59.75,0,0,0-48,24H124A59.75,59.75,0,0,0,76,24a8,8,0,0,0-6.93,4,59.78,59.78,0,0,0-5.38,47.68A58.14,58.14,0,0,0,56,104v8a56.06,56.06,0,0,0,48.44,55.47A39.8,39.8,0,0,0,96,192v8H72a24,24,0,0,1-24-24A40,40,0,0,0,8,136a8,8,0,0,0,0,16,24,24,0,0,1,24,24,40,40,0,0,0,40,40H96v16a8,8,0,0,0,16,0V192a24,24,0,0,1,48,0v40a8,8,0,0,0,16,0V192a39.8,39.8,0,0,0-8.44-24.53A56.06,56.06,0,0,0,216,112v-8A58.14,58.14,0,0,0,208.31,75.68ZM200,112a40,40,0,0,1-40,40H112a40,40,0,0,1-40-40v-8a41.74,41.74,0,0,1,6.9-22.48A8,8,0,0,0,80,73.83a43.81,43.81,0,0,1,.79-33.58,43.88,43.88,0,0,1,32.32,20.06A8,8,0,0,0,119.82,64h32.35a8,8,0,0,0,6.74-3.69,43.87,43.87,0,0,1,32.32-20.06A43.81,43.81,0,0,1,192,73.83a8.09,8.09,0,0,0,1,7.65A41.72,41.72,0,0,1,200,104Z"/></svg></a>
  <a class="cta" href="./#start">Install</a>
  <button class="menu" type="button" aria-label="Open navigation" aria-expanded="false"><svg viewBox="0 0 256 256" aria-hidden="true"><path d="M224,128a8,8,0,0,1-8,8H40a8,8,0,0,1,0-16H216A8,8,0,0,1,224,128ZM40,72H216a8,8,0,0,0,0-16H40a8,8,0,0,0,0,16ZM216,184H40a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Z"/></svg></button>
</header>
<div class="frame">
<aside class="side" aria-label="Documentation">
  <div class="ver"><span>Latest version</span><b>v{v}</b></div>
  <button class="search" type="button"><svg viewBox="0 0 256 256" aria-hidden="true"><path d="M229.66,218.34l-50.07-50.06a88.11,88.11,0,1,0-11.31,11.31l50.06,50.07a8,8,0,0,0,11.32-11.32ZM40,112a72,72,0,1,1,72,72A72.08,72.08,0,0,1,40,112Z"/></svg><span>Search</span><kbd>⌘K</kbd></button>
  <nav class="nav">{sidebar(page)}</nav>
  <div class="side-foot"><a href="{REPO}">GitHub</a><button class="theme" type="button" aria-label="Switch light or dark theme"><svg class="sun" viewBox="0 0 256 256" aria-hidden="true"><path d="M120,40V16a8,8,0,0,1,16,0V40a8,8,0,0,1-16,0Zm72,88a64,64,0,1,1-64-64A64.07,64.07,0,0,1,192,128Zm-16,0a48,48,0,1,0-48,48A48.05,48.05,0,0,0,176,128ZM58.34,69.66A8,8,0,0,0,69.66,58.34l-16-16A8,8,0,0,0,42.34,53.66Zm0,116.68-16,16a8,8,0,0,0,11.32,11.32l16-16a8,8,0,0,0-11.32-11.32ZM192,72a8,8,0,0,0,5.66-2.34l16-16a8,8,0,0,0-11.32-11.32l-16,16A8,8,0,0,0,192,72Zm5.66,114.34a8,8,0,0,0-11.32,11.32l16,16a8,8,0,0,0,11.32-11.32ZM48,128a8,8,0,0,0-8-8H16a8,8,0,0,0,0,16H40A8,8,0,0,0,48,128Zm80,80a8,8,0,0,0-8,8v24a8,8,0,0,0,16,0V216A8,8,0,0,0,128,208Zm112-88H216a8,8,0,0,0,0,16h24a8,8,0,0,0,0-16Z"/></svg><svg class="moon" viewBox="0 0 256 256" aria-hidden="true"><path d="M233.54,142.23a8,8,0,0,0-8-2,88.08,88.08,0,0,1-109.8-109.8,8,8,0,0,0-10-10,104.84,104.84,0,0,0-52.91,37A104,104,0,0,0,136,224a103.09,103.09,0,0,0,62.52-20.88,104.84,104.84,0,0,0,37-52.91A8,8,0,0,0,233.54,142.23ZM188.9,190.34A88,88,0,0,1,65.66,67.11a89,89,0,0,1,31.4-26A106,106,0,0,0,96,56,104.11,104.11,0,0,0,200,160a106,106,0,0,0,14.92-1.06A89,89,0,0,1,188.9,190.34Z"/></svg></button></div>
</aside>
<main id="content">
  <article class="doc">
    <div class="head">
      <div><h1>{html.escape(title)}</h1><p class="desc">{inline(desc, src)}</p></div>
      <div class="actions">
        <button class="copy-md" type="button"><svg viewBox="0 0 256 256" aria-hidden="true"><path d="M216,32H88a8,8,0,0,0-8,8V80H40a8,8,0,0,0-8,8V216a8,8,0,0,0,8,8H168a8,8,0,0,0,8-8V176h40a8,8,0,0,0,8-8V40A8,8,0,0,0,216,32ZM160,208H48V96H160Zm48-48H176V88a8,8,0,0,0-8-8H96V48H208Z"/></svg><span>Copy markdown</span></button>
        <a href="{BLOB}{src}"><span>GitHub</span><span aria-hidden="true">↗</span></a>
      </div>
    </div>
    <div class="prose">
{body}
    </div>
    <nav class="pager" aria-label="Pages">{prev_next}</nav>
    <p class="edit"><a href="{REPO}/edit/main/{src}">Edit this page on GitHub</a> · This site counts page views without cookies or personal data.</p>
  </article>
  <aside class="outline" aria-label="On this page">
    <p><svg viewBox="0 0 256 256" aria-hidden="true"><path d="M88,64a8,8,0,0,1,8-8H216a8,8,0,0,1,0,16H96A8,8,0,0,1,88,64Zm128,56H96a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16Zm0,64H96a8,8,0,0,0,0,16H216a8,8,0,0,0,0-16ZM56,56H40a8,8,0,0,0,0,16H56a8,8,0,0,0,0-16Zm0,64H40a8,8,0,0,0,0,16H56a8,8,0,0,0,0-16Zm0,64H40a8,8,0,0,0,0,16H56a8,8,0,0,0,0-16Z"/></svg>On this page</p>
    <nav>{toc_html}</nav>
  </aside>
</main>
</div>
<dialog class="finder" aria-label="Search the docs"><form method="dialog"><div class="field"><svg viewBox="0 0 256 256" aria-hidden="true"><path d="M229.66,218.34l-50.07-50.06a88.11,88.11,0,1,0-11.31,11.31l50.06,50.07a8,8,0,0,0,11.32-11.32ZM40,112a72,72,0,1,1,72,72A72.08,72.08,0,0,1,40,112Z"/></svg><input type="search" placeholder="Search commands, options and topics" autocomplete="off" spellcheck="false"><kbd>Esc</kbd></div><ul class="results" role="listbox"></ul></form></dialog>
<script type="text/plain" id="md">{html.escape(raw)}</script>
<script>window.INCOG_INDEX={json.dumps(index, separators=(",", ":"))}</script>
<script src="docs.js" defer></script>
<!-- Page-view counts with Vercel Web Analytics: no cookies, no personal data, served from this domain. -->
<script>window.va = window.va || function () {{ (window.vaq = window.vaq || []).push(arguments); }};</script>
<script defer src="/_vercel/insights/script.js"></script>
</body>
</html>
"""


def main() -> None:
    rendered = []
    for src, page, title, desc in PAGES:
        md = (ROOT / src).read_text()
        md = re.sub(r"^# .*\n", "", md, count=1)
        toc: list = []
        if page == "cli.html":
            body = cli_body(md, src, toc)
        elif page == "changelog.html":
            body = changelog_body(md, src, toc)
        else:
            body = blocks(md, src, toc)
        rendered.append((src, page, title, desc, body, toc))
    # Search index: every page, and every heading in it.
    index = []
    for _, page, title, desc, body, toc in rendered:
        index.append({"t": title, "u": page_url(page), "s": desc[:90], "g": "Page"})
        for _, sid, label in toc:
            text = re.sub(r"<[^>]+>", "", label)
            index.append({"t": html.unescape(text), "u": f"{page_url(page)}#{sid}", "s": title, "g": title})
    for src, page, title, desc, body, toc in rendered:
        (SITE / page).write_text(page_html(src, page, title, desc, body, toc, index))
        print(f"wrote site/{page}")
    write_crawler_files()


if __name__ == "__main__":
    if sys.version_info < (3, 8):
        sys.exit("needs Python 3.8+")
    main()
