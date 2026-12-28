"""The download page, site/index.html, and the setup page, site/setup.html, against the rules it has to keep (docs/specs/W4-release.md, T10).

  python3 tools/test_site.py             in ci: site/guide.pdf is not there yet, but docs/guide/guide.html, which it is printed from
  python3 tools/test_site.py --release   before the page goes out (pages.yml): the printed guide too

The words of a real person, bank or amount are the matter of tools/privacy_guard.py. Each rule is seen to fail below.
"""
import json, pathlib, re, sys, tempfile, unittest
from html.parser import HTMLParser

ROOT = pathlib.Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
SPEC = ROOT / "docs/specs/W1-updater.md"
HOW = ROOT / "app/src/screens/help/how.json"
# The words of the program that the setup page names: a page with an old name would leave him looking for a button.
NAMED = {"app/src/screens/first/words.ts": (
    "Welcome to HARVEST", "Start", "Print two sheets", "I have no printer", "I have written them", "Print again", "Show the words again",
    "Use your Google Drive", "Use my Google Drive", "Google Drive is not on this PC yet", "Google Drive is not ready yet",
    "Your Google Drive is set up", "Check backup", "Google Drive is not set up yet", "Use it anyway", "Back"),
    "app/src/messages.ts": ("I have a backup", "Add documents", "Needs review", "Start sorting", "File under"),
    "app/src/screens/workbooks/words.ts": ("Your past workbooks", "Which year is it?", "Leave for now")}
BUTTON = "https://github.com/TTTSNB/harvest/releases/latest/download/HARVEST-setup.exe"
PRINTED = "guide.pdf"
SETUP = "setup.html"
SOURCE = ROOT / "docs/guide/guide.html"
# The email loads them from the page's address (W4-release, T12); the page itself does not show them.
EMAILED = tuple(f"pictures/email/{name}.jpg" for name in ("overview", "detail", "export"))
# A tag that loads, runs or shows something of its own. A picture is an <img>, a style is in the page.
FORBIDDEN = {"script", "iframe", "frame", "object", "embed", "link", "base", "form", "video", "audio", "source", "applet"}
LOADS = ("src", "srcset", "poster", "background", "data", "ping")
PROMISE = re.compile(r"\b(soon|coming|upcoming|road ?map|planned|in (the )?future|(next|later|future) (versions?|updates?|releases?)|"
                     r"will (soon|later|then) \w+|we (will|plan)|HARVEST will|yet|for now|one day|some ?day)\b", re.I)
# Where "yet" is the plain truth of today: there is no certificate, and screens and a button of HARVEST are called so.
TODAY = ("HARVEST is new and does not have a paid certificate yet.", "Google Drive is not on this PC yet", "Google Drive is not ready yet", "Google Drive is not set up yet", "Leave for now")
# What protects him. Each stands in one paragraph or step, with all its parts.
PROTECTS = (
    ("Run anyway", "only for the file you downloaded from the setup page", "If you are not sure, stop"),
    ("found a virus or a threat", "Smart App Control blocked the file, stop", "Leave the protection of Windows switched on", "call the person"),
    ("Print two sheets", "HARVEST cannot print it again", "Nobody can replace this sheet",
     "away from the PC, one of them in another building"),
)
WARNINGS = ("1. Your browser may warn", "2. Windows may say \"Windows protected your PC\"", "3. A virus warning, or Smart App Control")
# The setup page: he follows it alone, from the first line to the last. Its parts and presses, in this order.
WAY = ("Part 1. Install HARVEST", "Download HARVEST", "three dots", "small arrow beside Delete", "Keep anyway", "Open file", "More info",
       "Run anyway", "Next three times", "Finish", "Stop and call in these three cases", "Part 2. Print your recovery sheet", "Press Start",
       "Print two sheets", "Type both words of that pair", "Put both sheets away", "Part 3. Connect your Google Drive", "Use my Google Drive",
       "Open Google's page", "Install, and at the end Launch", "Google asks you to sign in", "Check backup", "No fault found.", "look into the folder HARVEST backup", "Part 4. Add your first papers",
       "Your past workbooks", "Start sorting", "If something is different")
