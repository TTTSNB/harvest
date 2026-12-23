"""Each planted item must be caught, and ordinary project text must not be."""
import hashlib, importlib.util, io, pathlib, re, unittest, unittest.mock, zipfile, zlib

spec = importlib.util.spec_from_file_location("guard", pathlib.Path(__file__).with_name("privacy_guard.py"))
guard = importlib.util.module_from_spec(spec); spec.loader.exec_module(guard)
WORD = [re.compile(rb"(?i)(?<![a-z0-9])zebulon quill(?![a-z0-9])")]
SSN = "-".join(["219", "09", "9999"])

def why(path, data): return {w.split(",")[0] for _, w in guard.check(path, data.encode() if isinstance(data, str) else data, WORD)}
def zipped(text):
    b = io.BytesIO()
    with zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED) as z: z.writestr("xl/sharedStrings.xml", text)
    return b.getvalue()

class Guard(unittest.TestCase):
    def test_catches_planted_items(self):
        for label, text in {"social security number": SSN, "tax id": "12-" + "3456789", "card number": " ".join(["4111"] + ["1111"] * 3),
                            "email address": "someone" + "@" + "mail.com", "home folder": "/Users/" + "pat/x", "drive link": "drive.google.com/file/d/" + "a" * 20}.items():
            self.assertIn(label, why("docs/a.md", f"text {text} text"), label)
    def test_private_words_in_text_and_names(self):
        self.assertTrue(why("a.md", "paid ZEBULON quill today")); self.assertTrue(why("notes/Zebulon Quill.md", "x"))
        self.assertFalse(why("a.md", "zebulon quillfeather"))
    def test_looks_inside_workbooks_and_pdfs(self):
        self.assertIn("social security number", why("fixtures/synthetic/a.xlsx", zipped(SSN)))
        pdf = b"%PDF-1.4\n1 0 obj<<>>stream\n" + zlib.compress(b"(Zebulon Quill)") + b"\nendstream"
        self.assertTrue(why("fixtures/synthetic/a.pdf", pdf))
    def test_record_files_only_in_the_synthetic_folder(self):
        self.assertTrue(why("docs/statement.csv", "a,b")); self.assertFalse(why("fixtures/synthetic/s.csv", "a,b"))
    def test_ordinary_text_passes(self):
        self.assertFalse(why("a.md", "2025-12-05 1,234.56 v0.10.9 seq 000-12-3456 me@users.noreply.github.com"))
        self.assertFalse(why("a.md", "noreply" + "@" + "vendor.com")); self.assertTrue(why("a.md", "pat.noreply" + "@" + "vendor.com"))
    def test_a_published_word_list_is_exempt_only_while_unchanged(self):
        data = b"zoo\nzebulon quill\n"
        self.assertTrue(why("list.txt", data))
        with unittest.mock.patch.dict(guard.PUBLISHED, {hashlib.sha256(data).hexdigest(): "invented list"}):
            self.assertFalse(why("list.txt", data))
            self.assertTrue(why("list.txt", data + b"\n"))
            self.assertTrue(why("Zebulon Quill.txt", data))

if __name__ == "__main__": unittest.main()
