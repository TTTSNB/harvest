"""release.py with stand-ins for gh, git, npm and cargo that replay answers in the shape of the real
ones (recorded with gh 2.62). No network, no key, no tag. All values are invented.

With --signer, also: the list builder of release.py, the pinned `tauri signer` with a throwaway key
and crates/update/examples/check.rs accept each other.
"""
import contextlib, hashlib, importlib.util, io, json, os, pathlib, re, shutil, sys, tarfile, tempfile, unittest, zipfile
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
spec = importlib.util.spec_from_file_location("release", HERE / "release.py")
tool = importlib.util.module_from_spec(spec); spec.loader.exec_module(tool)

REAL = "TTTSNB/harvest"
OTHER = "someone/harvest-rehearsal"
V = "0.1.2"
HEAD = "a1" * 20
MAIN_PUB, SPARE_PUB = b"invented main public key\n", b"invented spare public key\n"
INSTALLER = b"invented installer " * 50
# The address of the help mailbox. example.org is one the guard lets through, so a second one that
# it does find is put together here: written out, it would be found in this file.
HELP = "help@example.org"
FOUND = "help@" + "example" + ".net"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def archive(files):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as z:
        # Of a fixed time: two archives of the same files are the same bytes.
        for name, data in files.items():
            z.writestr(zipfile.ZipInfo(name), data)
    return out.getvalue()


def sums(data):
    return f"{sha(data)}  HARVEST-setup.exe\n".encode()


