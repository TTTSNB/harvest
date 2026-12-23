"""The fetch tool against a local server and invented archives. No real network, no real PDFium."""
import hashlib, http.server, importlib.util, io, os, pathlib, tarfile, tempfile, threading, unittest
from unittest import mock

spec = importlib.util.spec_from_file_location("fetch_pdfium", pathlib.Path(__file__).with_name("fetch_pdfium.py"))
tool = importlib.util.module_from_spec(spec); spec.loader.exec_module(tool)

TARGET = "invented-system"
MEMBER = "lib/libthing.so"
LIBRARY = b"invented library bytes " * 400


def sha(data):
    return hashlib.sha256(data).hexdigest()


def archive(files, links=()):
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w:gz") as tar:
        for name, data in files.items():
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
        for name, points_at in links:
            info = tarfile.TarInfo(name)
            info.type, info.linkname = tarfile.SYMTYPE, points_at
            tar.addfile(info)
    return out.getvalue()


GOOD = archive({MEMBER: LIBRARY, "LICENSE": b"terms", "licenses/part.txt": b"part terms",
                "include/x.h": b"header", "licenses/../escape.txt": b"no", "licenses/deep/er.txt": b"no"},
               links=[("licenses/link.txt", "../LICENSE")])


class Fetch(unittest.TestCase):
    def setUp(self):
        self.body, self.sent, self.requests = GOOD, None, 0
        test = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                test.requests += 1
                self.send_response(200)
                self.send_header("Content-Length", str(len(test.body)))
                self.end_headers()
                self.wfile.write(test.body[:test.sent])

            def log_message(self, *a):
                pass

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.vendor = pathlib.Path(self.tmp.name, "vendor")
        self.url = f"http://127.0.0.1:{self.server.server_port}/thing.tgz"
        env = mock.patch.dict(os.environ, {"no_proxy": "*", "NO_PROXY": "*"})
        env.start()
        self.addCleanup(env.stop)

    def lock(self, body=GOOD, library=LIBRARY, member=MEMBER, end="\n"):
        return f"other-system x {'0' * 64} y {'0' * 64}{end}{TARGET} {self.url} {sha(body)} {member} {sha(library)}{end}"

    def left(self):
        return sorted(p.relative_to(self.vendor).as_posix() for p in self.vendor.rglob("*"))

    def fetched(self, lock):
        try:
            return tool.fetch(lock, TARGET, self.vendor)
        except tool.FetchError as e:
            self.fail(f"fetch failed: {e}")

    def refused(self, lock, why):
        with self.assertRaisesRegex(tool.FetchError, why):
            tool.fetch(lock, TARGET, self.vendor)
        self.assertEqual(self.left(), [])

    def test_good_archive_gives_the_library_and_licenses_only(self):
        path = self.fetched(self.lock(end="\r\n"))
        self.assertEqual(path, self.vendor / "pdfium" / TARGET / "libthing.so")
        self.assertEqual(path.read_bytes(), LIBRARY)
        root = f"pdfium/{TARGET}"
        self.assertEqual(self.left(), ["pdfium", root, f"{root}/LICENSE", f"{root}/libthing.so",
                                       f"{root}/licenses", f"{root}/licenses/part.txt"])

    def test_correct_file_present_means_no_request(self):
        self.fetched(self.lock())
        self.fetched(self.lock())
        self.assertEqual(self.requests, 1)

    def test_wrong_file_present_is_replaced(self):
        path = self.vendor / "pdfium" / TARGET / "libthing.so"
        path.parent.mkdir(parents=True)
        path.write_bytes(b"stale")
        self.fetched(self.lock())
        self.assertEqual(path.read_bytes(), LIBRARY)

    def test_wrong_archive_hash(self):
        self.refused(self.lock(body=b"something else"), "archive hash")

    def test_archive_is_not_opened_before_its_hash_is_checked(self):
        self.body = b"not an archive at all"
        self.refused(self.lock(), "archive hash")

    def test_wrong_library_hash(self):
        self.refused(self.lock(library=b"something else"), "library hash")

    def test_missing_member(self):
        self.refused(self.lock(member="lib/absent.so"), "member")

    def test_member_that_is_a_link(self):
        self.body = archive({"LICENSE": b"terms"}, links=[(MEMBER, "../LICENSE")])
        self.refused(self.lock(body=self.body), "member")

    def test_cut_download(self):
        self.sent = len(GOOD) // 2
        self.refused(self.lock(), "download|archive hash")

    def test_unpinned_system(self):
        self.refused("other-system a b c d\n", "no pin")
        self.assertEqual(self.requests, 0)

    def test_exit_code_is_1_on_failure_and_0_on_success(self):
        lock = pathlib.Path(self.tmp.name, "pins")
        lock.write_text(self.lock(library=b"something else"))
        with mock.patch.object(tool, "LOCK", lock), mock.patch.object(tool, "VENDOR", self.vendor), \
                mock.patch("sys.stderr", io.StringIO()), mock.patch("sys.stdout", io.StringIO()):
            self.assertEqual(tool.main(["--target", TARGET]), 1)
            self.assertEqual(self.left(), [])
            lock.write_text(self.lock())
            self.assertEqual(tool.main(["--target", TARGET]), 0)

    def test_default_target_is_this_machine(self):
        for system, machine, want in [("Darwin", "arm64", "aarch64-apple-darwin"),
                                      ("Windows", "AMD64", "x86_64-pc-windows-msvc"),
                                      ("Linux", "x86_64", "unsupported")]:
            with mock.patch("platform.system", return_value=system), mock.patch("platform.machine", return_value=machine):
                self.assertEqual(tool.this_target(), want)


if __name__ == "__main__":
    unittest.main()
