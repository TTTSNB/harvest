"""tools/pictures.py on invented pictures: the PNG reader and writer, the halving, the squeeze to a size, and what the tool refuses."""
import contextlib, importlib.util, io, json, pathlib, random, struct, tempfile, unittest, zlib

spec = importlib.util.spec_from_file_location("pictures", pathlib.Path(__file__).with_name("pictures.py"))
tool = importlib.util.module_from_spec(spec); spec.loader.exec_module(tool)


def png(width, rows, colour=2, kinds=None):
    """A PNG of these RGB (or RGBA) rows, each row with the filter of `kinds` (0 to 4), made here by the book and not by the tool."""
    step = 3 if colour == 2 else 4
    raw, before = bytearray(), bytes(width * step)
    for n, row in enumerate(rows):
        kind = (kinds or [0])[n % len(kinds or [0])]
        out = bytearray()
        for i, v in enumerate(row):
            a = row[i - step] if i >= step else 0
            b = before[i]
            c = before[i - step] if i >= step else 0
            if kind == 0:
                p = 0
            elif kind == 1:
                p = a
            elif kind == 2:
                p = b
            elif kind == 3:
                p = (a + b) >> 1
            else:
                guess = a + b - c
                pa, pb, pc = abs(guess - a), abs(guess - b), abs(guess - c)
                p = a if pa <= pb and pa <= pc else b if pb <= pc else c
            out.append((v - p) & 255)
        raw += bytes([kind]) + out
        before = bytes(row)
    head = struct.pack(">IIBBBBB", width, len(rows), 8, colour, 0, 0, 0)
    return tool.SIGNATURE + tool.chunk(b"IHDR", head) + tool.chunk(b"IDAT", zlib.compress(bytes(raw))) + tool.chunk(b"IEND", b"")


def noise(width, height, seed=1):
    rng = random.Random(seed)
    return [bytearray(rng.randrange(256) for _ in range(width * 3)) for _ in range(height)]


