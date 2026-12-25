"""The download page, site/index.html, against the rules it has to keep (docs/specs/W4-release.md, T10).

  python3 tools/test_site.py             in ci: a file the page waits for may still be missing, if its block is left out
  python3 tools/test_site.py --release   before the page goes out (pages.yml): nothing may be missing

The words of a real person, bank or amount are the matter of tools/privacy_guard.py. Each rule is seen to fail below.
"""
import json, pathlib, re, sys, tempfile, unittest
from html.parser import HTMLParser

ROOT = pathlib.Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
SPEC = ROOT / "docs/specs/W1-updater.md"
HOW = ROOT / "app/src/screens/help/how.json"
BUTTON = "https://github.com/TTTSNB/harvest/releases/latest/download/HARVEST-setup.exe"
# Made by other tasks. Each has a block in the page that begins with <!-- waits for NAME and ends with -->.
WAITED = ("pictures/overview.png", "pictures/review.png", "guide.pdf")
# The email loads it from the page's address (W4-release, T12); the page itself does not show it.
EMAILED = ("pictures/export.png",)
WAITS = re.compile(r"<!--\s*waits for (\S+)\n(.*?)-->", re.S)
# A tag that loads, runs or shows something of its own. A picture is an <img>, a style is in the page.
FORBIDDEN = {"script", "iframe", "frame", "object", "embed", "link", "base", "form", "video", "audio", "source", "applet"}
LOADS = ("src", "srcset", "poster", "background", "data", "ping")
PROMISE = re.compile(r"\b(soon|coming|upcoming|road ?map|planned|in (the )?future|(next|later|future) (versions?|updates?|releases?)|"
                     r"will (soon|later|then) \w+|we (will|plan)|HARVEST will|yet|for now|one day|some ?day)\b", re.I)
# The two places where "yet" and "for now" are the plain truth of today: there is no certificate.
TODAY = ("HARVEST is new and does not have a paid certificate yet.", "Then HARVEST cannot be installed on this PC for now.")
# What protects him. Each stands in one paragraph or step, with all its parts.
PROTECTS = (
    ("Run anyway", "Go on only when the person who looks after HARVEST says so", "If you are not sure, stop"),
    ("Keep the file only when that person says so", "If you are not sure, stop"),
    ("Sit down together with the person who looks after HARVEST", "check that the file is the right one"),
    ("Print this recovery sheet twice", "HARVEST cannot print it again", "Nobody can replace this sheet",
     "away from the PC and the USB stick"),
)
CONDITION = "when the person who looks after HARVEST sits beside you."
WARNINGS = ("1. Your browser may warn", "2. Windows may say \"Windows protected your PC\"", "3. Smart App Control may block it")


class Page(HTMLParser):
    def __init__(self, text):
        super().__init__()
        self.tags, self.ids, self.words, self.styles = [], [], [], []
        self.within, self.skip = [], None
        self.feed(text)

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        self.tags.append((tag, attrs))
        if "id" in attrs:
            self.ids.append(attrs["id"])
        if tag in ("style", "title"):
            self.skip = tag
        if tag in ("p", "li") or "id" in attrs:
            self.within.append([tag, attrs.get("id"), ""])

    def handle_endtag(self, tag):
        if tag == self.skip:
            self.skip = None

    def handle_data(self, data):
        if self.skip == "style":
            self.styles.append(data)
        else:
            self.words.append(data)
            if self.within and not self.skip:
                self.within[-1][2] += data


def plain(text):
    """The words alone: no bold, no code marks, one kind of quotation mark, one space."""
    text = text.translate(str.maketrans("“”‘’\u00a0", "\"\"'' "))
    return re.sub(r"\s+", " ", re.sub(r"\*\*|`", "", text)).strip()


def by_hand(spec):
    """The quoted lines under "By hand" in the specification: a sentence, then numbered steps."""
    found = re.search(r"^\*\*By hand\.\*\*.*\n((?:>.*\n)+)", spec, re.M)
    return [plain(re.sub(r"^>\s*(\d+\.\s+)?", "", line)) for line in found[1].splitlines()] if found else []


