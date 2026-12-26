#!/usr/bin/env python3
"""Makes one page that a double click opens from a guide in Markdown:
guide.py GUIDE.md OUT.html. It knows headings, lists, tables, bold and code, and
ends with an error at anything else, so that nobody gets a broken page."""
import html
import re
import sys

STYLE = """body{font:17px/1.8 system-ui,"Hiragino Sans","Yu Gothic UI",sans-serif;max-width:46em;margin:2em auto;padding:0 1em;color:#1c1c1e;background:#fff}
h1{font-size:1.5em;line-height:1.4}h2{font-size:1.2em;margin-top:2em;border-bottom:1px solid #ccc}
table{border-collapse:collapse;width:100%}td,th{border:1px solid #ccc;padding:.4em .7em;text-align:left;vertical-align:top}
td:first-child{white-space:nowrap}code{background:#eee;border-radius:4px;padding:.1em .3em}li{margin:.4em 0}"""


def words(text):
    text = html.escape(text.strip(), quote=False)
    text = re.sub(r"`([^`]+)`", r"<code>\1</code>", text)
    return re.sub(r"\*\*([^*]+)\*\*", r"<b>\1</b>", text)


def table(lines):
    rows = [[words(cell) for cell in line.strip().strip("|").split("|")] for line in lines]
    if len({len(row) for row in rows}) != 1:
        sys.exit(f"a table with rows of different length: {lines[0]}")
    head, body = rows[0], rows[2:]
    row = lambda cells, tag: "<tr>" + "".join(f"<{tag}>{c}</{tag}>" for c in cells) + "</tr>"
    return "<table>" + row(head, "th") + "".join(row(cells, "td") for cells in body) + "</table>"


def listed(lines, tag, mark):
    items = []
    for line in lines:
        found = re.match(mark, line)
        if found:
            items.append(words(line[found.end():]))
        else:
            items[-1] += "<br>" + words(line)
    return f"<{tag}>" + "".join(f"<li>{item}</li>" for item in items) + f"</{tag}>"


def block(text):
    lines = text.splitlines()
    first = lines[0]
    if found := re.match(r"(#{1,2}) ", first):
        level = len(found[1])
        rest = block("\n".join(lines[1:])) if lines[1:] else ""
        return f"<h{level}>{words(first[level:])}</h{level}>" + rest
    if first.startswith("|"):
        return table(lines)
    if first.startswith("- "):
        return listed(lines, "ul", r"- ")
    if re.match(r"\d+\. ", first):
        return listed(lines, "ol", r"\d+\. ")
    if re.match(r"[#>`~\[]{3}|[#>]", first):
        sys.exit(f"no words for this: {first}")
    return "<p>" + "<br>".join(words(line) for line in lines) + "</p>"


def main(source, out):
    text = open(source, encoding="utf-8").read().strip()
    title = html.escape(text.splitlines()[0].lstrip("# "))
    body = "\n".join(block(part) for part in re.split(r"\n\s*\n", text))
    with open(out, "w", encoding="utf-8") as page:
        page.write(f'<!DOCTYPE html>\n<html lang="ja"><meta charset="utf-8"><meta name="viewport" content="width=device-width">'
                   f"<title>{title}</title><style>{STYLE}</style>\n{body}\n</html>\n")


main(*sys.argv[1:])