def flat(width, height, colours):
    return [bytearray(sum((list(colours[(x // 8 + y // 8) % len(colours)]) for x in range(width)), [])) for y in range(height)]


class Reader(unittest.TestCase):
    def test_every_filter_is_undone(self):
        rows = noise(17, 12)
        for kinds in ([0], [1], [2], [3], [4], [0, 1, 2, 3, 4]):
            self.assertEqual(tool.read_png(png(17, rows, kinds=kinds)), (17, 12, rows), kinds)

    def test_see_through_pixels_are_taken_over_white(self):
        rows = [bytearray([255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 0, 0])]
        self.assertEqual(tool.read_png(png(3, rows, colour=6))[2], [bytearray([255, 0, 0, 0, 0, 255, 255, 255, 255])])

    def test_what_is_not_read_is_said(self):
        for data, words in ((b"GIF89a", "not a PNG"), (tool.SIGNATURE + tool.chunk(b"IEND", b""), "no header")):
            with self.assertRaisesRegex(tool.Refused, words):
                tool.read_png(data)
        head = lambda depth, colour, interlace: tool.SIGNATURE + tool.chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, depth, colour, 0, 0, interlace))
        for data in (head(16, 2, 0), head(8, 3, 0), head(8, 2, 1)):
            with self.assertRaisesRegex(tool.Refused, "only 8-bit RGB"):
                tool.read_png(data)
        short = tool.SIGNATURE + tool.chunk(b"IHDR", struct.pack(">IIBBBBB", 4, 4, 8, 2, 0, 0, 0)) + tool.chunk(b"IDAT", zlib.compress(b"\0" * 5))
        with self.assertRaisesRegex(tool.Refused, "not the size"):
            tool.read_png(short)
        wrong = png(2, [bytearray(6)], kinds=[0]).replace(zlib.compress(bytes([0]) + bytes(6)), zlib.compress(bytes([9]) + bytes(6)))
        with self.assertRaisesRegex(tool.Refused, "unknown filter 9"):
            tool.read_png(wrong)


class Writer(unittest.TestCase):
    def test_what_is_written_is_read_back(self):
        rows = flat(40, 24, [(250, 245, 235), (20, 100, 90), (60, 40, 30)])
        self.assertEqual(tool.read_png(tool.write_png(40, 24, rows))[2], rows)
        colours = [(250, 245, 235), (20, 100, 90), (60, 40, 30)]
        at = [bytearray((x // 8 + y // 8) % 3 for x in range(40)) for y in range(24)]
        palette_png = tool.write_png(40, 24, at, palette=colours)
        # A palette picture has the colour type 3: read it as the pixels it stands for, through a plain copy.
        kinds = {kind: body for kind, body in tool.chunks(palette_png)}
        self.assertEqual((kinds[b"IHDR"][9], kinds[b"PLTE"]), (3, bytes(sum(map(list, colours), []))))

    def test_halving_is_the_mean_of_four(self):
        rows = [bytearray([0, 0, 0, 4, 8, 12, 100, 100, 100, 200, 200, 200]), bytearray([8, 8, 8, 4, 0, 4, 100, 100, 100, 200, 200, 255])]
        self.assertEqual(tool.halve(4, 2, rows), (2, 1, [bytearray([4, 4, 6, 150, 150, 164])]))

    def test_a_few_colours_are_kept_as_they_are(self):
        rows = flat(64, 32, [(250, 245, 235), (20, 100, 90), (60, 40, 30)])
        data, how = tool.squeeze(64, 32, rows, 10_000)
        self.assertIn("3 colours, all of them", how)
        self.assertLessEqual(len(data), 10_000)

    def test_many_colours_keep_the_commonest_exactly(self):
        rows = flat(200, 100, [(250, 245, 235), (20, 100, 90)])
        rng = random.Random(3)
        for y in range(0, 100, 7):
            for x in range(0, 600, 3):
                rows[y][x] = rng.randrange(256)
        counts = tool.commonest(200, rows)
        self.assertGreater(len(counts), 256)
        data, how = tool.squeeze(200, 100, rows, 60_000)
        self.assertIn("256 colours", how)
        self.assertLessEqual(len(data), 60_000)
        palette = tool.palette_of(counts, 192)
        self.assertEqual(len(palette), 256)
        self.assertIn((250, 245, 235), palette)
        self.assertIn((20, 100, 90), palette)

    def test_a_smooth_picture_is_rounded_until_it_fits(self):
        # A gradient has a thousand colours and no letters: rounding makes long runs, the palette does not.
        rows = [bytearray(v for x in range(256) for v in (x, y * 4, (x + y) % 256)) for y in range(64)]
        counts = tool.commonest(256, rows)
        palette = tool.palette_of(counts, 64)
        by_palette = len(tool.write_png(256, 64, tool.indexed(rows, palette, counts), palette))
        by_rounding = len(tool.write_png(256, 64, tool.posterise(rows, 4)))
        self.assertLess(by_rounding, by_palette)
        data, how = tool.squeeze(256, 64, rows, (by_palette + by_rounding) // 2)
        self.assertRegex(how, r"\d bits a colour")
        self.assertLessEqual(len(data), (by_palette + by_rounding) // 2)
        with self.assertRaisesRegex(tool.Refused, "no rounding"):
            tool.squeeze(256, 64, rows, 100)

    def test_a_palette_picture_is_the_nearest_colour_of_each_pixel(self):
        palette = [(0, 0, 0), (255, 255, 255)]
        rows = [bytearray([10, 10, 10, 250, 250, 250, 0, 0, 0])]
        counts = tool.commonest(3, rows)
        self.assertEqual(tool.indexed(rows, palette, counts), [bytearray([0, 1, 0])])


class Run(unittest.TestCase):
    def artifact(self, root, faults=(), leave=None, big=2000):
        folder = pathlib.Path(root) / "artifact"
        pictures = []
        for group, names in (("site", tool.SITE), ("guide", tool.GUIDE)):
            (folder / group).mkdir(parents=True, exist_ok=True)
            for name in names:
                if (group, name) == leave:
                    continue
                width = big if group == "site" else 30
                (folder / group / f"{name}.png").write_bytes(png(width, flat(width, 4, [(250, 245, 235), (20, 100, 90)])))
                pictures.append({"group": group, "name": name})
        (folder / "pictures.json").write_text(json.dumps({"pictures": pictures, "faults": list(faults)}))
        return folder

    def test_the_site_is_made_half_as_wide_and_the_guide_is_copied(self):
        with tempfile.TemporaryDirectory() as root:
            folder = self.artifact(root)
            site, guide = pathlib.Path(root) / "site", pathlib.Path(root) / "guide"
            with contextlib.redirect_stdout(io.StringIO()) as said:
                made = tool.run(folder, site, guide, 200)
            self.assertEqual(len(made), 11)
            self.assertEqual({p.name for p in site.iterdir()}, {f"{n}.png" for n in tool.SITE})
            self.assertEqual((guide / "backup.png").read_bytes(), (folder / "guide" / "backup.png").read_bytes())
            self.assertIn("as taken", said.getvalue())
            self.assertTrue(all(p.stat().st_size <= 200 * 1024 for p in site.iterdir()))

    def test_nothing_is_written_when_a_picture_is_missing_or_wrong(self):
        for kwargs, words in (
            ({"leave": ("guide", "export")}, "guide/export.png is not in the artifact"),
            ({"faults": ['site/documents.png names the day it was taken: "Dec 5, 2026"']}, "names the day"),
            ({"faults": ['guide/backup.png names the user of the machine: "someone"']}, "names the user"),
        ):
            with tempfile.TemporaryDirectory() as root:
                folder = self.artifact(root, **kwargs)
                with self.assertRaisesRegex(tool.Refused, words):
                    tool.run(folder, pathlib.Path(root) / "site", pathlib.Path(root) / "guide", 200)
                self.assertFalse((pathlib.Path(root) / "site").exists() or (pathlib.Path(root) / "guide").exists())

    def test_no_manifest_is_no_artifact(self):
        with tempfile.TemporaryDirectory() as root:
            with self.assertRaisesRegex(tool.Refused, "cannot be read"):
                tool.check(pathlib.Path(root))

    def test_the_command_says_so_and_ends_with_one(self):
        with tempfile.TemporaryDirectory() as root:
            folder = self.artifact(root, leave=("site", "detail"))
            with contextlib.redirect_stderr(io.StringIO()) as said:
                self.assertEqual(tool.main([str(folder), "--site", f"{root}/s", "--guide", f"{root}/g"]), 1)
            self.assertIn("site/detail.png is not in the artifact", said.getvalue())
            folder = self.artifact(root)
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(tool.main([str(folder), "--site", f"{root}/s", "--guide", f"{root}/g", "--limit", "100"]), 0)


if __name__ == "__main__":
    unittest.main()