def faults(html, site, spec, how, release=False):
    out = []
    # What waits. The rest is checked as if the page were finished, and as it is.
    waiting = dict(WAITS.findall(html))
    for name in WAITED:
        there = (site / name).is_file()
        if there and name in waiting:
            out.append(f"{name} is there: take away the first and the last line of its block, so that the page shows it")
        elif not there and name not in waiting:
            out.append(f"{name} is not there, and the page does not wait for it")
        elif not there and release:
            out.append(f"{name} is still missing: the page cannot go out")
    out += [f"{name} is still missing: the email shows it" for name in EMAILED if release and not (site / name).is_file()]
    out += [f"the page waits for {name}, which nobody makes" for name in waiting if name not in WAITED]

    page, whole = Page(html), Page(WAITS.sub(r"\2", html))
    for name in WAITED:
        if not any(name in (a.get("src"), a.get("href")) for _, a in whole.tags):
            out.append(f"the page has no place for {name}")

    for tag, attrs in whole.tags:
        if tag in FORBIDDEN:
            out.append(f"<{tag}> has no place on this page")
        out += [f"a script in {name}" for name in attrs if name.startswith("on")]
        for name in LOADS:
            if name in attrs and (tag != "img" or name != "src" or not local(attrs[name])):
                out.append(f"<{tag} {name}> loads {attrs[name]}")
        address = attrs.get("href", attrs.get("xlink:href", ""))
        if tag == "a" and not local(address) and not re.match(r"https://github\.com/TTTSNB/harvest(/|$)", address):
            out.append(f"a link leads to {address}")
        if tag == "a" and attrs.get("class") != "button" and re.search(r"\.exe\b|/download/", address, re.I):
            out.append(f"a second download: {address}")
        if tag not in ("a", "link") and address and not address.startswith("#"):
            out.append(f"<{tag}> loads {address}")
        if tag == "img" and not (attrs.get("alt") or "").strip():
            out.append(f"no words for the picture {attrs.get('src')}")
        if tag == "svg" and attrs.get("aria-hidden") != "true" and not (attrs.get("aria-label") or "").strip():
            out.append("no words for a drawing")
        if tag == "meta" and attrs.get("http-equiv", "").lower() == "refresh":
            out.append("the page sends its reader elsewhere")
    styles = "\n".join(whole.styles + [a["style"] or "" for _, a in whole.tags if "style" in a])
    if "@import" in styles:
        out.append("a style is loaded with @import")
    urls = [u.strip("'\" ") for u in re.findall(r"url\(([^)]*)\)", styles)]
    out += [f"a style loads {u}" for u in urls if not local(u)]

    # Every local thing is there, in the page as it is.
    for name in urls + [a.get(k) for _, a in page.tags for k in ("href", "src") if a.get(k)]:
        if not local(name):
            continue
        if name.startswith("#"):
            if name[1:] not in page.ids:
                out.append(f"nothing on the page is called {name}")
        elif name not in WAITED and not (site / name).is_file():
            out.append(f"{name} is not in site/")
    for tag, attrs in page.tags:
        file = site / attrs["src"] if tag == "img" and local(attrs.get("src")) else None
        head = file.read_bytes()[:24] if file and file.is_file() else b""
        if head[:4] == b"\x89PNG":
            real = [str(int.from_bytes(head[i:i + 4], "big")) for i in (16, 20)]
            if real != [attrs.get("width"), attrs.get("height")]:
                out.append(f"{attrs['src']} is {' by '.join(real)}, and the page says another size")
    out += [f"two things are called #{i}" for i in sorted({i for i in whole.ids if whole.ids.count(i) > 1})]

    policy = [a.get("content", "") for t, a in page.tags if t == "meta" and a.get("http-equiv") == "Content-Security-Policy"]
    if len(policy) != 1 or "default-src 'none'" not in policy[0] or "script-src" in policy[0] or "http" in policy[0]:
        out.append("the page no longer forbids everything from outside")
    if [a.get("href") for t, a in page.tags if t == "a" and a.get("class") == "button"] != [BUTTON]:
        out.append("the button does not lead to the newest installer")

    # The two places that say what another file says.
    said, start = [], [i for i, w in enumerate(page.within) if w[1] == "by-hand"]
    if start:
        for tag, name, text in page.within[start[0] + 1:]:
            if name:
                break
            said.append(plain(text))
    wanted = by_hand(spec)
    if len(wanted) != 5 or said != wanted:
        out.append('"By hand" is not word for word as in docs/specs/W1-updater.md section 10')
    network = [q["answer"] for q in json.loads(how)["questions"] if q["id"] == "network"]
    if [plain(t) for _, name, t in page.within if name == "network"] != [plain(a) for a in network] or not network:
        out.append('"What goes over the internet" is not word for word as in app/src/screens/help/how.json')

    # What protects him, in the page as it is: what stands in a comment is not there.
    parts, seen = [plain(t) for _, _, t in page.within], plain(" ".join(page.words))
    for first, *rest in PROTECTS:
        held = [p for p in parts if first in p]
        if not held or any(r not in p for p in held for r in rest):
            out.append(f"what protects him is gone or cut: {first}")
    at = [seen.find(w) for w in WARNINGS]
    if -1 in at or at != sorted(at):
        out.append("the three warnings are not there, in their order")
    if not 0 <= seen.find(CONDITION) < seen.find("Download HARVEST", seen.find("Papers go in")):
        out.append("the button comes before its condition")

    text = plain(" ".join(whole.words + [a.get("alt") or "" for _, a in whole.tags] + [a.get("content") or "" for t, a in whole.tags if t == "meta"]))
    for words in TODAY:
        text = text.replace(words, "", 1)
    out += [f"it speaks of what is not there yet: {m[0]}" for m in PROMISE.finditer(text)]
    return out


