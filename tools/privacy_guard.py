#!/usr/bin/env python3
"""Stops real records from reaching the public repository.

Checks file names and contents, including text inside zip-based files (xlsx, docx) and PDFs.
Generic patterns run everywhere. A private word list, kept outside the repository, adds the
owner's names, accounts and vendors: set HARVEST_DENYLIST or use the default path below.
Usage: privacy_guard.py [--staged | --all | --history] [--require-denylist]
"""
import hashlib, io, os, pathlib, re, subprocess, sys, zipfile, zlib

DENY = pathlib.Path(os.environ.get("HARVEST_DENYLIST", "~/Workspace/development/_private/harvest-corpus/denylist.txt")).expanduser()
PATTERNS = {
    "social security number": rb"(?<![\d.-])(?!000|666|9\d\d)\d{3}-(?!00)\d{2}-(?!0000)\d{4}(?![\d-])",
    "tax id": rb"(?<![\w.-])\d{2}-\d{7}(?![\w-])",
    "card number": rb"(?<![\w.-])(?:4\d{3}|5[1-5]\d{2}|6011)([ -]?)\d{4}\1\d{4}\1\d{4}(?![\w.-])",
    "email address": rb"(?i)(?<![\w.@/+-])(?!noreply@)[a-z0-9][\w.+-]*@(?!users\.noreply\.github\.com|example\.(?:com|org))(?:[a-z0-9-]+\.)+(?:com|org|net|edu|gov|io|cloud)\b",
    "home folder": rb"/Users/(?!runner\b)[a-z][\w.-]+",
    "private key": rb"-----BEGIN [A-Z ]*PRIVATE KEY-----",
    "drive link": rb"drive\.google\.com/(?:drive/folders|file/d)/[\w-]{15,}",
}
RECORD_TYPES = {".pdf", ".xlsx", ".xls", ".csv", ".tsv", ".sqlite", ".db", ".zip", ".heic", ".bmp"}
ALLOWED_RECORD_DIRS = ("fixtures/synthetic/",)
SELF = "tools/privacy_guard.py"
# Published word lists we ship unchanged: ordinary English words can equal a private word. Exempt from
# the private list only while the bytes are exactly the published ones; every other check still runs.
PUBLISHED = {"2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda": "BIP-39 English word list"}
git = lambda *a: subprocess.run(["git", *a], capture_output=True, check=True).stdout


def words():
    if not DENY.exists():
        return []
    out = []
    for line in DENY.read_text().splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            out.append(re.compile(rb"(?i)(?<![a-z0-9])" + re.escape(line.encode()) + rb"(?![a-z0-9])"))
    return out


def layers(name, data, depth=0):
    """The bytes themselves, then anything readable packed inside them."""
    yield name, data
    if depth > 2:
        return
    if data[:2] == b"PK":
        try:
            with zipfile.ZipFile(io.BytesIO(data)) as z:
                for i in z.infolist():
                    if i.file_size < 50_000_000:
                        yield from layers(f"{name}!{i.filename}", z.read(i), depth + 1)
        except zipfile.BadZipFile:
            yield name + " (unreadable archive)", b"UNREADABLE"
    elif data[:4] == b"%PDF":
        for m in re.finditer(rb"stream\r?\n(.*?)endstream", data, re.S):
            try:
                yield name + "!stream", zlib.decompress(m[1])
            except zlib.error:
                pass


def check(path, data, deny):
    found = []
    if hashlib.sha256(data).hexdigest() in PUBLISHED:
        deny = [p for p in deny if p.search(path.encode())]
    ext = pathlib.PurePosixPath(path).suffix.lower()
    if ext in RECORD_TYPES and not path.startswith(ALLOWED_RECORD_DIRS):
        found.append((path, "record-type file outside fixtures/synthetic"))
    for name, blob in layers(path, data):
        # Embedded images are random text; long base64 runs would match short words by chance.
        text = re.sub(rb"base64,[A-Za-z0-9+/=]+", b"base64,", blob)
        for label, p in PATTERNS.items():
            if path != SELF and re.search(p, text):
                found.append((name, label))
        for n, p in enumerate(deny, 1):
            if p.search(text) or p.search(name.encode()):
                found.append((name, f"private word, list line {n}"))
    return found


def targets(mode):
    if mode == "--history":
        seen = set()
        for line in git("rev-list", "--objects", "--all").decode().splitlines():
            sha, _, path = line.partition(" ")
            if path and sha not in seen and git("cat-file", "-t", sha).strip() == b"blob":
                seen.add(sha)
                yield path, git("cat-file", "blob", sha)
        for sha in git("rev-list", "--all").decode().split():
            yield f"commit {sha[:10]}", git("show", "-s", "--format=%an %ae %cn %ce%n%B", sha)
    else:
        args = ["diff", "--cached", "--name-only", "--diff-filter=ACMR", "-z"] if mode == "--staged" else ["ls-files", "-z"]
        for path in filter(None, git(*args).decode().split("\0")):
            yield path, git("show", f":{path}")


def main(argv):
    mode = next((a for a in argv if a in ("--staged", "--all", "--history")), "--all")
    deny = words()
    if "--require-denylist" in argv and not deny:
        print(f"privacy guard: private word list missing at {DENY}. Refusing to continue.")
        return 2
    count, found = 0, []
    for path, data in targets(mode):
        count += 1
        found += check(path, data, deny)
    for name, why in sorted(set(found)):
        print(f"BLOCKED  {name}: {why}")  # never prints the matched text
    print(f"privacy guard: {count} items, {len(deny)} private words, {len(set(found))} problems")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
