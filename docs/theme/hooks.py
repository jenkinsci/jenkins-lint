"""Build-time markup that makes the documentation site look like Jenkins.

The Markdown in docs/rules stays plain, so it reads the same on GitHub. On the
site, the rules become a Jenkins job list with build status icons, and the
side panel gets the symbols of Jenkins tasks.
"""

import html as escape
import re
from pathlib import Path

SYMBOLS = Path(__file__).parent / "symbols"
STATUS = {"high": "status-red", "medium": "status-yellow", "low": "status-nobuilt"}
FIXES = {"✅": "safe", "⚠": "unsafe", "❌": "none"}
REPO = "https://github.com/jenkinsci/jenkins-lint"
TASKS = {
    "Overview": "list",
    "Install": "download",
    "Tutorial": "play",
    "Checking a repository": "terminal",
    "Checking steps offline": "plugins",
    "Fixing findings": "hammer",
    "Suppressing findings": "eye-off-outline",
    "Adopting with a baseline": "fingerprint",
    "Checking with your Jenkins": "server",
    "Pre-commit hook": "code-working",
    "CI systems": "build",
    "Coding agents": "terminal",
    "Security rules": "shield-warning",
    "Errors and warnings": "alert-circle-outline",
    "Configuration": "settings",
    "CLI": "parameters",
    "How it works": "help-circle",
    "Migrating to 2.0": "swap",
    "Changelog": "tag",
}
# Pages that moved, and where they are now.
MOVED = {"security/": "remote/"}
# Sumi wraps each table in a scrolling frame, which is kept for the new table.
TABLE = re.compile(
    r'(?:<div class="sumi-table[^"]*">\s*)?<table>.*?</table>(?:\s*</div>)?', re.DOTALL
)
INDEX_ROW = re.compile(
    r"^\| \[([a-z-]+)\]\([a-z-]+\.md\) \| (.+) \| (\S+) \| (\S+) \|$", re.MULTILINE
)
LEGEND = re.compile(r"<p>Fix: ✅.*?</p>", re.DOTALL)
COMPARE = re.compile(
    r"<!-- before -->\s*(<div class=\"highlight\">.*?</div>)\s*"
    r"<!-- after -->\s*(<div class=\"highlight\">.*?</div>)",
    re.DOTALL,
)
H1_END = re.compile(r"</h1>")
META_ROW = re.compile(
    r"^\| Severity \| Confidence \| Persona \|\n\|[-|]+\n\| (.+) \| (.+) \| (.+) \|$",
    re.MULTILINE,
)
LEVEL = re.compile(
    r"^(high|medium|low|regular|pedantic|auditor)\b:?\s*(.*)$", re.DOTALL
)
CODE = re.compile(r"`([^`]+)`")
SIDEBAR = re.compile(r'<aside class="sumi-sidebar.*?</aside>', re.DOTALL)
NAV_LINK = re.compile(r"(<a\b[^>]*>)([^<]+)((?:<svg\b.*?</svg>)?</a>)", re.DOTALL)
H1 = re.compile(r"(<h1 [^>]*>)")
HOME_H1 = re.compile(r"(<h1 [^>]*>)jenkins-lint")
TITLE = re.compile(r"<title>.*?</title>", re.DOTALL)


def symbol(name: str) -> str:
    svg = (SYMBOLS / f"{name}.svg").read_text(encoding="utf-8")
    svg = TITLE.sub("", svg[svg.index("<svg") :]).strip()
    return f'<span class="jl-symbol" aria-hidden="true">{svg}</span>'


def inline(text: str) -> str:
    return CODE.sub(
        lambda m: f"<code>{m.group(1)}</code>", escape.escape(text, quote=False)
    )


def levels(cell: str) -> list:
    """Each `level: note` of a cell such as `high: webhooks; medium: parameters`."""
    parts = []
    for part in cell.split(";"):
        match = LEVEL.match(part.strip())
        parts.append(match.groups() if match else ("", part.strip()))
    return parts


def words(cell: str) -> str:
    return ", ".join(level for level, _ in levels(cell) if level)


def meta(docs_dir: str, rule: str) -> tuple:
    text = (Path(docs_dir) / "rules" / f"{rule}.md").read_text(encoding="utf-8")
    return META_ROW.search(text).groups()