def local(address):
    return bool(address) and not re.match(r"[a-z][a-z0-9+.-]*:|//|/|\\", address, re.I) and ".." not in address


HTML, SPEC_TEXT, HOW_TEXT = (p.read_text(encoding="utf-8") for p in (SITE / "index.html", SPEC, HOW))


class Site(unittest.TestCase):
    def test_the_page_keeps_every_rule(self):
        self.assertEqual(faults(HTML, SITE, SPEC_TEXT, HOW_TEXT), [])


class EachRuleFails(unittest.TestCase):
    """The page of today with one thing wrong. In a folder of its own, so it holds whatever is in site/."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.site = pathlib.Path(tmp.name)
        (self.site / "pictures").mkdir()
        for file in SITE.iterdir():
            if file.is_file() and file.name not in WAITED:
                (self.site / file.name).write_bytes(b"x")
        # The page with all three blocks shown, and one with all three waiting.
        self.shown = WAITS.sub(r"\2", HTML)
        self.made(*WAITED, *EMAILED)
        self.assertEqual(self.found(self.shown, release=True), [])

    def made(self, *names):
        for name in WAITED + EMAILED:
            (self.site / name).unlink(missing_ok=True)
        for name in names:
            (self.site / name).write_bytes(b"x")

    def found(self, html, spec=SPEC_TEXT, how=HOW_TEXT, release=False):
        return faults(html, self.site, spec, how, release)

    def one(self, why, old="", new="", **more):
        """With `old` put as `new` there is a fault that says `why`."""
        self.assertIn(old, self.shown)
        found = self.found(self.shown.replace(old, new, 1) if old else self.shown, **more)
        self.assertTrue(any(re.search(why, f) for f in found), f"{why!r} not in {found}")

    def add(self, why, tag):
        self.one(why, "</main>", tag + "</main>")

    def test_what_waits(self):
        self.made()
        waits = self.shown
        for name in WAITED:
            block = re.search(rf"[^\n]*<(figure|div)[^>]*>(?:(?!</\1>).)*{re.escape(name)}.*?</\1>\n", waits, re.S)
            waits = waits.replace(block[0], f"<!-- waits for {name}\n{block[0]}-->\n")
        self.assertEqual(self.found(waits), [])
        self.assertEqual(len(self.found(waits, release=True)), 4)
        self.one("guide.pdf is not there, and the page does not wait")
        self.made(*WAITED)
        self.one("export.png is still missing: the email", release=True)
        self.assertEqual(self.found(self.shown), [])
        self.assertEqual(len([f for f in self.found(waits) if "take away the first" in f]), 3)
        self.add("which nobody makes", "<!-- waits for film.mp4\n<p>x</p>-->")
        self.one("no place for guide.pdf", 'href="guide.pdf"', 'href="#reads"')

    def test_nothing_from_elsewhere(self):
        self.one("<img src> loads", 'src="autumn.jpg"', 'src="https://example.com/a.jpg"')
        self.one("<img src> loads", 'src="autumn.jpg"', 'src="//example.com/a.jpg"')
        self.one("<img srcset> loads", 'src="autumn.jpg"', 'src="autumn.jpg" srcset="https://example.com/a.jpg 2x"')
        self.one("a style loads", "url('federo.woff2')", "url(https://example.com/f.woff2)")
        self.one("@import", "@font-face", "@import 'x.css'; @font-face")
        self.one("a style loads", '<p class="over">', '<p class="over" style="background:url(//example.com/a.png)">')
        self.one("a link leads to", "https://github.com/TTTSNB/harvest/releases/latest\"", "https://example.com/\"")
        self.one("no longer forbids", "default-src 'none'; ", "")
        self.add("<link>", '<link rel="stylesheet" href="x.css">')
        self.add("<iframe>", '<iframe src="x.html"></iframe>')
        self.add("elsewhere", '<meta http-equiv="refresh" content="0; url=x">')
        self.add("<use> loads", '<svg aria-hidden="true"><use href="https://example.com/a.svg#b"/></svg>')

    def test_every_local_thing_is_there(self):
        self.one("autumn2.jpg is not in site/", 'src="autumn.jpg"', 'src="autumn2.jpg"')
        self.one("federo2.woff2 is not in site/", "federo.woff2", "federo2.woff2")
        self.one("nothing on the page is called #by-hands", 'href="#by-hand"', 'href="#by-hands"')
        self.one("two things are called #reads", 'id="does"', 'id="reads"')

    def test_a_picture_has_the_size_the_page_says(self):
        for height, good in ((760, True), (800, False)):
            (self.site / WAITED[0]).write_bytes(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR" + (1280).to_bytes(4, "big") + height.to_bytes(4, "big"))
            self.assertEqual(self.found(self.shown), [] if good else ["pictures/overview.png is 1280 by 800, and the page says another size"])

    def test_no_script(self):
        self.add("<script>", "<script>1</script>")
        self.add("a script in onclick", '<p onclick="x()">x</p>')
        self.one("a link leads to javascript", "https://github.com/TTTSNB/harvest/releases/latest\"", 'javascript:x"')

    def test_every_picture_has_words(self):
        self.one("no words for the picture autumn.jpg", re.search(r'alt="Autumn[^"]*"', self.shown)[0], 'alt=""')
        self.one("no words for the picture pictures/review.png", re.search(r'alt="The Needs[^"]*"', self.shown)[0], "")
        self.one("no words for a drawing", ' aria-hidden="true"')

    def test_the_button(self):
        self.one("the button", BUTTON, BUTTON.replace("latest/download", "download/v0.1.0"))

        for other in ("https://github.com/TTTSNB/harvest-old/releases", "https://github.com/TTTSNB/harvester"):
            self.add("a link leads to", f'<a href="{other}">Download HARVEST</a>')
        for other in ("releases/download/v0.1.0/HARVEST-setup.exe", "releases/latest/download/update.json"):
            self.add("a second download", f'<a href="https://github.com/TTTSNB/harvest/{other}">x</a>')
        self.one("the button comes before", re.search(r'<p class="small when">.*?</p>', self.shown)[0], "")
        self.one("the button comes before", "sits beside you.", "can be reached.")

    def test_what_protects_him(self):
        for words, less in (("Go on only when the person who looks after HARVEST says so: choose", "Choose"),
                            ("Keep the file only when that person says so. ", ""),
                            ("Sit down together with", "Call"),
                            ("Print this recovery sheet twice", "Print this recovery sheet"),
                            ("HARVEST cannot print it again", "keep it"),
                            (" Nobody can replace this sheet.", ""),
                            (" and the USB stick, one", ", one")):
            self.one("what protects him", words, less)
        self.add("what protects him", "<p>Choose Run anyway.</p>")
        block = re.search(r'<div class="card warn">.*?</div>', self.shown, re.S)[0]
        self.one("the three warnings", block, f"<!-- {block} -->")
        self.one("the three warnings", "2. Windows may say", "4. Windows may say")

    def test_by_hand_is_the_specification(self):
        self.one("By hand", "Press Finish at the end.", "Press Finish.")
        self.one("By hand", spec=SPEC_TEXT.replace("Press Finish at the end.", "Press Finish."))
        self.one("By hand", spec="nothing")
        self.one("By hand", 'id="by-hand"', 'id="hand"')

    def test_the_internet_is_as_in_the_program(self):
        self.one("over the internet", "and once a day, whether", "whether")
        self.one("over the internet", how=HOW_TEXT.replace("and once a day, whether", "whether"))

    def test_nothing_of_a_future_version(self):
        for words in ("Photos come soon.", "The next version reads them.", "HARVEST will read them.", "This is planned.", "It comes with a later update.",
                      "It does not read photos yet.", "Not for now.", "One day it may.", TODAY[0]):
            self.add("not there yet", f"<p>{words}</p>")


if __name__ == "__main__":
    if "--release" in sys.argv:
        found = faults(HTML, SITE, SPEC_TEXT, HOW_TEXT, release=True)
        for fault in found:
            print(f"FAULT {fault}")
        print(f"the page: {len(found)} faults")
        sys.exit(1 if found else 0)
    unittest.main()
