#!/usr/bin/env python3
"""Write assets/demo.svg: the animated terminal demo in the README.

    ./scripts/gen-demo-svg.py

The text is what Incog really printed in two sessions run in a throwaway home
that held a fake SSH key and had a fake GITHUB_TOKEN in the environment (the
temporary directory names are from those runs). Re-record and edit SCENES if
the tool's output changes. The file is an SVG animated with CSS, so it plays
in a GitHub README and needs no recording tools.
"""
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

W, H = 900, 400
PAD_X, TOP = 30, 78          # text origin inside the window
CW, LH, FS = 9.0, 25, 15     # character width, line height, font size
BG, INK, DIM = "#0d0e10", "#dfe1e6", "#8b8f98"
ORANGE, GREEN, RED = "#ff8700", "#8bd49c", "#ff9b8a"
PROMPT = "~/code/api $ "
BADGE = " incognito "

# (kind, text, colour). kind: "host" = a command at the normal prompt,
# "inc" = a command at the incognito prompt, "out" = output.
SCENES = [
    {
        "caption": "Incognito: your keys and tokens are not there, and its home is deleted when you leave.",
        "lines": [
            ("host", "ls ~/.ssh", None),
            ("out", "id_ed25519  id_ed25519.pub", INK),
            ("host", "incog", None),
            ("out", " incog incognito · policy private · network on · temporary home · exit to leave", DIM),
            ("inc", "ls ~/.ssh", None),
            ("out", "ls: cannot access '/tmp/incog-7KetAH/.ssh': No such file or directory", RED),
            ("inc", 'echo "token: [$GITHUB_TOKEN]"', None),
            ("out", "token: []", INK),
            ("inc", "exit", None),
            ("out", "incog: removed /tmp/incog-7KetAH (verified gone)", GREEN),
        ],
    },
    {
        "caption": "For AI agents: no keys, and only the hosts an agent needs. Everything else is refused.",
        "lines": [
            ("host", "incog --policy agent-strict", None),
            ("out", " incog incognito · policy agent-strict · network: api.anthropic.com,", DIM),
            ("out", " console.anthropic.com +15 only · temporary home · exit to leave", DIM),
            ("inc", "cat ~/.ssh/id_ed25519", None),
            ("out", "cat: /tmp/incog-oG6Fa0/.ssh/id_ed25519: No such file or directory", RED),
            ("inc", "curl -sI https://example.com | head -1", None),
            ("out", "HTTP/1.1 403 Forbidden", RED),
            ("inc", "curl -s -o /dev/null -w '%{http_code}\\n' https://api.github.com", None),
            ("out", "200", GREEN),
        ],
    },
]

TYPE_CPS = 22          # typing speed, characters per second
AFTER_CMD = 0.35       # pause before output appears
AFTER_OUT = 0.75       # pause before the next prompt
HOLD = 3.2             # how long a finished scene stays
START = 0.6


def schedule():
    """Give every line its times: (appear, type_end) in seconds."""
    t = 0.0
    scenes = []
    for scene in SCENES:
        t += START
        lines = []
        for i, (kind, text, colour) in enumerate(scene["lines"]):
            if kind == "out":
                lines.append((kind, text, colour, t, t))
                # Consecutive output lines arrive together.
                more_out = i + 1 < len(scene["lines"]) and scene["lines"][i + 1][0] == "out"
                t += 0.0 if more_out else AFTER_OUT
            else:
                end = t + 0.35 + len(text) / TYPE_CPS
                lines.append((kind, text, colour, t, end))
                t = end + AFTER_CMD
        scenes.append({"caption": scene["caption"], "lines": lines, "end": t + HOLD})
        t += HOLD
    return scenes, t


def pct(seconds: float, total: float) -> str:
    return f"{100 * seconds / total:.3f}%"


def text(x: float, y: float, s: str, fill: str, extra: str = "") -> str:
    # textLength pins the width so the typing cover lines up in any font.
    return (
        f'<text x="{x:.1f}" y="{y}" fill="{fill}" textLength="{len(s) * CW:.1f}" '
        f'lengthAdjust="spacingAndGlyphs" xml:space="preserve"{extra}>{escape(s)}</text>'
    )