GUARDS = (
    "Press Run anyway only for the file you downloaded from this page.",
    "Leave the protection of Windows switched on, and do not try to get around the message.",
    "found a virus or a threat", "Smart App Control blocked it",
    "Nobody can replace this sheet", "read the words to nobody", "Choose your own printer there, not one with PDF in its name",
    "Do not press Delete.", "Check that it says App: HARVEST-setup.exe.", "At the end press Finish", "Press More info.", "Then press Run anyway.",
    "the other into a different building", "Take no photo of them", "Then destroy the sheets you printed before.", "check that it names Google LLC",
    "the Google account that is on your phone", "without opening it in Excel", "Do not press Use it anyway.", "there is no Keep to press",
    "Send nothing before that.",
)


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


def size(head):
    """Width and height of a PNG or WebP from its first 30 bytes, in words as an <img> has them."""
    if head[:4] == b"\x89PNG":
        return tuple(str(int.from_bytes(head[i:i + 4], "big")) for i in (16, 20))
    if head[8:16] == b"WEBPVP8X":
        return tuple(str(int.from_bytes(head[i:i + 3], "little") + 1) for i in (24, 27))
    if head[8:16] == b"WEBPVP8 ":
        return tuple(str(int.from_bytes(head[i:i + 2], "little") & 0x3FFF) for i in (26, 28))
    return None


def by_hand(spec):
    """The quoted lines under "By hand" in the specification: a sentence, then numbered steps."""
    found = re.search(r"^\*\*By hand\.\*\*.*\n((?:>.*\n)+)", spec, re.M)
    return [plain(re.sub(r"^>\s*(\d+\.\s+)?", "", line)) for line in found[1].splitlines()] if found else []


def common(page, site, button):
    """What holds for both pages: nothing from elsewhere, everything there, words for every picture, one button."""
    out = []
    if not any(a.get("href") == PRINTED for t, a in page.tags if t == "a"):
        out.append("no link to the guide")

    for tag, attrs in page.tags:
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
    styles = "\n".join(page.styles + [a["style"] or "" for _, a in page.tags if "style" in a])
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
        elif name != PRINTED and not (site / name).is_file():
            out.append(f"{name} is not in site/")
    for tag, attrs in page.tags:
        file = site / attrs["src"] if tag == "img" and local(attrs.get("src")) else None
        real = size(file.read_bytes()[:30]) if file and file.is_file() else None
        if real and real != (attrs.get("width"), attrs.get("height")):
            out.append(f"{attrs['src']} is {' by '.join(real)}, and the page says another size")
    out += [f"two things are called #{i}" for i in sorted({i for i in page.ids if page.ids.count(i) > 1})]

    policy = [a.get("content", "") for t, a in page.tags if t == "meta" and a.get("http-equiv") == "Content-Security-Policy"]
    if len(policy) != 1 or "default-src 'none'" not in policy[0] or "script-src" in policy[0] or "http" in policy[0]:
        out.append("the page no longer forbids everything from outside")
    if [a.get("href") for t, a in page.tags if t == "a" and a.get("class") == "button"] != [button]:
        out.append(f"the button does not lead to {button}")
    text = plain(" ".join(page.words + [a.get("alt") or "" for _, a in page.tags] + [a.get("content") or "" for t, a in page.tags if t == "meta"]))
    for words in TODAY:
        text = text.replace(words, "", 1 if words == TODAY[0] else -1)
    return out + [f"it speaks of what is not there yet: {m[0]}" for m in PROMISE.finditer(text)]


def setup_faults(html, site):
    """The page he follows alone (site/setup.html)."""
    page = Page(html)
    out, seen, at = common(page, site, BUTTON), plain("".join(page.words)), 0
    for step in WAY:
        found = seen.find(step, at)
        if found < 0:
            out.append(f"a step is gone, or stands in another place: {step}")
        else:
            at = found + len(step)
    out += [f"what protects him is gone or cut: {words}" for words in GUARDS if words not in seen]
    if any("hidden" in a or "none" in (a.get("style") or "") for _, a in page.tags):
        out.append("something on the page is hidden")
    bold = {plain(b) for b in re.findall(r"<b[^>]*>(.*?)</b>", html)} | set(re.findall(r'"([^"]+)"', seen))
    for file, names in NAMED.items():
        source = plain((ROOT / file).read_text(encoding="utf-8")).replace('"', "'")
        out += [f"{file} no longer says: {name}" for name in names if f"'{name}'" not in source]
        out += [f"the page does not name: {name}" for name in names if name not in bold]
    return out


