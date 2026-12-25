#!/usr/bin/env python3
"""Turns the artifact of the `pictures` job (app.yml, docs/specs/W4-release.md T9) into the pictures the repository keeps.

    python3 tools/pictures.py <folder of the artifact> [--site site/pictures] [--guide docs/guide/pictures] [--limit 200]

The artifact holds `pictures.json` and `site/*.png`, `guide/*.png`, each taken at 1280 by 800 CSS pixels with device scale 2.
The seven pictures of the download page are made half as wide, with as many colours as keep each under the limit in KB, in the
PNG form (nothing is loaded from outside, no tool but the standard library). The four of the guide are copied as they are, at the
resolution it needs. Nothing is written if a picture is missing, or names the day it was taken or the user of the machine.
"""
import argparse, json, pathlib, struct, sys, zlib

SITE = ["overview", "documents", "review", "detail", "export", "settings-backup", "how-it-works"]
GUIDE = ["documents", "backup", "review", "export"]
SIGNATURE = b"\x89PNG\r\n\x1a\n"


class Refused(Exception):
    pass


def chunks(data):
    if data[:8] != SIGNATURE:
        raise Refused("not a PNG")
    at = 8
    while at < len(data):
        size, kind = struct.unpack(">I4s", data[at:at + 8])
        yield kind, data[at + 8:at + 8 + size]
        at += 12 + size


def read_png(data):
    """(width, height, rows of RGB bytes) of an 8-bit PNG without interlacing, as a browser writes it."""
    header, idat = None, []
    for kind, body in chunks(data):
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat.append(body)
    if header is None:
        raise Refused("no header")
    width, height, depth, colour, _, _, interlace = header
    if depth != 8 or colour not in (2, 6) or interlace:
        raise Refused(f"only 8-bit RGB or RGBA without interlacing is read, this is depth {depth}, colour {colour}, interlace {interlace}")
    step = 3 if colour == 2 else 4
    raw = zlib.decompress(b"".join(idat))
    stride = width * step
    if len(raw) != (stride + 1) * height:
        raise Refused("the pixels are not the size the header says")
    rows, before = [], bytearray(stride)
    for y in range(height):
        kind, line = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        if kind == 1:
            for i in range(step, stride):
                line[i] = (line[i] + line[i - step]) & 255
        elif kind == 2:
            line = bytearray((a + b) & 255 for a, b in zip(line, before))
        elif kind == 3:
            for i in range(stride):
                line[i] = (line[i] + (((line[i - step] if i >= step else 0) + before[i]) >> 1)) & 255
        elif kind == 4:
            for i in range(stride):
                a, b, c = (line[i - step] if i >= step else 0), before[i], (before[i - step] if i >= step else 0)
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        elif kind != 0:
            raise Refused(f"unknown filter {kind}")
        before = line
        rows.append(line)
    if step == 4:
        # Over white, which is what a page shows behind a see-through pixel.
        rows = [bytearray(v for i in range(0, len(r), 4) for v in _over_white(r[i], r[i + 1], r[i + 2], r[i + 3])) for r in rows]
    return width, height, rows


def _over_white(r, g, b, a):
    return tuple((v * a + 255 * (255 - a) + 127) // 255 for v in (r, g, b))


def chunk(kind, body):
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)


def _cost(line):
    return sum(v if v < 128 else 256 - v for v in line)


def filtered(rows, step):
    """Each row with the filter (none, left or up) that leaves it the smallest numbers."""
    out, before = bytearray(), bytes(len(rows[0]))
    for row in rows:
        left = bytes((row[i] - (row[i - step] if i >= step else 0)) & 255 for i in range(len(row)))
        up = bytes((a - b) & 255 for a, b in zip(row, before))
        best = min(((_cost(row), 0, row), (_cost(left), 1, left), (_cost(up), 2, up)), key=lambda c: c[:2])
        out += bytes([best[1]]) + bytes(best[2])
        before = row
    return bytes(out)


def write_png(width, height, rows, palette=None):
    """A PNG of the rows: RGB, or with a palette the rows hold one index a pixel."""
    head = struct.pack(">IIBBBBB", width, height, 8, 3 if palette else 2, 0, 0, 0)
    body = [chunk(b"IHDR", head)]
    if palette:
        body.append(chunk(b"PLTE", b"".join(bytes(c) for c in palette)))
    body.append(chunk(b"IDAT", zlib.compress(filtered(rows, 1 if palette else 3), 9)))
    body.append(chunk(b"IEND", b""))
    return SIGNATURE + b"".join(body)


def halve(width, height, rows):
    """Each pixel the mean of four: the picture half as wide and as high (an odd last row or column is dropped)."""
    w, h = width // 2, height // 2
    out = []
    for y in range(h):
        a, b = rows[2 * y], rows[2 * y + 1]
        line = bytearray(w * 3)
        for channel in range(3):
            line[channel::3] = bytes(
                (p + q + r + s + 2) >> 2
                for p, q, r, s in zip(a[channel::6], a[channel + 3::6], b[channel::6], b[channel + 3::6])
            )
        out.append(line)
    return w, h, out