class World:
    """What GitHub, git and the signer would hold. `writes` lists every command that changes something."""

    def __init__(self, repo=REAL):
        self.repo, self.writes, self.calls = repo, [], []
        self.signed_in, self.dirty = True, b""
        self.head = self.origin_main = HEAD
        self.tags = {"v0.1.0": "c3" * 20}          # on the remote
        self.local_tags = dict(self.tags)
        self.releases = {"v0.1.0": {"draft": False, "assets": {}}}
        self.immutable = True
        self.rule = {"id": 7, "name": "tags", "target": "tag", "enforcement": "active",
                     "conditions": {"ref_name": {"include": ["refs/tags/v*"], "exclude": []}},
                     "rules": [{"type": "deletion"}, {"type": "non_fast_forward"}]}
        self.ci = [self.a_run(11, "ci"), self.a_run(12, "app")]
        self.build = [{"databaseId": 31, "headSha": HEAD, "event": "push", "status": "completed",
                       "conclusion": "success"}]
        self.files = {"HARVEST-setup.exe": INSTALLER, "SHA256SUMS.txt": sums(INSTALLER)}
        self.artifact_name, self.digest, self.expired = "harvest-windows-release", None, False
        self.committed = {
            "Cargo.toml": b'[workspace]\n[workspace.package]\nversion = "0.1.2"\nedition = "2021"\n',
            "docs/releases/0.1.2.json": json.dumps(["Statements from a second bank layout are read."]).encode(),
            "crates/update/keys/main.pub": MAIN_PUB,
            "crates/update/keys/spare.pub": SPARE_PUB,
        }
        self.push_fails = self.signer_fails = self.check_fails = False
        self.served = {}                           # url -> bytes, after publishing
        self.remote_holds = b""                    # of a repository to rehearse against
        self.secrets = [tool.HELP_ENV]             # the names of the repository's secrets
        self.private = self.missing = False        # the repository to rehearse against
        self.live = None                           # the copy that a rehearsal works in: its files are the commits
        self.latest = None                         # which release the newest address gives, once there is one
        self.latest_refused = self.pre_refused = self.main_push_fails = False
        self.made = 0
        self.node = "v24.1.0"

    @staticmethod
    def a_run(number, name, conclusion="success", status="completed", event="push"):
        return {"databaseId": number, "workflowName": name, "status": status, "conclusion": conclusion,
                "event": event}

    def state(self):
        return json.dumps([self.tags, self.local_tags,
                           {t: [r["draft"], {n: sha(d) for n, d in r["assets"].items()}]
                            for t, r in self.releases.items()}], sort_keys=True)

    def run(self, args, *, cwd, env=None, capture=True, quiet=False):
        args = [str(a) for a in args]
        self.calls.append((args, env, capture))
        ok = lambda out=b"": (0, out if isinstance(out, bytes) else out.encode())
        no = (1, b"")
        match args:
            case ["gh", "auth", "status"]:
                return ok() if self.signed_in else no
            case ["git", "status", "--porcelain"]:
                return ok(self.dirty)
            case ["git", "remote", "get-url", "origin"]:
                return ok(f"https://github.com/{self.repo}.git\n")
            case ["git", "fetch", "origin", "main"]:
                return ok()
            case ["git", "rev-parse", "HEAD"]:
                return ok(self.head + "\n")
            case ["git", "rev-parse", "refs/remotes/origin/main"]:
                return ok(self.origin_main + "\n")
            case ["git", "tag", "-l"]:
                return ok("".join(t + "\n" for t in self.local_tags))
            case ["git", "ls-remote", "--tags", "origin"]:
                return ok("".join(f"{c}\trefs/tags/{t}\n" for t, c in self.tags.items()))
            case ["git", "ls-remote", url] if url.startswith("https://github.com/"):
                return ok(self.remote_holds)
            case ["git", "show", what]:
                path = what.split(":", 1)[1]
                if self.live:
                    file = pathlib.Path(self.live, path)
                    return ok(file.read_bytes()) if file.is_file() else no
                return ok(self.committed[path]) if path in self.committed else no
            case ["git", "tag", "-d", tag]:
                self.writes.append(args); del self.local_tags[tag]; return ok()
            case ["git", "tag", tag, commit]:
                self.writes.append(args); self.local_tags[tag] = self.head if commit == "HEAD" else commit
                return ok()
            case ["git", "push", "origin", ref]:
                self.writes.append(args)
                if self.push_fails:
                    return no
                tag = ref.removeprefix("refs/tags/"); self.tags[tag] = self.local_tags[tag]; return ok()
            case ["gh", "api", path]:
                return self.api(path)
            case ["gh", "release", "list", "-R", repo, "--limit", _, "--json", "tagName,isDraft"]:
                assert repo == self.repo
                return ok(json.dumps([{"tagName": t, "isDraft": r["draft"]} for t, r in self.releases.items()]))
            case ["gh", "release", "create", tag, "-R", repo, "--draft", "--verify-tag", "--title", _,
                  "--notes-file", _, *files]:
                self.writes.append(args)
                assert repo == self.repo and tag in self.tags
                self.releases[tag] = {"draft": True,
                                      "assets": {pathlib.Path(f).name: pathlib.Path(f).read_bytes() for f in files}}
                return ok()
            case ["gh", "release", "download", tag, "-R", _, "-D", folder]:
                for name, data in self.releases[tag]["assets"].items():
                    pathlib.Path(folder, name).write_bytes(data)
                return ok()
            case ["gh", "release", "edit", tag, "-R", repo, "--draft=false", "--latest"]:
                self.writes.append(args)
                release = self.releases[tag]; release["draft"] = False
                base = f"https://github.com/{repo}/releases"
                for name, data in release["assets"].items():
                    self.served[f"{base}/download/{tag}/{name}"] = data
                self.point_latest(tag)
                return ok()
            case ["gh", "release", "edit", tag, "-R", _, "--latest"]:
                if self.latest_refused:
                    return no
                self.writes.append(args); self.point_latest(tag); return ok()
            case ["gh", "release", "edit", tag, "-R", _, "--prerelease"]:
                if self.pre_refused:
                    return no
                self.writes.append(args); self.releases[tag]["pre"] = True
                self.point_latest(next(t for t, r in reversed(self.releases.items()) if not r["draft"] and not r.get("pre")))
                return ok()
            case ["gh", "run", "list", "-R", _, "--commit", commit, "--json", _, "--limit", _]:
                return ok(json.dumps(self.ci if commit == self.head else []))
            case ["gh", "run", "list", "-R", _, "--workflow", "release.yml", "--branch", branch, "--json", _,
                  "--limit", _]:
                return ok(json.dumps([{**r, "headSha": self.tags.get(branch, r["headSha"])} for r in self.build]
                                     if self.live else self.build))
            case ["gh", "run", "watch", number, "-R", _]:
                for run in self.build:
                    if str(run["databaseId"]) == number:
                        run["status"] = "completed"
                return ok()
            case ["npm", "--prefix", _, "ci"]:
                self.writes.append(args)
                marker = pathlib.Path(cwd, "app/node_modules/.package-lock.json")
                marker.parent.mkdir(parents=True, exist_ok=True); marker.write_text("{}")
                return ok()
            case ["npm", "--prefix", _, "run", "tauri", "signer", "sign", "--", "-f", key,
                  "--app-version", version, file]:
                self.writes.append(args)
                if self.signer_fails:
                    return no
                signature = f"signature of {sha(pathlib.Path(file).read_bytes())} {version} {key}"
                pathlib.Path(file + ".sig").write_text("c2lnbmF0dXJl" + signature.encode().hex())
                return ok()
            case ["cargo", "run", "--quiet", "--locked", "-p", "harvest-update", "--example", "check", "--", *rest]:
                return self.check(rest)
            # What a rehearsal does besides: its own copy, its own commits, the six commands run in it.
            case ["node", "--version"]:
                return ok(self.node + "\n")
            case ["gh", "secret", "list", "-R", repo, "--json", "name"]:
                assert repo == self.repo
                return ok(json.dumps([{"name": n} for n in self.secrets]))
            case ["git", "archive", "--format=tar", "-o", out, "HEAD"]:
                with tarfile.open(out, "w") as t:
                    for p in sorted(pathlib.Path(cwd).rglob("*")):
                        if p.is_file() and "node_modules" not in p.parts:
                            t.add(p, arcname=p.relative_to(cwd).as_posix())
                return ok()
            case ["npm", "--prefix", _, "run", "tauri", "signer", "generate", "--", "--ci", "-w", path]:
                self.writes.append(args)
                name = pathlib.Path(path).name
                pathlib.Path(path).write_text(f"private {name}")
                pathlib.Path(f"{path}.pub").write_bytes(f"public {name}\n".encode())
                return ok()
            case ["git", "init", "-q", "-b", "main"] | ["git", "remote", "add", "origin", _] | ["git", "add", "-A"]:
                return ok()
            case ["git", "-c", *_, "commit", "-q", "-m", _]:
                self.made += 1; self.head = f"{self.made + 16:02x}" * 20
                return ok()
            case ["git", "push", "-q", "-u", "origin", "main"]:
                self.writes.append(args)
                if self.main_push_fails:
                    return no
                self.origin_main, self.remote_holds = self.head, b"x\trefs/heads/main\n"
                return ok()
            case [exe, script, command, version, *extra] if exe == sys.executable and str(script).endswith("release.py"):
                src = pathlib.Path(script).parent.parent
                self.live = src
                with mock.patch.object(tool, "ROOT", src):
                    return tool.main([command, version, *extra]), b""
        raise AssertionError(f"not a command the stand-ins know: {args}")

    def point_latest(self, tag):
        self.latest = tag
        base = f"https://github.com/{self.repo}/releases"
        for name, data in self.releases[tag]["assets"].items():
            self.served[f"{base}/latest/download/{name}"] = data

    def api(self, path):
        ok = lambda value: (0, json.dumps(value).encode())
        if re.fullmatch(r"repos/[^/]+/[^/]+", path):
            return (1, b"") if self.missing else ok({"full_name": path[6:], "private": self.private})
        root = f"repos/{self.repo}/"
        assert path.startswith(root), path
        match path.removeprefix(root).split("/"):
            case ["immutable-releases"]:
                return ok({"enabled": self.immutable, "enforced_by_owner": False})
            case ["rulesets"]:
                return ok([{k: self.rule[k] for k in ("id", "name", "target", "enforcement")}] if self.rule else [])
            case ["rulesets", "7"]:
                return ok(self.rule)
            case ["actions", "runs", _, "artifacts"]:
                digest = self.digest or "sha256:" + sha(archive(self.files))
                return ok({"total_count": 1, "artifacts": [{
                    "id": 99, "name": self.artifact_name, "expired": self.expired, "digest": digest,
                    "workflow_run": {"id": 31, "head_sha": self.head}}]})
            case ["actions", "artifacts", "99", "zip"]:
                return 0, archive(self.files)
        raise AssertionError(path)

    def check(self, rest):
        match rest:
            case ["get", url, _, out]:
                if url not in self.served:
                    return 1, b""
                pathlib.Path(out).write_bytes(self.served[url])
                return 0, b""
            case ["release", update, installer, main, spare]:
                keys = pathlib.Path(main).read_bytes(), pathlib.Path(spare).read_bytes()
                data = json.loads(pathlib.Path(update).read_bytes())
                inside = json.loads(tool.base64.b64decode(data["release"]))
                right = inside["sha256"] == sha(pathlib.Path(installer).read_bytes())
                made_here = bool(self.live and all(keys) and keys[0] != keys[1])   # the keys of a rehearsal
                return (0 if right and (keys == (MAIN_PUB, SPARE_PUB) or made_here) and not self.check_fails else 1), b""
        raise AssertionError(rest)


