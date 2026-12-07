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
PAGE_OF_FILE = {f: page for f, page, _, _ in PAGES}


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
    icon = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m4 17 6-5-6-5M12 19h8"/></svg>' if label == "Terminal" else ""
    return (
        f'<figure class="code"><figcaption>{icon}<span>{html.escape(label)}</span>'
        '<button class="copy" type="button" aria-label="Copy"><svg viewBox="0 0 24 24" aria-hidden="true">'
        '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/></svg></button></figcaption>'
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
    "Get started": '<path d="M5 12h14M13 6l6 6-6 6"/>',
    "Reference": '<path d="M4 5h16M4 12h16M4 19h10"/>',
    "Security": '<path d="M12 3 5 6v6c0 4.5 3 7.5 7 9 4-1.5 7-4.5 7-9V6z"/>',
    "Project": '<path d="M12 8v4l3 2"/><circle cx="12" cy="12" r="9"/>',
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
            f'<details class="group"{is_open}><summary><svg viewBox="0 0 24 24" aria-hidden="true">{ICONS[group]}</svg>'
            f'<span>{group}</span><svg class="chev" viewBox="0 0 24 24" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg></summary>'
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
    raw = (ROOT / src).read_text()
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(title)} · Incog docs</title>
<meta name="description" content="{html.escape(desc)}">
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
  <a class="gh" href="{REPO}" aria-label="Incog on GitHub"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 19c-4.3 1.4-4.3-2.5-6-3m12 5v-3.5c0-1 .1-1.4-.5-2 2.8-.3 5.5-1.4 5.5-6a4.6 4.6 0 0 0-1.3-3.2 4.2 4.2 0 0 0-.1-3.2s-1.1-.3-3.5 1.3a12.3 12.3 0 0 0-6.2 0C6.5 2.8 5.4 3.1 5.4 3.1a4.2 4.2 0 0 0-.1 3.2A4.6 4.6 0 0 0 4 9.5c0 4.6 2.7 5.7 5.5 6-.6.6-.6 1.2-.5 2V21"/></svg></a>
  <a class="cta" href="./#start">Install</a>
  <button class="menu" type="button" aria-label="Open navigation" aria-expanded="false"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M4 12h16M4 17h16"/></svg></button>
</header>
<div class="frame">
<aside class="side" aria-label="Documentation">
  <div class="ver"><span>Latest version</span><b>v{v}</b></div>
  <button class="search" type="button"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg><span>Search</span><kbd>⌘K</kbd></button>
  <nav class="nav">{sidebar(page)}</nav>
  <div class="side-foot"><a href="{REPO}">GitHub</a><button class="theme" type="button" aria-label="Switch light or dark theme"><svg class="sun" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/></svg><svg class="moon" viewBox="0 0 24 24" aria-hidden="true"><path d="M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z"/></svg></button></div>
</aside>
<main id="content">
  <article class="doc">
    <div class="head">
      <div><h1>{html.escape(title)}</h1><p class="desc">{inline(desc, src)}</p></div>
      <div class="actions">
        <button class="copy-md" type="button"><svg viewBox="0 0 24 24" aria-hidden="true"><rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/></svg><span>Copy markdown</span></button>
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
    <p><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h16M4 12h10M4 18h13"/></svg>On this page</p>
    <nav>{toc_html}</nav>
  </aside>
</main>
</div>
<dialog class="finder" aria-label="Search the docs"><form method="dialog"><div class="field"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg><input type="search" placeholder="Search commands, options and topics" autocomplete="off" spellcheck="false"><kbd>Esc</kbd></div><ul class="results" role="listbox"></ul></form></dialog>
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


if __name__ == "__main__":
    if sys.version_info < (3, 8):
        sys.exit("needs Python 3.8+")
    main()
