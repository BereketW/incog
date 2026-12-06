#!/usr/bin/env python3
"""Build site/cli.html and site/docs.html from site/security.html.

security.html is the template: same layout, renderer and styles. Each page
embeds a snapshot of its markdown (shown at once, and offline) and fetches
the live file from GitHub `main` when it loads.

    ./scripts/gen-site-docs.py        (also run by scripts/gen-cli-docs.sh)
"""
import html
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
RAW = "https://raw.githubusercontent.com/BereketW/incog/main/"
BLOB = "https://github.com/BereketW/incog/blob/main/"

PAGES = [
    {
        "out": "cli.html",
        "md": "docs/user/cli.md",
        "title": "Command reference",
        "h1": "Every command, every option",
        "lede": "The full <code>--help</code> of each Incog command, generated from the binary. "
        "The same pages are installed as <code>man incog</code> and <code>man incog-&lt;command&gt;</code>.",
        "facts": lambda md: [
            ("Commands", str(md.count("\n## "))),
            ("Man pages", "man incog"),
            ("Version", version()),
        ],
        "links": [
            ("Guide", "docs.html"),
            ("cli.md", BLOB + "docs/user/cli.md"),
            ("Security model", "security.html"),
        ],
        # `incog profile create` -> `profile create` in the sidebar.
        "toc_strip": "incog ",
    },
    {
        "out": "docs.html",
        "md": "docs/user/guide.md",
        "title": "Guide",
        "h1": "Using Incog",
        "lede": "Sessions, profiles, policies, shells, secrets and integrations: how they work "
        "and the commands for each.",
        "facts": lambda md: [
            ("Sections", str(md.count("\n## "))),
            ("Commands", "cli.html"),
            ("Version", version()),
        ],
        "links": [
            ("Command reference", "cli.html"),
            ("guide.md", BLOB + "docs/user/guide.md"),
            ("Troubleshooting", BLOB + "docs/user/troubleshooting.md"),
        ],
        "toc_strip": "",
    },
]

# A long table of contents scrolls inside the fixed sidebar.
EXTRA_CSS = """.toc{max-height:44vh;overflow-y:auto;scrollbar-width:thin;padding-right:6px}
.prose pre{white-space:pre;overflow-x:auto}
"""


def version() -> str:
    m = re.search(r'^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text(), re.M)
    return "v" + m.group(1) if m else ""


def replace_once(text: str, old: str, new: str) -> str:
    if old not in text:
        sys.exit(f"template changed: cannot find {old[:60]!r}")
    return text.replace(old, new, 1)


def build(template: str, page: dict) -> str:
    md = (ROOT / page["md"]).read_text()
    if "</script>" in md:
        sys.exit(f"{page['md']} contains </script>; cannot embed it")
    out = template
    out = replace_once(out, "<title>Security model · Incog</title>", f"<title>{page['title']} · Incog</title>")
    out = re.sub(r"(<h1>)[^<]*(</h1>)", rf"\g<1>{page['h1']}\g<2>", out, count=1)
    out = re.sub(r'(<p class="lede">).*?(</p>)', lambda m: m.group(1) + page["lede"] + m.group(2), out, count=1, flags=re.S)
    facts = "\n".join(
        f"      <div><dt>{html.escape(k)}</dt><dd>{html.escape(v)}</dd></div>" for k, v in page["facts"](md)
    )
    out = re.sub(r'(<dl class="facts">\n).*?(\n    </dl>)', lambda m: m.group(1) + facts + m.group(2), out, count=1, flags=re.S)
    links = "\n".join(f'      <a class="pill" href="{u}">{html.escape(t)}</a>' for t, u in page["links"])
    out = re.sub(r'(<div class="side-links">\n).*?(\n    </div>)', lambda m: m.group(1) + links + m.group(2), out, count=1, flags=re.S)
    out = re.sub(
        r'(<noscript><p class="note">).*?(</p></noscript>)',
        lambda m: m.group(1) + f'Read the <a href="{BLOB}{page["md"]}">{page["title"].lower()} on GitHub</a>.' + m.group(2),
        out,
        count=1,
    )
    out = re.sub(
        r'(<script type="text/plain" id="snapshot">).*?(</script>)',
        lambda m: m.group(1) + md + m.group(2),
        out,
        count=1,
        flags=re.S,
    )
    out = replace_once(out, RAW + "docs/user/security-model.md", RAW + page["md"])
    out = replace_once(out, "</style>", EXTRA_CSS + "</style>")
    if page["toc_strip"]:
        strip = page["toc_strip"]
        out = replace_once(
            out,
            'return `<a href="#${s.id}" data-id="${s.id}"><span>${inline(m ? m[2] : s.title)}</span>',
            f'const label = (m ? m[2] : s.title).replace(/^`{strip}/, "`");\n'
            '    return `<a href="#${s.id}" data-id="${s.id}"><span>${inline(label)}</span>',
        )
    return out


def main() -> None:
    template = (SITE / "security.html").read_text()
    for page in PAGES:
        (SITE / page["out"]).write_text(build(template, page))
        print(f"wrote site/{page['out']}")


if __name__ == "__main__":
    main()