def faults(html, site, spec, how, release=False, source=SOURCE):
    page = Page(html)
    out = common(page, site, SETUP)
    printed = site / PRINTED
    if not source.is_file():
        out.append("there is no guide to print")
    if release and not (printed.is_file() and printed.read_bytes()[:5] == b"%PDF-"):
        out.append(f"{PRINTED} is not printed: the page cannot go out")
    out += [f"{name} is not in site/: the email shows it" for name in EMAILED if not (site / name).is_file()]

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
    return out


def local(address):
    return bool(address) and not re.match(r"[a-z][a-z0-9+.-]*:|//|/|\\", address, re.I) and ".." not in address


HTML, SETUP_HTML, SPEC_TEXT, HOW_TEXT = (p.read_text(encoding="utf-8") for p in (SITE / "index.html", SITE / SETUP, SPEC, HOW))


class Site(unittest.TestCase):
    def test_the_page_keeps_every_rule(self):
        self.assertEqual(faults(HTML, SITE, SPEC_TEXT, HOW_TEXT), [])

    def test_the_setup_page_keeps_every_rule(self):
        self.assertEqual(setup_faults(SETUP_HTML, SITE), [])

    def test_every_gap_named_in_a_comment_is_in_the_list(self):
        listed = set(re.findall(r"^\| (G\d+) \|", (ROOT / "docs/measurements/not-yet-seen.md").read_text(encoding="utf-8"), re.M))
        named = {g for c in re.findall(r"<!--(.*?)-->", SETUP_HTML, re.S) for g in re.findall(r"\bG\d+\b", c)}
        self.assertTrue(named)
        self.assertEqual(named - listed, set())

    def test_each_rule_of_the_setup_page_fails(self):
        def one(why, old, new=""):
            self.assertIn(old, SETUP_HTML)
            found = setup_faults(SETUP_HTML.replace(old, new), SITE)
            self.assertTrue(any(re.search(why, f) for f in found), f"{why!r} not in {found}")
        one("the button", BUTTON, BUTTON.replace("latest/download", "download/v0.1.0"))
        one("a step is gone.*Keep anyway", "Keep anyway", "Keep")
        one("a step is gone.*sign in", "Google asks you to sign in")
        one("a step is gone.*Part 2", "Part 2. Print", "Print")
        one("what protects him.*Run anyway", "Press Run anyway only for the file you downloaded from this page.")
        one("what protects him.*PDF", ", not one with PDF in its name,")
        one("what protects him.*protection", "Leave the protection of Windows switched on")
        one("what protects him.*accountant|Send nothing", "Send nothing before that.")
        one("something on the page is hidden", '<li><p>Edge asks once more', '<li hidden><p>Edge asks once more')
        one("the page does not name: Start sorting", "<b>Start sorting</b>", "<b>Begin</b>")
        one("what protects him.*Use it anyway", "Do not press <b>Use it anyway</b>.")
        for file, name in (("app/src/messages.ts", "Start sorting"),):
            NAMED[file] += ("No such button",)
            self.addCleanup(NAMED.__setitem__, file, NAMED[file][:-1])
            self.assertIn(f"{file} no longer says: No such button", setup_faults(SETUP_HTML, SITE))
        one("says another size", 'width="718"', 'width="700"')
        one("no words for the picture", re.search(r'alt="The first window[^"]*"', SETUP_HTML)[0], 'alt=""')
        one("not in site/", "setup/run.webp", "setup/runs.webp")
        one("not there yet", "</main>", "<p>Photos come soon.</p></main>")
        one("<script>", "</main>", "<script>1</script></main>")
        one("a link leads to", "</main>", '<a href="https://example.com">x</a></main>')