class Base(unittest.TestCase):
    repo = REAL

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = pathlib.Path(tmp.name)
        self.root = self.tmp / "repo"
        self.put("Cargo.toml", '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "0.1.2"\nedition = "2021"\n'
                 '\n[dependencies.x]\nversion = "0.1.2"\n')
        self.put("Cargo.lock", 'version = 4\n\n[[package]]\nname = "harvest-core"\nversion = "0.1.2"\n\n'
                 '[[package]]\nname = "sha2"\nversion = "0.1.2"\nsource = "registry+https://example.com"\n\n'
                 '[[package]]\nname = "harvest-update"\nversion = "0.1.2"\ndependencies = [\n "sha2",\n]\n')
        self.put("app/package-lock.json", "{}")
        self.put("app/node_modules/.package-lock.json", "{}")
        self.key = self.put("keys/main.key", "not a key")
        self.world = World(self.repo)
        self.answers, self.asked = [], []
        self.releases = self.tmp / "harvest-releases"
        deny = [tool.re.compile(rb"(?i)forbiddenword")]
        env = mock.patch.dict(os.environ, {tool.HELP_ENV: HELP})
        env.start(); self.addCleanup(env.stop)
        for target, value in [("ROOT", self.root), ("RELEASES", self.releases), ("run", self.world.run),
                              ("ask", self.ask), ("sleep", lambda s: None), ("today", lambda: "2031-03-09"),
                              ("denied_words", lambda: deny), ("which", lambda name: f"/usr/bin/{name}")]:
            patch = mock.patch.object(tool, target, value, create=True)
            patch.start(); self.addCleanup(patch.stop)

    def put(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path

    def ask(self, prompt):
        self.asked.append(prompt)
        return self.answers.pop(0) if self.answers else ""

    def tree(self):
        return {str(p.relative_to(self.tmp)): sha(p.read_bytes()) for p in self.tmp.rglob("*") if p.is_file()}

    def call(self, *argv):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            code = tool.main(list(argv))
        self.out = out.getvalue()
        return code

    def done(self, *argv):
        self.assertEqual(self.call(*argv), 0, self.out)

    def refused(self, *argv, saying):
        before, files, writes = self.world.state(), self.tree(), len(self.world.writes)
        self.assertEqual(self.call(*argv), 1, self.out)
        self.assertIn(saying, self.out)
        self.assertEqual(self.world.state(), before, "tag, draft and release are as they were")
        self.assertEqual(self.tree(), files)
        return self.world.writes[writes:]

    # The way up to a given step.
    def tagged(self):
        self.done("tag", V)

    def fetched(self):
        self.tagged(); self.done("fetch", V)

    def drafted(self):
        self.fetched(); self.answers = [V]; self.done("draft", V, "--key", str(self.key))

    def published(self):
        self.drafted(); self.done("publish", V)

    def folder(self):
        return self.releases / V


class All(Base):
    def test_the_six_commands(self):
        self.done("prepare", "0.1.3")
        self.done("tag", V)
        self.assertEqual(self.world.tags[f"v{V}"], HEAD)
        self.done("fetch", V)
        self.assertIn(sha(INSTALLER), self.out)
        self.assertEqual((self.folder() / "HARVEST-setup.exe").read_bytes(), INSTALLER)
        self.answers = [V]
        self.done("draft", V, "--key", str(self.key))
        release = self.world.releases[f"v{V}"]
        self.assertTrue(release["draft"])
        self.assertEqual(sorted(release["assets"]), ["HARVEST-setup.exe", "SHA256SUMS.txt", "update.json"])
        inside = json.loads(tool.base64.b64decode(json.loads(release["assets"]["update.json"])["release"]))
        self.assertEqual(inside, {
            "format": 1, "app": "io.github.tttsnb.harvest", "version": V, "from": "0.1.0",
            "made": "2031-03-09", "commit": HEAD, "size": len(INSTALLER), "sha256": sha(INSTALLER),
            "notes": ["Statements from a second bank layout are read."]})
        self.done("publish", V)
        self.assertFalse(self.world.releases[f"v{V}"]["draft"])
        self.done("confirm", V)
        self.assertIn("public and right", self.out)

    def test_every_command_wants_gh_a_clean_tree_and_a_proper_version(self):
        self.published()
        for command in ("prepare", "tag", "fetch", "draft", "publish", "confirm"):
            self.world.signed_in = False
            self.refused(command, V, saying="not signed in")
            self.world.signed_in, self.world.dirty = True, b" M Cargo.toml\n"
            self.refused(command, V, saying="not clean")
            self.world.dirty = b""
            for bad in ("0.1", "v0.1.2", "0.1.2-rc1", "00.1.2", "0.0.9", "0.1.2 "):
                self.refused(command, bad, saying="version")

    def test_usage(self):
        for argv in ([], ["tag"], ["release", V], ["tag", V, "extra"], ["draft", V, "--key"]):
            self.assertEqual(self.call(*argv), 2, argv)
        self.assertEqual(self.world.writes, [])


class Prepare(Base):
    def test_it_writes_the_version_and_an_empty_notes_file(self):
        self.done("prepare", "0.2.0")
        self.assertEqual(self.world.writes, [])
        toml = (self.root / "Cargo.toml").read_text()
        self.assertIn('[workspace.package]\nversion = "0.2.0"\n', toml)
        self.assertIn('[dependencies.x]\nversion = "0.1.2"\n', toml)
        lock = (self.root / "Cargo.lock").read_text()
        self.assertEqual(lock.count('version = "0.2.0"'), 2)
        self.assertIn('name = "sha2"\nversion = "0.1.2"', lock)
        self.assertEqual(json.loads((self.root / "docs/releases/0.2.0.json").read_text()), [])
        # Notes that are there are not written over.
        self.put("docs/releases/0.2.0.json", '["Kept."]')
        self.done("prepare", "0.2.0")
        self.assertEqual((self.root / "docs/releases/0.2.0.json").read_text(), '["Kept."]')

    def test_the_version_is_above_every_tag_and_release(self):
        self.refused("prepare", "0.1.0", saying="not above")
        self.world.local_tags["v0.3.0"] = HEAD
        self.refused("prepare", "0.3.0", saying="not above")
        self.world.tags["v0.4.0"] = HEAD
        self.refused("prepare", "0.3.9", saying="not above")
        self.world.releases["v0.5.0"] = {"draft": True, "assets": {}}
        self.refused("prepare", "0.4.1", saying="not above")
        self.world.tags["nightly"] = HEAD
        self.done("prepare", "0.10.0")

    def test_the_two_settings_are_on(self):
        self.world.immutable = False
        self.refused("prepare", "0.2.0", saying="immutable")
        self.world.immutable = True
        good = json.dumps(self.world.rule)
        for change in [{"target": "branch"}, {"enforcement": "disabled"}, {"enforcement": "evaluate"},
                       {"conditions": {"ref_name": {"include": ["refs/tags/x*"], "exclude": []}}},
                       {"conditions": {"ref_name": {"include": ["refs/tags/v*"], "exclude": ["refs/tags/v9*"]}}},
                       {"rules": [{"type": "deletion"}]}, {"rules": [{"type": "update"}]}]:
            self.world.rule = {**json.loads(good), **change}
            self.refused("prepare", "0.2.0", saying="tag rule")
        self.world.rule = None
        self.refused("prepare", "0.2.0", saying="tag rule")
        self.world.rule = {**json.loads(good), "rules": [{"type": "deletion"}, {"type": "update"}],
                           "conditions": {"ref_name": {"include": ["~ALL"], "exclude": []}}}
        self.done("prepare", "0.2.0")


class Tag(Base):
    def test_head_is_origin_main(self):
        self.world.origin_main = "b2" * 20
        self.refused("tag", V, saying="origin/main")

    def test_ci_and_app_are_green_for_that_commit(self):
        good = list(self.world.ci)
        for name, at in (("ci", 0), ("app", 1)):
            for run in (World.a_run(50, name, "failure"), World.a_run(50, name, "cancelled"),
                        World.a_run(50, name, "", "in_progress")):
                self.world.ci = good + [run]               # the newest run counts
                self.refused("tag", V, saying=f"{name} is not green")
            self.world.ci = [r for i, r in enumerate(good) if i != at]
            self.world.ci.append(World.a_run(60, name, event="pull_request"))
            self.refused("tag", V, saying=f"{name} is not green")

    def test_a_red_run_is_named_so_that_it_can_be_looked_at(self):
        self.world.ci = [World.a_run(11, "ci", "failure"), self.world.ci[1]]
        self.refused("tag", V, saying="ci is not green")
        self.assertIn(f"gh run view 11 -R {REAL}", self.out)
        self.assertIn("failure", self.out)

    def test_the_secret_of_the_help_address_must_be_there_or_the_number_is_used_up(self):
        self.world.secrets = ["SOMETHING_ELSE"]
        self.refused("tag", V, saying=f"{tool.HELP_ENV} is not set in {REAL}")
        self.assertIn("used up", self.out)
        self.assertIn(f"gh secret set {tool.HELP_ENV} -R {REAL}", self.out)
        self.assertNotIn(HELP, self.out)

    def test_cargo_and_the_notes_fit(self):
        self.world.committed["Cargo.toml"] = b'[workspace.package]\nversion = "0.1.1"\n'
        self.refused("tag", V, saying="Cargo.toml")
        self.setUp()
        for notes in (b"[]", b'[""]', b'"one"', b"{", b"[1]", json.dumps(["x"] * 9).encode(),
                      json.dumps(["x" * 201]).encode(), b'["two\\nlines"]'):
            self.world.committed["docs/releases/0.1.2.json"] = notes
            self.refused("tag", V, saying="notes")
        del self.world.committed["docs/releases/0.1.2.json"]
        self.refused("tag", V, saying="notes")

    def test_both_keys_are_there_and_of_the_right_kind(self):
        main = "crates/update/keys/main.pub"
        for keys in [(b"", SPARE_PUB), (MAIN_PUB, b"\n"), (MAIN_PUB, MAIN_PUB)]:
            self.world.committed[main], self.world.committed["crates/update/keys/spare.pub"] = keys
            self.refused("tag", V, saying="key")
        self.setUp()
        # Throwaway keys are refused here.
        self.world.committed["crates/update/keys/throwaway.txt"] = sha(MAIN_PUB).encode()
        self.refused("tag", V, saying="throwaway")

    def test_the_tag_does_not_exist_and_a_failed_push_leaves_none(self):
        self.world.local_tags[f"v{V}"] = HEAD
        self.refused("tag", V, saying="already")
        del self.world.local_tags[f"v{V}"]
        self.world.tags[f"v{V}"] = HEAD
        self.refused("tag", V, saying="already")
        del self.world.tags[f"v{V}"]
        self.world.push_fails = True
        self.refused("tag", V, saying="push")


class Show(unittest.TestCase):
    def test_a_file_that_is_not_there_is_an_answer_and_prints_no_error(self):
        """The real git: its "fatal: path ... does not exist" stood on the maintainer's screen at each step."""
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            self.assertIsNone(tool.Release.show(None, "HEAD", "no/such/file"))
        self.assertEqual(err.getvalue(), "")


class Rehearsal(Base):
    repo = OTHER

    def test_only_throwaway_keys_for_another_repository(self):
        self.refused("tag", V, saying="throwaway")
        marker = "crates/update/keys/throwaway.txt"
        self.world.committed[marker] = sha(MAIN_PUB).encode()      # the spare is not named
        self.refused("tag", V, saying="throwaway")
        self.world.committed[marker] = f"{sha(MAIN_PUB)}\n{sha(SPARE_PUB)}\n".encode()
        self.done("tag", V)
        self.done("fetch", V)
        # Its files are kept apart from those of the real releases.
        self.assertTrue((self.releases / "rehearsal-someone-harvest-rehearsal" / V / "HARVEST-setup.exe").is_file())
        self.assertFalse(self.folder().exists())

    def test_rehearse_refuses_the_real_repository_and_one_that_holds_something(self):
        self.world.repo = REAL
        self.refused("rehearse", REAL, saying="never")
        self.refused("rehearse", "tttsnb/HARVEST", saying="never")
        self.refused("rehearse", "not a repository", saying="name")
        self.world.remote_holds = f"{HEAD}\tHEAD\n".encode()
        self.refused("rehearse", "someone/used", saying="holds something")


class Rehearse(Base):
    """`rehearse` from the empty repository to the way back, against the same stand-ins: each of the six
    commands runs in-process in the copy, with the files of the copy as its commits."""
    repo = OTHER
    FIRST, SECOND = "0.1.3", "0.1.4"

    def setUp(self):
        super().setUp()
        self.put("crates/update/keys/main.pub", "")
        self.put("crates/update/keys/spare.pub", "")
        self.world.tags, self.world.local_tags, self.world.releases = {}, {}, {}
        self.world.secrets, self.world.immutable = [], False
        self.versions, self.hooks, self.stops = [self.FIRST, self.SECOND], [], 0
        self.made = self.tmp / "made-by-rehearse"
        real = tempfile.mkdtemp

        def mkdtemp(suffix=None, prefix=None, dir=None):
            if prefix == "harvest-rehearsal-":
                self.made.mkdir()
                return str(self.made)
            return real(suffix, prefix, dir)

        patch = mock.patch.object(tool.tempfile, "mkdtemp", mkdtemp)
        patch.start(); self.addCleanup(patch.stop)

    def ask(self, prompt):
        """The maintainer: types the version that draft asks for, and does what the hooks say at each stop."""
        self.asked.append(prompt)
        if "Type the version" in prompt:
            return self.versions.pop(0)
        if "settings" in prompt or "Press Enter when all" in prompt:
            self.stops += 1
            if self.hooks:
                self.hooks.pop(0)()
        return ""

    def settings(self):
        self.world.immutable = True

    def secret(self):
        self.world.secrets.append(tool.HELP_ENV)

    def both(self):
        self.settings(); self.secret()

    def rehearse(self, hooks=None):
        self.hooks = hooks if hooks is not None else [self.both]
        return self.call("rehearse", OTHER)

    def folder_of(self, version):
        return self.releases / "rehearsal-someone-harvest-rehearsal" / version

    def test_the_first_stop_names_the_secret_and_does_not_go_on_without_it(self):
        self.assertEqual(self.rehearse([self.settings, self.both]), 0, self.out)
        self.assertIn(f"gh secret set {tool.HELP_ENV} -R {OTHER}", self.out)
        self.assertGreaterEqual(self.stops, 2, "the first Enter was not enough: GitHub did not have the secret")
        self.assertIn(f"{tool.HELP_ENV} is not in {OTHER} yet", self.out)
        went = [i for i, (args, _, _) in enumerate(self.world.calls) if args[-2:] == ["prepare", self.FIRST]][0]
        asked = [i for i, (args, _, _) in enumerate(self.world.calls[:went]) if args[:3] == ["gh", "secret", "list"]]
        self.assertGreaterEqual(len(asked), 2, "GitHub was asked once, before and after the secret was set")

    def test_the_settings_are_asked_for_at_the_first_stop_too(self):
        self.assertEqual(self.rehearse([self.secret, self.both]), 0, self.out)
        self.assertIn("immutable releases are not on", self.out)
        self.assertGreaterEqual(self.stops, 2)

    def test_the_address_is_never_printed_or_passed_on(self):
        self.assertEqual(self.rehearse(), 0, self.out)
        self.assertNotIn(HELP, self.out)
        self.assertNotIn(HELP, " ".join(self.asked))
        for args, env, _ in self.world.calls:
            self.assertNotIn(HELP, " ".join(args))
        self.assertIn(f'"${tool.HELP_ENV}"', self.out, "the command takes the address from the environment")

    def test_two_versions_are_published_and_the_first_is_the_newest_again(self):
        self.assertEqual(self.rehearse(), 0, self.out)
        self.assertEqual(sorted(self.world.releases), [f"v{self.FIRST}", f"v{self.SECOND}"])
        self.assertFalse(any(r["draft"] for r in self.world.releases.values()))
        self.assertEqual(self.world.latest, f"v{self.FIRST}")
        newest = self.world.served[f"https://github.com/{OTHER}/releases/latest/download/update.json"]
        self.assertEqual(newest, (self.folder_of(self.FIRST) / "update.json").read_bytes())
        self.assertNotEqual(newest, (self.folder_of(self.SECOND) / "update.json").read_bytes())
        for sentence in (f"GitHub published v{self.FIRST}, and the newest address gives its list.",
                         f"GitHub published v{self.SECOND}, and the newest address gives its list.",
                         f"GitHub made v{self.FIRST} the newest again, and the newest address gives the first list again."):
            self.assertIn(sentence, self.out)
        self.assertIn("The rehearsal went through", self.out)
        self.assertLess(self.out.index(f"published v{self.SECOND}"), self.out.index("the newest again"))

    def test_when_github_refuses_the_newest_the_row_is_answered_by_a_prerelease(self):
        self.world.latest_refused = True
        self.assertEqual(self.rehearse(), 0, self.out)
        self.assertIn(f"GitHub refused to make v{self.FIRST} the newest again", self.out)
        self.assertIn(f"GitHub marked v{self.SECOND} as a pre-release, and the newest address gives the first list again.",
                      self.out)
        self.assertEqual(self.world.latest, f"v{self.FIRST}")
        self.assertIn(f"gh release edit v{self.SECOND} -R", self.out)

    def test_when_github_refuses_both_the_output_says_what_is_left(self):
        self.world.latest_refused = self.world.pre_refused = True
        self.assertEqual(self.rehearse(), 0, self.out)
        self.assertIn(f"GitHub refused to make v{self.FIRST} the newest again", self.out)
        self.assertIn(f"GitHub refused to mark v{self.SECOND} as a pre-release too", self.out)
        self.assertIn("next version number", self.out)
        self.assertNotIn("The rehearsal went through.", self.out)
        self.assertEqual(self.world.latest, f"v{self.SECOND}")

    def test_a_newest_address_that_stays_behind_is_said_so(self):
        # GitHub accepts the change and the address does not follow.
        world, point = self.world, self.world.point_latest
        world.point_latest = lambda tag: None if (tag == f"v{self.FIRST}" and f"v{self.SECOND}" in world.releases) \
            else point(tag)
        self.assertEqual(self.rehearse(), 0, self.out)
        self.assertIn(f"GitHub accepted it, but the newest address does not give the first list again", self.out)
        self.assertNotIn("The rehearsal went through.", self.out)

    def test_a_stop_in_the_middle_says_where_and_how_to_go_on_or_begin_again(self):
        self.world.check_fails = True                            # draft refuses
        self.assertEqual(self.rehearse(), 1, self.out)
        self.assertIn(f"stopped at: draft {self.FIRST}", self.out)
        self.assertIn(str(self.made), self.out)
        self.assertIn(f"python3 tools/release.py draft {self.FIRST}", self.out)
        self.assertIn(str(self.releases / "rehearsal-someone-harvest-rehearsal"), self.out)
        self.assertIn("delete", self.out)
        # A second run against the repository it filled says so, and where the first one's files are.
        self.refused("rehearse", OTHER, saying="holds something")
        self.assertIn("left half done", self.out)

    def test_a_stop_by_the_maintainer_at_a_question_is_a_stop_too(self):
        def interrupt():
            raise KeyboardInterrupt
        self.assertEqual(self.rehearse([interrupt]), 1, self.out)
        self.assertIn("stopped", self.out)
        self.assertIn(str(self.made), self.out)

    def test_a_push_that_github_does_not_take_names_the_two_usual_causes(self):
        self.world.main_push_fails = True
        self.assertEqual(self.rehearse(), 1, self.out)
        self.assertIn("gh auth refresh -s workflow", self.out)

    def test_the_repository_must_be_there_public_and_empty(self):
        self.world.missing = True
        self.refused("rehearse", OTHER, saying=f"gh repo create {OTHER} --public")
        self.world.missing, self.world.private = False, True
        self.refused("rehearse", OTHER, saying="not public")
        self.world.private, self.world.remote_holds = False, b"x\tHEAD\n"
        self.refused("rehearse", OTHER, saying="holds something")

    def test_everything_that_is_missing_here_is_said_before_anything_is_made(self):
        with mock.patch.dict(os.environ):
            del os.environ[tool.HELP_ENV]
            self.refused("rehearse", OTHER, saying=tool.HELP_ENV)
        with mock.patch.object(tool, "which", lambda name: None if name in ("cargo", "npm") else f"/usr/bin/{name}"):
            self.refused("rehearse", OTHER, saying="npm, cargo")
        self.world.node = "v20.11.0"
        self.refused("rehearse", OTHER, saying="22.22.2")
        self.world.node = "v22.22.2"
        self.assertFalse(self.made.exists())

    def test_files_of_an_earlier_rehearsal_of_either_version_are_named(self):
        for version in (self.FIRST, self.SECOND):
            earlier = self.folder_of(version)
            earlier.mkdir(parents=True)
            self.refused("rehearse", OTHER, saying=str(earlier))
            earlier.rmdir()
            shutil.rmtree(earlier.parent)

    def test_an_older_python_that_cannot_filter_a_tar_still_unpacks_the_copy(self):
        real = tool.tarfile.TarFile.extractall

        def old(self, path=".", members=None, *, numeric_owner=False, **kw):
            if kw:
                raise TypeError("extractall() got an unexpected keyword argument 'filter'")
            return real(self, path, members, numeric_owner=numeric_owner)

        with mock.patch.object(tool.tarfile.TarFile, "extractall", old):
            self.assertEqual(self.rehearse(), 0, self.out)

    def test_the_dry_run_reads_and_says_what_it_would_do_for_both_versions(self):
        before = self.world.state()
        self.done("--dry-run", "rehearse", OTHER)
        self.assertEqual(self.world.state(), before)
        text = self.out.replace("\n", " ")
        for words in ("would push that copy", HELP_ENV_WORDS, self.FIRST, self.SECOND, "newest again"):
            self.assertIn(words, text)
        self.assertFalse(self.made.exists())


HELP_ENV_WORDS = "the secret " + tool.HELP_ENV


class Fetch(Base):
    def test_a_red_build_is_named_with_its_run_and_the_usual_cause(self):
        self.world.build = [{**self.world.build[0], "conclusion": "failure"}]
        self.refused("fetch", V, saying="not a green build")
        self.assertIn(f"gh run view 31 -R {REAL}", self.out)
        self.assertIn(f"gh secret set {tool.HELP_ENV} -R {REAL}", self.out)
        self.assertNotIn(HELP, self.out)

    def setUp(self):
        super().setUp()
        self.tagged()

    def test_the_tag_and_the_run(self):
        del self.world.tags[f"v{V}"]
        self.refused("fetch", V, saying="no tag")
        self.world.tags[f"v{V}"] = HEAD
        good = dict(self.world.build[0])
        for change in [{"headSha": "d4" * 20}, {"event": "workflow_dispatch"}, {"conclusion": "failure"}]:
            self.world.build = [good, {**good, "databaseId": 40, **change}]
            self.refused("fetch", V, saying="release.yml")
        self.world.build = []
        self.refused("fetch", V, saying="release.yml")
        # A run that is still going is waited for.
        self.world.build = [{**good, "status": "in_progress"}]
        self.done("fetch", V)

    def test_what_is_downloaded(self):
        self.world.digest = "sha256:" + "0" * 64
        self.refused("fetch", V, saying="SHA-256")
        self.world.digest = None
        self.world.expired = True
        self.refused("fetch", V, saying="artifact")
        self.world.expired, self.world.artifact_name = False, "harvest-windows-installer"
        self.refused("fetch", V, saying="artifact")
        self.world.artifact_name = "harvest-windows-release"
        for files in [{"HARVEST-setup.exe": INSTALLER},
                      {"HARVEST-setup.exe": INSTALLER, "SHA256SUMS.txt": sums(INSTALLER), "more.txt": b"x"},
                      {"../HARVEST-setup.exe": INSTALLER, "SHA256SUMS.txt": sums(INSTALLER)}]:
            self.world.files = files
            self.refused("fetch", V, saying="exactly")
        self.world.files = {"HARVEST-setup.exe": INSTALLER, "SHA256SUMS.txt": sums(b"other")}
        self.refused("fetch", V, saying="SHA256SUMS")
        bad = INSTALLER + b" ForbiddenWord "
        self.world.files = {"HARVEST-setup.exe": bad, "SHA256SUMS.txt": sums(bad)}
        self.refused("fetch", V, saying="privacy")
        # A short word turns up in compressed bytes by chance; it counts in text a person can read.
        short = [*tool.denied_words(), re.compile(rb"(?i)(?<![a-z0-9])Zq7(?![a-z0-9])")]
        with mock.patch.object(tool, "denied_words", lambda: short):
            for text in [b"\x00\x01paid to Zq7 on Monday\x02", "paid to Zq7 on Monday".encode("utf-16-le")]:
                bad = INSTALLER + text
                self.world.files = {"HARVEST-setup.exe": bad, "SHA256SUMS.txt": sums(bad)}
                self.refused("fetch", V, saying="privacy")
            self.assertEqual(tool.private(b"\x93\x00-Zq7*\x01\xfe" * 9, short), [])
        self.world.files = {"HARVEST-setup.exe": INSTALLER, "SHA256SUMS.txt": sums(INSTALLER)}
        with mock.patch.object(tool, "denied_words", lambda: []):
            self.refused("fetch", V, saying="word list")


class HelpAddress(Base):
    """docs/specs/W3-help.md section 2: the installer holds the one address of the maintainer, and no other."""

    def setUp(self):
        super().setUp()
        self.tagged()

    def fetch_with(self, *parts, address=FOUND, saying=None):
        installer = INSTALLER + b" ".join(parts)
        self.world.files = {"HARVEST-setup.exe": installer, "SHA256SUMS.txt": sums(installer)}
        os.environ[tool.HELP_ENV] = address
        if saying:
            return self.refused("fetch", V, saying=saying)
        self.done("fetch", V)

    def test_the_one_address_is_allowed(self):
        self.fetch_with(b"mail " + FOUND.encode() + b" now")
        self.assertTrue((self.folder() / "HARVEST-setup.exe").is_file())

    def test_the_one_address_is_allowed_as_utf_16_and_at_the_end_of_a_sentence(self):
        self.fetch_with(("write to " + FOUND).encode("utf-16-le"), (FOUND + ".").encode())

    def test_another_address_is_refused(self):
        other = ("other@" + "example" + ".net").encode()
        self.fetch_with(b"x " + other + b" y", saying="email address")

    def test_the_one_and_another_are_refused(self):
        self.fetch_with(FOUND.encode(), b"other@" + FOUND.split("@")[1].encode(), saying="email address")

    def test_the_other_in_another_form_is_refused(self):
        for other in [b"x" + FOUND.encode(), FOUND.encode() + b".au", b"x." + FOUND.encode(),
                      FOUND.encode().upper(), ("other@" + "example" + ".net").encode("utf-16-le")]:
            self.fetch_with(other, saying="email address")

    def test_the_allowed_address_is_taken_out_whole(self):
        # A near address inside a longer one must not be hidden by taking the allowed one out of it.
        self.fetch_with(b"see " + FOUND.encode() + b" and a" + FOUND.encode(), saying="email address")

    def test_none_set_or_not_plain_is_refused(self):
        for address in ["", "not an address", FOUND + "\n", "a@b", FOUND + ",x@example.org", "<" + FOUND + ">"]:
            os.environ[tool.HELP_ENV] = address
            self.refused("fetch", V, saying=tool.HELP_ENV)
            self.assertNotIn(address.strip() or "\0", self.out, "the value is never printed")
        del os.environ[tool.HELP_ENV]
        self.refused("fetch", V, saying=tool.HELP_ENV)

    def test_each_step_that_meets_the_built_program_knows_its_help_address(self):
        """The build puts the address in; a step that looks at the program without it takes it for a fault (2026-12-28, v0.1.0)."""
        text = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        steps = [step for step in re.split(r"\n      - ", text) if re.search(r"tauri -- build|smoke/(windows|proof)\.ps1", step)]
        self.assertEqual(len(steps), 3)
        for step in steps:
            self.assertIn('HARVEST_HELP_ADDRESS: "${{ secrets.HARVEST_HELP_ADDRESS }}"', step)

    def test_the_rule_is_the_one_of_the_program_and_the_workflow(self):
        rule = tool.PLAIN_ADDRESS.pattern
        self.assertIn(rule, (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8"))
        for good in [HELP, FOUND, "a@b.co", "first.last+tag@example.org"]:
            self.assertTrue(tool.PLAIN_ADDRESS.fullmatch(good), good)
        for bad in ["", "help", "help@example", "help@example.org\n", "help@-name.example", "help@example..org",
                    "help@example.o", "a b@example.org", "<" + HELP + ">", "a@b@example.org", "x" * 65 + "@example.org"]:
            self.assertFalse(tool.PLAIN_ADDRESS.fullmatch(bad), bad)


class Again(Base):
    """A second fetch, another commit, and answers that are not what was expected."""

    def test_fetch_never_replaces_a_fetched_installer(self):
        self.fetched()
        files = self.tree()
        with mock.patch.object(tool, "today", lambda: "2031-04-01"):
            self.done("fetch", V)
        self.assertEqual(self.tree(), files, "the same bytes: done, and the first date stays")
        other = INSTALLER + b"another build"
        self.world.files = {"HARVEST-setup.exe": other, "SHA256SUMS.txt": sums(other)}
        self.refused("fetch", V, saying=str(self.folder()))
        self.assertIn("move", self.out)
        # Also when only the note of what was fetched is left, or only the installer.
        kept = (self.folder() / "HARVEST-setup.exe").read_bytes()
        (self.folder() / "HARVEST-setup.exe").unlink()
        self.refused("fetch", V, saying=str(self.folder()))
        (self.folder() / "HARVEST-setup.exe").write_bytes(kept)
        (self.folder() / "fetched.json").unlink()
        self.refused("fetch", V, saying=str(self.folder()))

    def test_draft_shows_which_file_and_when_it_was_fetched(self):
        self.fetched()
        self.answers = [V]
        with mock.patch.object(tool, "today", lambda: "2031-04-01"):
            self.done("draft", V, "--key", str(self.key))
        shown = self.out + " ".join(self.asked)
        self.assertIn(sha(INSTALLER)[:8], shown)
        self.assertIn("2031-03-09", shown)

    def test_the_four_steps_run_only_at_the_tags_commit(self):
        self.published()
        self.world.head = "d4" * 20
        for command in ("fetch", "draft", "publish", "confirm"):
            self.refused(command, V, saying=f"git switch --detach v{V}")
            self.assertIn("git switch main", self.out)

    def test_a_tag_that_was_never_pushed_is_named(self):
        self.world.local_tags[f"v{V}"] = HEAD
        self.refused("tag", V, saying=f"git tag -d v{V}")

    def test_an_answer_that_is_not_expected_is_a_refusal(self):
        self.fetched()
        (self.folder() / "fetched.json").write_text("{")
        self.refused("draft", V, saying="not what was expected")
        self.world.build = [{"databaseId": 31}]
        self.refused("fetch", V, saying="not what was expected")
        self.world.api = lambda path: (0, b"<html>")
        self.refused("prepare", "0.2.0", saying="not what was expected")

    def test_publish_looks_at_the_settings_again(self):
        self.drafted()
        self.world.immutable = False
        self.refused("publish", V, saying="immutable")
        self.world.immutable = True
        self.world.rule = {**self.world.rule, "bypass_actors": [{"actor_type": "RepositoryRole"}]}
        self.refused("publish", V, saying="tag rule")

    def test_draft_checks_the_checksum_file_again(self):
        self.fetched()
        (self.folder() / "SHA256SUMS.txt").write_bytes(sums(b"other"))
        self.answers = [V]
        self.refused("draft", V, "--key", str(self.key), saying="SHA256SUMS")


class Draft(Base):
    def setUp(self):
        super().setUp()
        self.fetched()

    def draft(self, saying):
        self.answers = [V]
        return self.refused("draft", V, "--key", str(self.key), saying=saying)

    def test_the_installer_is_the_one_fetched(self):
        (self.folder() / "HARVEST-setup.exe").write_bytes(b"changed")
        self.assertEqual(self.draft("fetch"), [])
        shutil.rmtree(self.folder())
        self.assertEqual(self.draft("fetch"), [])

    def test_the_tag_has_not_moved_since(self):
        self.world.tags[f"v{V}"] = self.world.head = "d4" * 20
        self.assertEqual(self.draft("fetch"), [])

    def test_he_types_the_version_he_tried(self):
        for answer in ("", "0.1.1", "yes"):
            self.answers = [answer]
            self.assertEqual(self.refused("draft", V, "--key", str(self.key), saying="tried"), [])

    def test_the_key_and_the_signature(self):
        self.answers = [V]
        self.assertEqual(self.refused("draft", V, "--key", str(self.tmp / "none.key"), saying="key"), [])
        for flaw, saying in (("signer_fails", "signing"), ("check_fails", "check")):
            setattr(self.world, flaw, True)
            self.answers = [V]
            before = self.world.state()
            self.assertEqual(self.call("draft", V, "--key", str(self.key)), 1, self.out)
            self.assertIn(saying, self.out)
            self.assertEqual(self.world.state(), before)
            self.assertFalse((self.folder() / "update.json").exists(), "nothing unchecked is left to publish")
            setattr(self.world, flaw, False)

    def test_the_key_is_asked_for_and_the_signer_keeps_the_password_to_itself(self):
        secrets = {"TAURI_SIGNING_PRIVATE_KEY": "x", "TAURI_SIGNING_PRIVATE_KEY_PASSWORD": "y",
                   "TAURI_PRIVATE_KEY": "z", "HARVEST_UNRELATED": "kept"}
        self.answers = [V, str(self.key)]
        with mock.patch.dict(os.environ, secrets):
            self.done("draft", V)
        args, env, capture = next(c for c in self.world.calls if "sign" in c[0])
        self.assertFalse(capture, "the signer talks to the terminal")
        self.assertEqual(env["HARVEST_UNRELATED"], "kept")
        self.assertEqual([k for k in env if k.startswith(("TAURI_SIGNING_", "TAURI_PRIVATE_"))], [])
        self.assertNotIn("--password", args)

    def test_twice_is_once(self):
        self.answers = [V]
        self.done("draft", V, "--key", str(self.key))
        writes, state = len(self.world.writes), self.world.state()
        self.done("draft", V, "--key", str(self.key))
        self.assertEqual((len(self.world.writes), self.world.state()), (writes, state))

    def test_another_draft_or_a_published_release_stops_it(self):
        self.answers = [V]
        self.done("draft", V, "--key", str(self.key))
        self.world.releases[f"v{V}"]["assets"]["update.json"] = b"{}"
        self.draft(f"gh release delete v{V}")
        del self.world.releases[f"v{V}"]["assets"]["update.json"]
        self.draft(f"gh release delete v{V}")
        self.world.releases[f"v{V}"] = {"draft": False, "assets": {}}
        self.assertEqual(self.draft("published"), [])

    def test_node_modules_are_installed_when_missing_or_old(self):
        marker = self.root / "app/node_modules/.package-lock.json"
        for prepare in (marker.unlink, lambda: os.utime(marker, (1, 1))):
            prepare()
            self.world.writes.clear(); self.world.releases.pop(f"v{V}", None)
            self.answers = [V]
            self.done("draft", V, "--key", str(self.key))
            self.assertEqual(self.world.writes[0][-1], "ci")


class Publish(Base):
    def test_the_draft_has_exactly_the_three_files_byte_for_byte(self):
        self.fetched()
        self.refused("publish", V, saying="no draft")
        self.answers = [V]
        self.done("draft", V, "--key", str(self.key))
        assets = self.world.releases[f"v{V}"]["assets"]
        good = dict(assets)
        for name in good:
            assets[name] = good[name] + b" "
            self.refused("publish", V, saying=name)
            del assets[name]
            self.refused("publish", V, saying="three")
            assets[name] = good[name]
        assets["more.txt"] = b"x"
        self.refused("publish", V, saying="three")
        del assets["more.txt"]
        self.done("publish", V)
        self.refused("publish", V, saying="already public")
        self.assertIn(f"confirm {V}", self.out)

    def test_without_the_files_of_the_draft(self):
        self.drafted()
        (self.folder() / "update.json").unlink()
        self.refused("publish", V, saying="draft")


class Confirm(Base):
    def test_it_reads_back_what_is_public_and_changes_nothing(self):
        self.published()
        self.done("confirm", V)
        before, files = self.world.state(), self.tree()
        self.done("confirm", V)
        self.assertEqual((self.world.state(), self.tree()), (before, files))
        base = f"https://github.com/{REAL}/releases"
        good = dict(self.world.served)
        for url in (f"{base}/latest/download/update.json", f"{base}/download/v{V}/HARVEST-setup.exe",
                    f"{base}/download/v{V}/SHA256SUMS.txt"):
            self.world.served = {**good, url: b"other"}
            self.refused("confirm", V, saying=url)
            del self.world.served[url]
            self.refused("confirm", V, saying=url)

    def test_without_the_local_files(self):
        self.published()
        shutil.rmtree(self.folder())
        self.refused("confirm", V, saying="draft")


class DryRun(Base):
    def test_no_writing_command_runs_and_each_is_printed(self):
        def dry(*argv, printing):
            before, files, writes = self.world.state(), self.tree(), len(self.world.writes)
            self.done("--dry-run", *argv)
            self.assertEqual((self.world.state(), self.tree(), len(self.world.writes)), (before, files, writes))
            for text in printing:
                self.assertIn(f"would {text}", self.out.replace("\n", " "), self.out)

        dry("prepare", "0.1.3", printing=["write Cargo.toml", "write Cargo.lock", "write docs/releases/0.1.3.json"])
        dry("tag", V, printing=[f"run: git tag v{V}", "run: git push origin"])
        self.tagged()
        dry("fetch", V, printing=["write"])
        self.done("fetch", V)
        (self.root / "app/node_modules/.package-lock.json").unlink()
        self.answers = [V]
        dry("draft", V, "--key", str(self.key), printing=["run: npm", "sign", "run: gh release create"])
        self.put("app/node_modules/.package-lock.json", "{}")
        self.answers = [V]
        self.done("draft", V, "--key", str(self.key))
        dry("publish", V, printing=["run: gh release edit"])
        dry("rehearse", "someone/new-rehearsal", printing=["push"])

    def test_dry_run_still_refuses(self):
        self.world.immutable = False
        self.refused("--dry-run", "prepare", "0.2.0", saying="immutable")


class Signer(unittest.TestCase):
    """S1, with the real tools. Only with --signer: it needs Node and Rust."""

    def test_the_list_builder_the_pinned_signer_and_check_rs_accept_each_other(self):
        tool.ensure_node(dry=False)
        with tempfile.TemporaryDirectory() as tmp:
            tmp = pathlib.Path(tmp)
            for name in ("main", "spare", "other"):
                tool.must(["npm", "--prefix", tool.ROOT / "app", "run", "tauri", "signer", "generate", "--",
                           "--ci", "-w", tmp / f"{name}.key"])
            installer = tmp / "HARVEST-setup.exe"
            installer.write_bytes(INSTALLER)
            release = tmp / "release.json"
            release.write_bytes(tool.build_release("0.1.2", "e5" * 20, INSTALLER, ["A change."], "2031-03-09"))
            main, spare = tmp / "main.key.pub", tmp / "spare.key.pub"
            for key, accepted in (("main", True), ("spare", True), ("other", False)):
                signature = tool.sign(tmp / f"{key}.key", "0.1.2", release, extra=["--password", ""])
                update = tmp / "update.json"
                update.write_bytes(tool.build_update(release.read_bytes(), signature))
                self.assertEqual(tool.check("release", update, installer, main, spare), accepted, key)
            # Signed by the right key, for another version than the list names.
            signature = tool.sign(tmp / "main.key", "0.1.3", release, extra=["--password", ""])
            update.write_bytes(tool.build_update(release.read_bytes(), signature))
            self.assertFalse(tool.check("release", update, installer, main, spare))


if __name__ == "__main__":
    signer = "--signer" in sys.argv
    if signer:
        sys.argv.remove("--signer")
    else:
        del Signer
    unittest.main()