def build() -> str:
    scenes, total = schedule()
    css, body = [], []
    n = 0
    scene_start = 0.0
    for si, scene in enumerate(scenes):
        end = scene["end"]
        for row, (kind, s, colour, t0, t1) in enumerate(scene["lines"]):
            n += 1
            y = TOP + row * LH
            show = f"s{n}"
            css.append(
                f"@keyframes {show}{{0%,{pct(t0, total)}{{opacity:0}}{pct(t0 + 0.01, total)},{pct(end, total)}{{opacity:1}}"
                f"{pct(end + 0.01, total)},100%{{opacity:0}}}}"
            )
            parts = []
            x = PAD_X
            if kind == "out":
                parts.append(text(x, y, s, colour))
            else:
                if kind == "inc":
                    bw = len(BADGE) * CW
                    parts.append(f'<rect x="{x}" y="{y - 16}" width="{bw:.1f}" height="21" rx="4" fill="{ORANGE}"/>')
                    parts.append(text(x, y, BADGE, "#1a1205", ' font-weight="600"'))
                    x += bw + CW
                parts.append(text(x, y, PROMPT, DIM))
                x += len(PROMPT) * CW
                parts.append(text(x, y, s, INK))
                # A cover the colour of the screen slides off the command, one
                # character at a time: that is the typing.
                width = len(s) * CW + 6
                cov = f"c{n}"
                ta, tb = t0 + 0.35, t1
                css.append(
                    f"@keyframes {cov}{{0%,{pct(ta, total)}{{transform:translateX(0);animation-timing-function:steps({len(s)},end)}}"
                    f"{pct(tb, total)},100%{{transform:translateX({width:.1f}px)}}}}"
                )
                parts.append(
                    f'<rect class="cover" x="{x - 1:.1f}" y="{y - 17}" width="{width:.1f}" height="23" fill="{BG}" '
                    f'style="animation:{cov} {total:.2f}s linear infinite"/>'
                )
            cls = "ln a" if si == 0 else "ln"
            body.append(f'<g class="{cls}" style="animation:{show} {total:.2f}s linear infinite">{"".join(parts)}</g>')
        # Caption under the window, for the length of the scene.
        n += 1
        cap = f"s{n}"
        css.append(
            f"@keyframes {cap}{{0%,{pct(scene_start + 0.2, total)}{{opacity:0}}{pct(scene_start + 0.7, total)},{pct(end - 0.3, total)}{{opacity:1}}"
            f"{pct(end, total)},100%{{opacity:0}}}}"
        )
        cls = "cap a" if si == 0 else "cap"
        body.append(
            f'<text class="{cls}" x="{W / 2}" y="{H - 24}" text-anchor="middle" fill="#7f848e" '
            f'style="animation:{cap} {total:.2f}s linear infinite">{escape(scene["caption"])}</text>'
        )
        scene_start = end

    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" role="img" aria-labelledby="t d">
<title id="t">Incog in a terminal</title>
<desc id="d">An incognito shell cannot list ~/.ssh or see GITHUB_TOKEN, and its temporary home is removed on exit. Under the agent-strict policy the SSH key is missing, example.com is refused with 403 and api.github.com answers 200.</desc>
<style>
text{{font:{FS}px ui-monospace,SFMono-Regular,Menlo,Consolas,"DejaVu Sans Mono",monospace}}
.cap{{font:500 15px system-ui,-apple-system,"Segoe UI",sans-serif;opacity:0}}
.ln{{opacity:0}}
{chr(10).join(css)}
@media (prefers-reduced-motion:reduce){{
  .ln,.cap,.cover{{animation:none!important}}
  .cover{{display:none}}
  .a{{opacity:1}}
}}
</style>
<rect x="14" y="12" width="{W - 28}" height="{H - 64}" rx="14" fill="{BG}" stroke="#2b2c31"/>
<rect x="14" y="12" width="{W - 28}" height="36" rx="14" fill="#17181b"/>
<rect x="14" y="34" width="{W - 28}" height="14" fill="#17181b"/>
<circle cx="38" cy="30" r="5.5" fill="#3a3c42"/><circle cx="56" cy="30" r="5.5" fill="#3a3c42"/><circle cx="74" cy="30" r="5.5" fill="#3a3c42"/>
<text x="{W / 2}" y="35" text-anchor="middle" fill="{DIM}" style="font-size:13px">~/code/api</text>
<clipPath id="win"><rect x="14" y="48" width="{W - 28}" height="{H - 100}"/></clipPath>
<g clip-path="url(#win)">
{chr(10).join(b for b in body if b.startswith("<g"))}
</g>
{chr(10).join(b for b in body if b.startswith("<text"))}
</svg>
"""


def main() -> None:
    out = ROOT / "assets" / "demo.svg"
    svg = build()
    out.write_text(svg)
    _, total = schedule()
    print(f"wrote {out.relative_to(ROOT)} ({len(svg) // 1024} KB, {total:.0f}s loop)")


if __name__ == "__main__":
    main()