def rule_table(docs_dir: str, prefix: str, short: bool = False) -> str:
    index = (Path(docs_dir) / "rules" / "README.md").read_text(encoding="utf-8")
    rows = []
    for rule, finds, fix, _ in INDEX_ROW.findall(index):
        severity, confidence, persona = meta(docs_dir, rule)
        worst = levels(severity)[0][0]
        finds = finds.removesuffix(" (pedantic)")  # the Persona column says it
        more = (
            f'<td class="jl-optional">{words(confidence)}</td>'
            f'<td class="jl-optional">{words(persona)}</td>'
            f'<td class="jl-fix jl-fix-{FIXES[fix]}">{FIXES[fix] if fix != "❌" else "—"}</td>'
        )
        rows.append(
            f'<tr><td class="jl-status" title="{worst}">{symbol(STATUS[worst])}</td>'
            f'<td><a class="jl-job" href="{prefix}{rule}/">{rule}</a>'
            f'<span class="jl-job-note">{inline(finds)}</span></td>'
            f"<td>{words(severity)}</td>{'' if short else more}</tr>"
        )
    more = (
        '<th class="jl-optional">Confidence</th><th class="jl-optional">Persona</th>'
        "<th>Fix</th>"
    )
    return (
        '<div class="sumi-table"><table class="jl-jobs"><thead><tr>'
        '<th aria-label="Status"></th><th>Rule</th><th>Severity</th>'
        f"{'' if short else more}</tr></thead><tbody>{''.join(rows)}</tbody></table></div>"
    )


def properties(docs_dir: str, rule: str) -> str:
    rows = []
    for name, cell in zip(("Severity", "Confidence", "Persona"), meta(docs_dir, rule)):
        lines = []
        for level, note in levels(cell):
            icon = (
                symbol(STATUS[level]) if name == "Severity" and level in STATUS else ""
            )
            note = f' <span class="jl-job-note">{inline(note)}</span>' if note else ""
            lines.append(f'<span class="jl-level">{icon}{level}{note}</span>')
        rows.append(f'<tr><th scope="row">{name}</th><td>{"".join(lines)}</td></tr>')
    return f'<div class="sumi-table"><table class="jl-properties"><tbody>{"".join(rows)}</tbody></table></div>'


# Console blocks with jenkins-lint output get the colors of the terminal.
BLOCK = re.compile(
    r'<div class="highlight"><pre><span></span><code>(.*?)</code></pre></div>',
    re.DOTALL,
)
TAG = re.compile(r"<[^>]+>")
DIAG = re.compile(r"^(error|warning|high|medium|low|note)(\[[\w-]+\])?: (.*)$")
CONCISE = re.compile(
    r"^(\[\*\] )?(\S+:\d+:\d+: )(fixed|error|warning|high|medium|low)(: .*)$"
)
ARROW = re.compile(r"^(\s*)(-->)( .*)$")
GUTTER = re.compile(r"^(\s*\d*\s*\|)(.*)$")
MARK = re.compile(r"^(\s*)(\^+|-+)(.*)$")
HELP = re.compile(r"^(\s*)(= )(help)(: .*)$")
SUMMARY = re.compile(
    r"^(ℹ |No fixes available|\[\*\] \d|\d+ (error|warning|finding)s?\b)"
)
HOOK = re.compile(r"^(jenkins-lint\.+)(Passed|Failed)$")
COLOR = {
    "error": "r",
    "high": "r",
    "warning": "y",
    "medium": "y",
    "low": "u",
    "note": "u",
    "fixed": "g",
}


def e(text):
    return escape.escape(text, quote=False)


def span(cls, text):
    return (
        f'<span class="{cls}">{escape.escape(text, quote=False)}</span>' if text else ""
    )


def colorize(text):
    lines, level, diff = [], "r", "\n@@ " in text or text.startswith("@@ ")
    for line in text.split("\n"):
        if m := DIAG.match(line):
            level = COLOR[m[1]]
            out = f'<span class="jl-msg">{span("b " + level, m[1] + (m[2] or ""))}{span("b", ": " + m[3])}</span>'
        elif m := CONCISE.match(line):
            out = e(m[1] or "") + e(m[2]) + span("b " + COLOR[m[3]], m[3]) + e(m[4])
            out = f'<span class="jl-msg">{out}</span>'
        elif SUMMARY.match(line):
            out = f'<span class="jl-msg">{e(line)}</span>'
        elif line.startswith("$ "):
            out = span("m", "$ ") + span("b", line[2:])
        elif m := ARROW.match(line):
            out = e(m[1]) + span("b u", m[2]) + e(m[3])
        elif m := HELP.match(line):
            out = e(m[1]) + span("b u", m[2]) + span("b", m[3]) + e(m[4])
        elif m := GUTTER.match(line):
            out, rest = span("b u", m[1]), m[2]
            mark = MARK.match(rest) if not any(c.isdigit() for c in m[1]) else None
            if mark:
                cls = "b " + (level if mark[2][0] == "^" else "u")
                out += e(mark[1]) + span(cls, mark[2] + mark[3])
            else:
                out += e(rest)
        elif m := HOOK.match(line):
            out = e(m[1]) + span("b " + ("g" if m[2] == "Passed" else "r"), m[2])
        elif diff and line[:1] in "+-@" and line:
            cls = (
                "b"
                if line[:4] in ("+++ ", "--- ")
                else {"+": "g", "-": "r", "@": "u"}[line[0]]
            )
            out = span(cls, line)
        else:
            out = e(line)
        # A message is a block of its own, so it takes no line break.
        lines.append(out if out.startswith('<span class="jl-msg">') else out + "\n")
    return "".join(lines).rstrip("\n")


