#!/usr/bin/env python3
"""Gets the pinned PDFium library into vendor/ and checks it. Standard library only.

Usage: fetch_pdfium.py [--target T]. The pins live in crates/core/pdfium.lock and nowhere else.
"""
import argparse, hashlib, http.client, pathlib, platform, shutil, sys, tarfile, tempfile, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
LOCK = ROOT / "crates" / "core" / "pdfium.lock"
VENDOR = ROOT / "vendor"


class FetchError(Exception):
    pass


def this_target():
    return {("Darwin", "arm64"): "aarch64-apple-darwin",
            ("Windows", "AMD64"): "x86_64-pc-windows-msvc"}.get((platform.system(), platform.machine()), "unsupported")


def pin(lock_text, target):
    for line in lock_text.splitlines():
        fields = line.split(" ")
        if len(fields) == 5 and fields[0] == target:
            return fields[1:]
    raise FetchError(f"no pin for {target}")


def file_hash(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def download(url, path):
    try:
        with urllib.request.urlopen(url, timeout=60) as reply, open(path, "wb") as out:
            shutil.copyfileobj(reply, out)
    except (OSError, http.client.HTTPException) as e:
        raise FetchError(f"download failed: {e}") from e


def is_license(name):
    parts = name.split("/")
    if name == "LICENSE":
        return True
    return len(parts) == 2 and parts[0] == "licenses" and parts[1] not in ("", ".", "..") \
        and not any(c in parts[1] for c in "\\:")


def unpack(archive, member, out):
    """Writes the named member and the license texts, one by one; nothing else leaves the archive."""
    with tarfile.open(archive, "r:gz") as tar:
        wanted = {i.name: i for i in tar.getmembers() if i.isreg() and (i.name == member or is_license(i.name))}
        if member not in wanted:
            raise FetchError("the archive has no such member")
        for name, info in wanted.items():
            path = out / (pathlib.PurePosixPath(name).name if name == member else name)
            path.parent.mkdir(parents=True, exist_ok=True)
            with tar.extractfile(info) as source, open(path, "wb") as sink:
                shutil.copyfileobj(source, sink)


def fetch(lock_text, target, vendor_dir):
    url, archive_hash, member, library_hash = pin(lock_text, target)
    vendor_dir = pathlib.Path(vendor_dir)
    final = vendor_dir / "pdfium" / target
    library = final / pathlib.PurePosixPath(member).name
    if library.is_file() and file_hash(library) == library_hash:
        return library
    vendor_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=vendor_dir, prefix="tmp-") as tmp:
        archive, out = pathlib.Path(tmp, "archive"), pathlib.Path(tmp, "out")
        download(url, archive)
        if file_hash(archive) != archive_hash:
            raise FetchError("the archive hash does not match the pin")
        try:
            unpack(archive, member, out)
        except (tarfile.TarError, EOFError) as e:
            raise FetchError(f"the archive cannot be read: {e}") from e
        if file_hash(out / library.name) != library_hash:
            raise FetchError("the library hash does not match the pin")
        final.parent.mkdir(exist_ok=True)
        if final.exists():
            shutil.rmtree(final)
        out.rename(final)
    return library


def main(argv=None):
    args = argparse.ArgumentParser(description="Get the pinned PDFium library.")
    args.add_argument("--target", default=this_target())
    target = args.parse_args(argv).target
    try:
        library = fetch(LOCK.read_text(encoding="utf-8"), target, VENDOR)
    except (FetchError, OSError) as e:
        print(f"fetch_pdfium: {e}", file=sys.stderr)
        return 1
    print(f"fetch_pdfium: ready at {library}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