def posterise(rows, keep):
    """The colours rounded to a step, so that a picture of a few flat colours and soft letters has few."""
    step = 256 >> keep
    table = bytes(min(255, ((v + step // 2) // step) * step) for v in range(256))
    return [bytearray(row.translate(table)) for row in rows]


def commonest(width, rows):
    """The colours of the picture and how often each stands in it."""
    counts = {}
    for row in rows:
        for colour in zip(row[0::3], row[1::3], row[2::3]):
            counts[colour] = counts.get(colour, 0) + 1
    return counts


def palette_of(counts, exact=192):
    """The colours that most pixels have, exactly, and a few that make up the rest evenly: flat parts and letters stay as they are."""
    top = [c for c, _ in sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))[:exact]]
    cube = [(r, g, b) for r in (16, 80, 176, 240) for g in (16, 80, 176, 240) for b in (16, 80, 176, 240)]
    return (top + cube)[:256]


def indexed(rows, palette, counts):
    """The rows as indexes into the palette: the nearest colour for those that are not in it."""
    at = {c: i for i, c in enumerate(palette)}
    near = {}
    for colour in counts:
        if colour in at:
            continue
        # Many colours differ by a little: the nearest is found once for each 5 bits of each.
        key = (colour[0] >> 3, colour[1] >> 3, colour[2] >> 3)
        if key not in near:
            r, g, b = (key[0] << 3) + 4, (key[1] << 3) + 4, (key[2] << 3) + 4
            near[key] = min(range(len(palette)), key=lambda i: 2 * (palette[i][0] - r) ** 2 + 4 * (palette[i][1] - g) ** 2 + 3 * (palette[i][2] - b) ** 2)
        at[colour] = near[key]
    return [bytearray(at[c] for c in zip(row[0::3], row[1::3], row[2::3])) for row in rows]


def squeeze(width, height, rows, limit):
    """The PNG that is at most `limit` bytes with the most colours it can keep, and how it was made."""
    counts = commonest(width, rows)
    if len(counts) <= 256:
        palette = sorted(counts)
        data = write_png(width, height, indexed(rows, palette, counts), palette)
        if len(data) <= limit:
            return data, f"{len(palette)} colours, all of them"
    else:
        for exact in (192, 128, 64):
            palette = palette_of(counts, exact)
            data = write_png(width, height, indexed(rows, palette, counts), palette)
            if len(data) <= limit:
                return data, f"256 colours, {exact} of the picture's own"
    # Last: every colour rounded, so that fewer differ.
    for keep in (6, 5, 4):
        pixels = posterise(rows, keep)
        data = write_png(width, height, pixels)
        if len(data) <= limit:
            return data, f"{keep} bits a colour"
    raise Refused(f"no rounding of the colours brings the picture under {limit} bytes")


def check(folder):
    """The manifest of the artifact, and what is wrong with it: a missing picture, a day, a user."""
    try:
        manifest = json.loads((folder / "pictures.json").read_text())
    except (OSError, ValueError) as why:
        raise Refused(f"{folder}/pictures.json cannot be read: {why}")
    wrong = list(manifest.get("faults", []))
    made = {(p["group"], p["name"]) for p in manifest.get("pictures", [])}
    for group, names in (("site", SITE), ("guide", GUIDE)):
        for name in names:
            if (group, name) not in made or not (folder / group / f"{name}.png").is_file():
                wrong.append(f"{group}/{name}.png is not in the artifact")
    if wrong:
        raise Refused("nothing was written:\n" + "\n".join(f"  {line}" for line in wrong))
    return manifest


def run(folder, site, guide, limit):
    folder, site, guide = pathlib.Path(folder), pathlib.Path(site), pathlib.Path(guide)
    check(folder)
    made = []
    for name in SITE:
        width, height, rows = read_png((folder / "site" / f"{name}.png").read_bytes())
        if width >= 2000:
            width, height, rows = halve(width, height, rows)
        data, keep = squeeze(width, height, rows, limit * 1024)
        made.append((site / f"{name}.png", data, f"{width} by {height}, {keep}"))
    for name in GUIDE:
        made.append((guide / f"{name}.png", (folder / "guide" / f"{name}.png").read_bytes(), "as taken"))
    for target, data, how in made:
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        print(f"{target}  {len(data) / 1024:.0f} KB  {how}")
    return [target for target, _, _ in made]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("folder", help="the folder of the artifact `harvest-pictures`")
    parser.add_argument("--site", default="site/pictures")
    parser.add_argument("--guide", default="docs/guide/pictures")
    parser.add_argument("--limit", type=int, default=200, help="most KB of a picture of the page")
    args = parser.parse_args(argv)
    try:
        run(args.folder, args.site, args.guide, args.limit)
    except Refused as why:
        print(f"pictures: {why}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