def is_output(text):
    return any(
        DIAG.match(line)
        or CONCISE.match(line)
        or HOOK.match(line)
        or line.startswith(("ℹ ", "$ jenkins-lint"))
        for line in text.split("\n")
    )


def terminal(html, window=False):
    def render(m):
        nonlocal window
        text = escape.unescape(TAG.sub("", m.group(1)))
        if not is_output(text):
            return m.group(0)
        code = f"<pre><code>{colorize(text)}</code></pre>"
        if window:
            window = False
            return f'<div class="jl-term"><div class="jl-term-bar"><i></i><i></i><i></i></div>{code}</div>'
        return f'<div class="highlight jl-output">{code}</div>'

    return BLOCK.sub(render, html)


def rule_meta(docs_dir: str, rule: str) -> str:
    """The line under a rule's title: when it came, its fix, its code."""
    index = (Path(docs_dir) / "rules" / "README.md").read_text(encoding="utf-8")
    fix, added = next((f, a) for r, _, f, a in INDEX_ROW.findall(index) if r == rule)
    fixes = {
        "✅": "Fix: safe, with <code>--fix</code>",
        "⚠": "Fix: unsafe, with <code>--fix --unsafe-fixes</code>",
        "❌": "No fix",
    }
    source = (
        f"{REPO}/blob/main/crates/jenkins-lint/src/rules/{rule.replace('-', '_')}.rs"
    )
    issues = f"{REPO}/issues?q={rule}"
    return (
        f'<p class="jl-meta">Added in <a href="{REPO}/releases/tag/v{added}">{added}</a>'
        f' · {fixes[fix]} · <a href="{source}">View source</a>'
        f' · <a href="{issues}">Related issues</a></p>'
    )


def compare(m):
    return (
        '<div class="jl-compare"><div><p class="jl-compare-label">Reported</p>'
        f'{m[1]}</div><div><p class="jl-compare-label">Use instead</p>{m[2]}</div></div>'
    )


def on_page_content(html, page, config, files):
    path = page.file.src_uri
    html = terminal(html, window=path == "index.md")
    if path == "index.md":
        html = HOME_H1.sub(r'\1jenkins-<span class="jl-squiggle">lint</span>', html)
        rules = rule_table(config.docs_dir, "rules/", short=True)
        return html.replace("<!-- rules -->", rules)
    if path == "rules/README.md":
        html = LEGEND.sub("", html, count=1)
        return TABLE.sub(lambda m: rule_table(config.docs_dir, ""), html, count=1)
    if path.startswith("rules/"):
        rule = Path(path).stem
        worst = levels(meta(config.docs_dir, rule)[0])[0][0]
        html = TABLE.sub(lambda m: properties(config.docs_dir, rule), html, count=1)
        html = COMPARE.sub(compare, html, count=1)
        html = H1_END.sub(
            lambda m: m[0] + rule_meta(config.docs_dir, rule), html, count=1
        )
        return H1.sub(lambda m: m.group(1) + symbol(STATUS[worst]), html, count=1)
    return html


def on_post_build(config):
    for old, new in MOVED.items():
        page = Path(config.site_dir) / old / "index.html"
        page.parent.mkdir(parents=True, exist_ok=True)
        url = f"../{new}"
        page.write_text(
            f'<!doctype html><meta charset="utf-8"><title>Moved</title>'
            f'<meta http-equiv="refresh" content="0; url={url}">'
            f'<link rel="canonical" href="{config.site_url}{new}">'
            f'<a href="{url}">Moved here</a>',
            encoding="utf-8",
        )


# Sumi's browser bar colors, set to the Jenkins header's.
THEME_COLORS = {'content="#f8f7f4"': 'content="#fafafb"', "'#141413'": "'#11141a'"}


def on_post_page(output, page, config):
    for old, new in THEME_COLORS.items():
        output = output.replace(old, new, 1)

    def task(link):
        opening, text, closing = link.groups()
        name = TASKS.get(text.strip())
        if (
            not name
            and (Path(config.docs_dir) / "rules" / f"{text.strip()}.md").exists()
        ):
            name = STATUS[levels(meta(config.docs_dir, text.strip())[0])[0][0]]
        if not name:
            return link.group(0)
        return f"{opening}{symbol(name)}<span>{text}</span>{closing}"

    return SIDEBAR.sub(lambda m: NAV_LINK.sub(task, m.group(0)), output, count=1)