class EachRuleFails(unittest.TestCase):
    """The page of today with one thing wrong. In a folder of its own, so it holds whatever is in site/."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.site = pathlib.Path(tmp.name)
        for file in SITE.rglob("*"):
            to = self.site / file.relative_to(SITE)
            to.parent.mkdir(parents=True, exist_ok=True)
            if file.is_file():
                to.write_bytes(b"x")
        (self.site / PRINTED).write_bytes(b"%PDF-1.4")
        self.shown = HTML
        self.assertEqual(self.found(HTML, release=True), [])

    def found(self, html, spec=SPEC_TEXT, how=HOW_TEXT, release=False, source=SOURCE):
        return faults(html, self.site, spec, how, release, source)

    def one(self, why, old="", new="", **more):
        """With `old` put as `new` there is a fault that says `why`."""
        self.assertIn(old, self.shown)
        found = self.found(self.shown.replace(old, new, 1) if old else self.shown, **more)
        self.assertTrue(any(re.search(why, f) for f in found), f"{why!r} not in {found}")

    def add(self, why, tag):
        self.one(why, "</main>", tag + "</main>")

    def test_the_guide_and_the_pictures_of_the_email(self):
        self.one("no link to the guide", 'href="guide.pdf"', 'href="#reads"')
        self.one("no guide to print", source=self.site / "none.html")
        for wrong in (b"x", None):
            (self.site / PRINTED).write_bytes(wrong) if wrong else (self.site / PRINTED).unlink()
            self.one("guide.pdf is not printed", release=True)
            self.assertEqual(self.found(HTML), [])
        for name in EMAILED:
            (self.site / name).unlink()
            self.one(f"{name} is not in site/: the email")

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
        file = self.site / "pictures/overview.webp"
        riff = b"RIFF\0\0\0\0WEBP"
        for wide, good in ((1952, True), (1950, False)):
            w, h, more = (wide - 1).to_bytes(3, "little"), (1178).to_bytes(3, "little"), wide.to_bytes(2, "little") + (1179).to_bytes(2, "little")
            for head in (riff + b"VP8X" + bytes(8) + w + h, riff + b"VP8 " + bytes(10) + more,
                         b"\x89PNG" + bytes(12) + wide.to_bytes(4, "big") + (1179).to_bytes(4, "big")):
                file.write_bytes(head)
                self.assertEqual(self.found(HTML), [] if good else ["pictures/overview.webp is 1950 by 1179, and the page says another size"])

    def test_no_script(self):
        self.add("<script>", "<script>1</script>")
        self.add("a script in onclick", '<p onclick="x()">x</p>')
        self.one("a link leads to javascript", "https://github.com/TTTSNB/harvest/releases/latest\"", 'javascript:x"')

    def test_every_picture_has_words(self):
        self.one("no words for the picture autumn.jpg", re.search(r'alt="Autumn[^"]*"', self.shown)[0], 'alt=""')
        self.one("no words for the picture pictures/review.webp", re.search(r'alt="The Needs[^"]*"', self.shown)[0], "")
        self.one("no words for a drawing", ' aria-hidden="true"')

    def test_the_button(self):
        self.one("the button", 'class="button" href="setup.html"', f'class="button" href="{BUTTON}"')

        for other in ("https://github.com/TTTSNB/harvest-old/releases", "https://github.com/TTTSNB/harvester"):
            self.add("a link leads to", f'<a href="{other}">Download HARVEST</a>')
        for other in ("releases/download/v0.1.0/HARVEST-setup.exe", "releases/latest/download/update.json"):
            self.add("a second download", f'<a href="https://github.com/TTTSNB/harvest/{other}">x</a>')

    def test_what_protects_him(self):
        for words, less in ((", but only for the file you downloaded from the setup page", ""),
                            ("Leave the protection of Windows switched on", "Go on"),
                            ("blocked the file, stop.", "blocked the file."),
                            ("Print two sheets", "Print"),
                            ("HARVEST cannot print it again", "keep it"),
                            (" Nobody can replace this sheet.", ""),
                            ("away from the PC, one of them in another building", "keep them near the PC")):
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
        found = faults(HTML, SITE, SPEC_TEXT, HOW_TEXT, release=True) + setup_faults(SETUP_HTML, SITE)
        for fault in found:
            print(f"FAULT {fault}")
        print(f"the pages: {len(found)} faults")
        sys.exit(1 if found else 0)
    unittest.main()
