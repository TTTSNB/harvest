#!/usr/bin/env python3
"""Makes a release of HARVEST (docs/specs/W1-updater.md section 7). Standard library only.

Usage: release.py [--dry-run] prepare|tag|fetch|draft|publish|confirm <version>
       release.py [--dry-run] rehearse <owner>/<repository>
       draft takes --key <signing key file>; without it, it asks.

Every refusal comes before the first change. --dry-run does all reading and checking and prints each
write it leaves out. `draft` and `publish` are the maintainer's: no agent and no workflow runs them
on the real repository. The signing key's password is asked for by the signer; this never sees it.
"""
import base64, datetime, hashlib, importlib.util, io, json, os, pathlib, re, subprocess, sys
import tarfile, tempfile, time, unicodedata, zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RELEASES = pathlib.Path("~/harvest-releases")
REAL = "TTTSNB/harvest"
APP = "io.github.tttsnb.harvest"
# The oldest version that can update itself to the one being released.
LOWEST = "0.1.0"
SETUP, LIST, SUMS = "HARVEST-setup.exe", "update.json", "SHA256SUMS.txt"
ARTIFACT = "harvest-windows-release"
KEYS = ("crates/update/keys/main.pub", "crates/update/keys/spare.pub")
THROWAWAY = "crates/update/keys/throwaway.txt"
# The one address of the help mailbox (docs/specs/W3-help.md section 2). It is in the maintainer's own
# environment, never in the repository, and the installer may hold this one and no other address. The
# same rule is `plain` in app/src-tauri/src/report.rs and a step of .github/workflows/release.yml.
HELP_ENV = "HARVEST_HELP_ADDRESS"
_LABEL = r"[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?"
PLAIN_ADDRESS = re.compile(rf"[A-Za-z0-9._+-]{{1,64}}@(?:{_LABEL}\.)+[A-Za-z]{{2,24}}")
LIST_LIMIT, INSTALLER_LIMIT = 64 * 1024, 300_000_000
VERSION = re.compile(r"(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})")


class Refused(Exception):
    pass


def run(args, *, cwd, env=None, capture=True):
    """The one place that starts a program. Without `capture` it talks to the terminal."""
    try:
        done = subprocess.run([str(a) for a in args], cwd=cwd, env=env, capture_output=capture)
    except OSError as e:
        raise Refused(f"{args[0]} did not start: {e}") from e
    if capture and done.returncode:
        sys.stderr.write(done.stderr.decode(errors="replace"))
    return done.returncode, done.stdout or b""


ask = input
sleep = time.sleep


def today():
    return datetime.date.today().isoformat()


def must(args, saying=None, **kw):
    code, out = run(args, cwd=ROOT, **kw)
    if code:
        raise Refused(saying or f"failed: {' '.join(str(a) for a in args)}")
    return out


def text(args):
    return must(args).decode("utf-8", errors="replace").strip()


def gh_json(args):
    try:
        return json.loads(must(["gh", *args]))
    except ValueError as e:
        raise Refused(f"gh gave an answer that is not JSON: {' '.join(args)}") from e


def sha(data):
    return hashlib.sha256(data).hexdigest()


def guard():
    spec = importlib.util.spec_from_file_location("privacy_guard", pathlib.Path(__file__).with_name("privacy_guard.py"))
    module = importlib.util.module_from_spec(spec); spec.loader.exec_module(module)
    return module


def denied_words():
    return guard().words()


def help_address():
    """The one address the installer may hold. Without it nothing is checked, so nothing is fetched."""
    value = os.environ.get(HELP_ENV, "")
    if not PLAIN_ADDRESS.fullmatch(value):
        raise Refused(f"{HELP_ENV} must be set, in this environment, to the one plain address of the help mailbox")
    return value


def private(installer, deny, allowed=None):
    """What the privacy guard finds in the installer. Its bytes are compressed, so a word of three
    letters turns up by chance; a match under five letters counts only inside readable text.
    `allowed`: the one address that may be there. Exactly its bytes are taken out first, and only where
    it stands alone: inside a longer address (`xhelp@...`, `help@....au`) it is not it, and that is found."""
    text = b"\n".join(re.findall(rb"[ -~]{16,}", installer.replace(b"\0", b"")) + re.findall(rb"[ -~]{16,}", installer))
    if allowed:
        # What the guard's pattern reads as part of one address, before and after.
        alone = re.compile(rb"(?<![A-Za-z0-9._+@/-])" + re.escape(allowed.encode()) + rb"(?![A-Za-z0-9-]|\.[A-Za-z0-9])")
        installer, text = alone.sub(b"\0", installer), alone.sub(b"\0", text)
    found = [why for _, why in guard().check(SETUP, installer, [])] + [why for _, why in guard().check(SETUP, text, deny)]
    for n, word in enumerate(deny, 1):
        if any(len(m.group()) >= 5 for m in word.finditer(installer)):
            found.append(f"private word, list line {n}")
    return sorted(set(found))


def version_of(word):
    match = VERSION.fullmatch(word)
    return tuple(int(n) for n in match.groups()) if match else None


# --- the signed list, also used by test_release.py --signer -------------------------------------

def build_release(version, commit, installer, notes, made):
    """release.json: the bytes that are signed."""
    return json.dumps({"format": 1, "app": APP, "version": version, "from": LOWEST, "made": made,
                       "commit": commit, "size": len(installer), "sha256": sha(installer), "notes": notes},
                      ensure_ascii=False, separators=(",", ":")).encode()


def build_update(release, signature):
    """update.json: the file that is fetched."""
    return json.dumps({"release": base64.b64encode(release).decode(), "signature": signature},
                      separators=(",", ":")).encode()


def sign(key, version, file, extra=()):
    env = {k: v for k, v in os.environ.items() if not k.startswith(("TAURI_SIGNING_", "TAURI_PRIVATE_"))}
    code, _ = run(["npm", "--prefix", ROOT / "app", "run", "tauri", "signer", "sign", "--",
                   "-f", pathlib.Path(key).resolve(), "--app-version", version, *extra,
                   pathlib.Path(file).resolve()], cwd=ROOT, env=env, capture=False)
    signature = pathlib.Path(f"{file}.sig")
    if code or not signature.is_file():
        raise Refused("signing did not work; nothing was made")
    return signature.read_text().strip()


def check(kind, *args):
    """crates/update/examples/check.rs: the app's own code."""
    code, out = run(["cargo", "run", "--quiet", "--locked", "-p", "harvest-update", "--example", "check",
                     "--", kind, *args], cwd=ROOT)
    if code and out:
        print(out.decode(errors="replace").strip())
    return code == 0


def ensure_node(dry):
    installed, lock = ROOT / "app/node_modules/.package-lock.json", ROOT / "app/package-lock.json"
    if installed.is_file() and installed.stat().st_mtime >= lock.stat().st_mtime:
        return
    command = ["npm", "--prefix", ROOT / "app", "ci"]
    if dry:
        print(f"would run: {' '.join(str(a) for a in command)}")
    else:
        must(command, capture=False)


# --- the commands --------------------------------------------------------------------------------

class Release:
    def __init__(self, dry, key=None):
        self.dry, self.key = dry, key

    def write_run(self, args, saying=None):
        if self.dry:
            print(f"would run: {' '.join(str(a) for a in args)}")
        else:
            must(args, saying)

    def write_file(self, path, data):
        if self.dry:
            print(f"would write {path.relative_to(ROOT).as_posix() if path.is_relative_to(ROOT) else path}")
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)

    # What every command wants.

    def ready(self):
        if run(["gh", "auth", "status"], cwd=ROOT)[0]:
            raise Refused("gh is not signed in (gh auth login)")
        if text(["git", "status", "--porcelain"]):
            raise Refused("the working tree is not clean")

    def repository(self):
        url = text(["git", "remote", "get-url", "origin"])
        match = re.search(r"github\.com[:/]+([\w.-]+/[\w.-]+?)(\.git)?/?$", url)
        if not match:
            raise Refused("origin is not a repository on GitHub")
        return match[1]

    def folder(self, version):
        base = RELEASES.expanduser()
        if self.repo.lower() != REAL.lower():
            base = base / f"rehearsal-{self.repo.replace('/', '-')}"
        return base / version

    def show(self, commit, path):
        code, out = run(["git", "show", f"{commit}:{path}"], cwd=ROOT)
        return None if code else out

    def remote_tags(self):
        tags = {}
        for line in text(["git", "ls-remote", "--tags", "origin"]).splitlines():
            commit, _, ref = line.partition("\t")
            name = ref.removeprefix("refs/tags/")
            # An annotated tag has a second line, ending in ^{}, with the commit.
            if name.endswith("^{}"):
                tags[name[:-3]] = commit
            else:
                tags.setdefault(name, commit)
        return tags

    def releases(self):
        listed = gh_json(["release", "list", "-R", self.repo, "--limit", "1000", "--json", "tagName,isDraft"])
        return {r["tagName"]: r["isDraft"] for r in listed}

    def keys(self, commit):
        """The two public keys of that commit; throwaway ones only away from the real repository."""
        keys = [(self.show(commit, path) or b"").strip() for path in KEYS]
        if not all(keys) or keys[0] == keys[1]:
            raise Refused("a public key is missing or both are the same key (crates/update/keys)")
        marker = self.show(commit, THROWAWAY)
        if self.repo.lower() == REAL.lower():
            if marker is not None:
                raise Refused(f"throwaway keys are refused for {REAL}")
        else:
            named = (marker or b"").decode(errors="replace").split()
            if not all(sha(self.show(commit, path)) in named for path in KEYS):
                raise Refused(f"only throwaway keys are used away from {REAL}")
        return [self.show(commit, path) for path in KEYS]

    def key_files(self, commit, folder):
        paths = [pathlib.Path(folder, name) for name in ("main.pub", "spare.pub")]
        for path, data in zip(paths, self.keys(commit)):
            path.write_bytes(data)
        return paths

    def tagged(self, version):
        commit = self.remote_tags().get(f"v{version}")
        if not commit:
            raise Refused(f"there is no tag v{version} on GitHub")
        return commit

    def notes(self, commit, version):
        raw = self.show(commit, f"docs/releases/{version}.json")
        try:
            notes = json.loads(raw.decode("utf-8"))
        except (AttributeError, ValueError):
            notes = None
        if not (isinstance(notes, list) and 1 <= len(notes) <= 8 and all(
                isinstance(n, str) and 0 < len(n) <= 200 and not any(unicodedata.category(c) in ("Cc", "Cs") for c in n)
                for n in notes)):
            raise Refused(f"the notes in docs/releases/{version}.json must be a list of 1 to 8 sentences "
                          "of at most 200 characters")
        return notes

    def settings_are_on(self):
        code, out = run(["gh", "api", f"repos/{self.repo}/immutable-releases"], cwd=ROOT)
        if code or json.loads(out).get("enabled") is not True:
            raise Refused("immutable releases are not on for this repository")
        for listed in gh_json(["api", f"repos/{self.repo}/rulesets"]):
            if listed.get("target") != "tag" or listed.get("enforcement") != "active":
                continue
            rule = gh_json(["api", f"repos/{self.repo}/rulesets/{int(listed['id'])}"])
            names = rule.get("conditions", {}).get("ref_name", {})
            kinds = {r.get("type") for r in rule.get("rules", [])}
            if (rule.get("target") == "tag" and rule.get("enforcement") == "active"
                    and set(names.get("include", [])) & {"refs/tags/v*", "~ALL"} and not names.get("exclude")
                    and "deletion" in kinds and kinds & {"update", "non_fast_forward"} and not rule.get("bypass_actors")):
                return
        raise Refused("there is no active tag rule that keeps v* tags from being changed and deleted")

    def prepare(self, version):
        above = {t[1:] for t in [*self.remote_tags(), *text(["git", "tag", "-l"]).split(), *self.releases()]
                 if t.startswith("v")}
        if any(version_of(v) and version_of(v) >= version_of(version) for v in above):
            raise Refused(f"{version} is not above every tag and release")
        self.settings_are_on()
        toml = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
        toml, found = re.subn(r'(\[workspace\.package\][^\[]*?\nversion = )"[^"]*"', rf'\g<1>"{version}"', toml)
        if found != 1:
            raise Refused("Cargo.toml has no [workspace.package] version")
        # The packages of this workspace are those without a source.
        blocks = (ROOT / "Cargo.lock").read_text(encoding="utf-8").split("\n\n")
        lock = "\n\n".join(
            b if "\nsource = " in b else re.sub(r'(name = "harvest-[^"]*"\nversion = )"[^"]*"', rf'\g<1>"{version}"', b)
            for b in blocks)
        self.write_file(ROOT / "Cargo.toml", toml.encode())
        self.write_file(ROOT / "Cargo.lock", lock.encode())
        notes = ROOT / "docs/releases" / f"{version}.json"
        if not notes.exists():
            self.write_file(notes, b"[]\n")
        print(f"Now write the notes in docs/releases/{version}.json, then open a pull request.")

    def tag(self, version):
        must(["git", "fetch", "origin", "main"])
        head = text(["git", "rev-parse", "HEAD"])
        if head != text(["git", "rev-parse", "refs/remotes/origin/main"]):
            raise Refused("HEAD is not origin/main: switch to main and pull")
        runs = gh_json(["run", "list", "-R", self.repo, "--commit", head, "--json",
                        "workflowName,status,conclusion,databaseId,event", "--limit", "100"])
        for name in ("ci", "app"):
            mine = [r for r in runs if r["workflowName"] == name and r["event"] == "push"]
            newest = max(mine, key=lambda r: r["databaseId"], default=None)
            if not newest or (newest["status"], newest["conclusion"]) != ("completed", "success"):
                raise Refused(f"{name} is not green for this commit (if a later merge cancelled it: gh run rerun)")
        cargo = (self.show(head, "Cargo.toml") or b"").decode(errors="replace")
        found = re.search(r'\[workspace\.package\][^\[]*?\nversion = "([^"]*)"', cargo)
        if not found or found[1] != version:
            raise Refused(f"Cargo.toml does not say version {version}")
        self.notes(head, version)
        self.keys(head)
        tag = f"v{version}"
        here, there = tag in text(["git", "tag", "-l"]).split(), tag in self.remote_tags()
        if here and not there:
            raise Refused(f"the tag {tag} already exists here and was never pushed: git tag -d {tag}, then run tag again")
        if here or there:
            raise Refused(f"the tag {tag} already exists; that version number is used up")
        self.write_run(["git", "tag", tag, head])
        push = ["git", "push", "origin", f"refs/tags/{tag}"]
        if self.dry:
            self.write_run(push)
        elif run(push, cwd=ROOT)[0]:
            must(["git", "tag", "-d", tag])
            raise Refused("the push of the tag did not work; no tag was left")

    def at_the_tag(self, version):
        """The tag's commit, which must be what is checked out: the check and the signer that run are
        then those of the version being released."""
        commit, tag = self.tagged(version), f"v{version}"
        if text(["git", "rev-parse", "HEAD"]) != commit:
            raise Refused(f"check out the tag first:\n  git fetch origin tag {tag} && git switch --detach {tag}\n"
                          f"then run this again, and afterwards:  git switch main")
        return commit

    def build_of(self, version, commit):
        """The newest run of release.yml for the tag, waited for."""
        args = ["run", "list", "-R", self.repo, "--workflow", "release.yml", "--branch", f"v{version}",
                "--json", "databaseId,headSha,event,status,conclusion", "--limit", "20"]
        for wait in range(12):
            newest = max(gh_json(args), key=lambda r: r["databaseId"], default=None)
            if newest:
                break
            sleep(10)
        if newest and newest["status"] != "completed":
            print("Waiting for release.yml.")
            run(["gh", "run", "watch", str(newest["databaseId"]), "-R", self.repo], cwd=ROOT, capture=False)
            newest = max(gh_json(args), key=lambda r: r["databaseId"])
        if not newest or (newest["headSha"], newest["event"], newest["status"], newest["conclusion"]) != (
                commit, "push", "completed", "success"):
            raise Refused(f"the newest run of release.yml for v{version} is not a green build of this tag")
        return int(newest["databaseId"])

    def fetch(self, version):
        allowed = help_address()
        commit = self.at_the_tag(version)
        number = self.build_of(version, commit)
        artifacts = gh_json(["api", f"repos/{self.repo}/actions/runs/{number}/artifacts"])["artifacts"]
        found = [a for a in artifacts if a["name"] == ARTIFACT and not a["expired"]
                 and a["workflow_run"]["head_sha"] == commit]
        if len(found) != 1:
            raise Refused(f"the run has no artifact {ARTIFACT} of this commit that can be fetched")
        archive = must(["gh", "api", f"repos/{self.repo}/actions/artifacts/{int(found[0]['id'])}/zip"])
        if found[0].get("digest") != f"sha256:{sha(archive)}":
            raise Refused("the archive does not have the SHA-256 that GitHub states for it")
        try:
            with zipfile.ZipFile(io.BytesIO(archive)) as z:
                if sorted(i.filename for i in z.infolist()) != sorted([SETUP, SUMS]) \
                        or any(i.file_size > INSTALLER_LIMIT for i in z.infolist()):
                    raise Refused(f"the archive must hold exactly {SETUP} and {SUMS}")
                installer, sums = z.read(SETUP), z.read(SUMS)
        except zipfile.BadZipFile as e:
            raise Refused("the archive cannot be read, so not exactly the two files") from e
        if not installer or sums.decode(errors="replace").split() != [sha(installer), SETUP]:
            raise Refused(f"the installer does not fit {SUMS}")
        deny = denied_words()
        if not deny:
            raise Refused("the privacy guard's word list is missing")
        problems = private(installer, deny, allowed)
        if problems:
            raise Refused("the privacy scan found: " + "; ".join(problems))
        folder = self.folder(version)
        have, record = folder / SETUP, folder / "fetched.json"
        noted = json.loads(record.read_bytes()) if record.is_file() else None
        if (have.is_file() and have.read_bytes() != installer) or (
                noted and (noted.get("commit"), noted.get("sha256")) != (commit, sha(installer))):
            raise Refused(f"another installer of {version} was fetched before and is never written over. "
                          f"To start again with this one, move this folder away: {folder}")
        if not have.is_file():
            self.write_file(have, installer)
        if not (folder / SUMS).is_file() or (folder / SUMS).read_bytes() != sums:
            self.write_file(folder / SUMS, sums)
        if not noted:
            self.write_file(record, json.dumps({"version": version, "commit": commit, "sha256": sha(installer),
                                                "run": number, "fetched": today()}).encode())
        print(f"SHA-256 of the installer: {sha(installer)}\n"
              f"Now install exactly this file on a Windows machine and open it: {folder / SETUP}")

    def local(self, version, names, saying):
        folder = self.folder(version)
        try:
            return {name: (folder / name).read_bytes() for name in names}
        except OSError as e:
            raise Refused(saying) from e

    def draft(self, version):
        commit, tag, folder = self.at_the_tag(version), f"v{version}", self.folder(version)
        self.keys(commit)
        again = "run fetch again: there is no installer here that fetch checked"
        files = self.local(version, [SETUP, SUMS, "fetched.json"], again)
        fetched = json.loads(files["fetched.json"])
        if (fetched.get("commit"), fetched.get("sha256")) != (commit, sha(files[SETUP])):
            raise Refused(again)
        if files[SUMS].decode(errors="replace").split() != [sha(files[SETUP]), SETUP]:
            raise Refused(f"{SUMS} does not fit the installer; run fetch again")
        releases = self.releases()
        if tag in releases:
            if not releases[tag]:
                raise Refused(f"{tag} is already published")
            return self.same_draft(version, commit)
        notes = self.notes(commit, version)
        print(f"The installer to be signed: SHA-256 begins {sha(files[SETUP])[:8]}, "
              f"fetched {fetched.get('fetched', 'at an unknown date')}.")
        if ask("Type the version you installed and tried on Windows: ") != version:
            raise Refused("that is not the version that was to be tried")
        key = pathlib.Path(self.key or ask("Path of the signing key (main.key): ")).expanduser()
        if not key.is_file():
            raise Refused(f"there is no signing key at {key}")
        release = build_release(version, commit, files[SETUP], notes, today())
        ensure_node(self.dry)
        notes_file, update = folder / "notes.md", folder / LIST
        create = ["gh", "release", "create", tag, "-R", self.repo, "--draft", "--verify-tag",
                  "--title", f"HARVEST {version}", "--notes-file", notes_file,
                  folder / SETUP, update, folder / SUMS]
        if self.dry:
            print(f"would sign release.json with {key}")
            self.write_file(update, b"")
            return self.write_run(create)
        (folder / "release.json").write_bytes(release)
        (folder / "release.json.sig").unlink(missing_ok=True)
        update.unlink(missing_ok=True)
        signed = build_update(release, sign(key, version, folder / "release.json"))
        with tempfile.TemporaryDirectory() as tmp:
            checked = pathlib.Path(tmp, LIST)
            checked.write_bytes(signed)
            # Also proves that the key that signed is one of the two in that commit.
            if len(signed) > LIST_LIMIT or not check("release", checked, folder / SETUP,
                                                     *self.key_files(commit, tmp)):
                raise Refused("the app's own check refuses the finished files; nothing was released")
        update.write_bytes(signed)
        notes_file.write_text("".join(f"- {n}\n" for n in notes), encoding="utf-8")
        must(create, "the draft could not be made; look at the releases page before trying again")
        print(f"A draft of {tag} is on GitHub. To make it public: release.py publish {version}")

    def assets(self, version, folder):
        must(["gh", "release", "download", f"v{version}", "-R", self.repo, "-D", folder])
        return {p.name: p.read_bytes() for p in pathlib.Path(folder).iterdir()}

    def differences(self, version, commit):
        """What in the draft on GitHub is not what `draft` made here."""
        local = self.local(version, [SETUP, LIST, SUMS], "the files of the draft are not here")
        with tempfile.TemporaryDirectory() as tmp:
            assets = self.assets(version, tmp)
        if sorted(assets) != sorted(local):
            return f"the draft does not have exactly the three files {', '.join(sorted(local))}"
        other = sorted(name for name in local if assets[name] != local[name])
        if other:
            return f"not byte for byte what was made here: {', '.join(other)}"
        with tempfile.TemporaryDirectory() as tmp:
            keys = self.key_files(commit, tmp)
            if not check("release", self.folder(version) / LIST, self.folder(version) / SETUP, *keys):
                return "the app's own check refuses the files"
        return None

    def same_draft(self, version, commit):
        different = self.differences_or(version, commit)
        if different:
            raise Refused(f"there is a draft already and {different}. To remove the draft and make it "
                          f"again: gh release delete v{version} -R {self.repo}")
        print("The draft is there and its files are right.")

    def differences_or(self, version, commit):
        try:
            return self.differences(version, commit)
        except Refused as e:
            return str(e)

    def publish(self, version):
        commit, tag = self.at_the_tag(version), f"v{version}"
        releases = self.releases()
        if tag not in releases:
            raise Refused(f"there is no draft of {tag}: run draft")
        if not releases[tag]:
            raise Refused(f"{tag} is already public")
        different = self.differences(version, commit)
        if different:
            raise Refused(different)
        self.settings_are_on()
        self.write_run(["gh", "release", "edit", tag, "-R", self.repo, "--draft=false", "--latest"])
        print(f"Now: release.py confirm {version}")

    def confirm(self, version):
        commit = self.at_the_tag(version)
        local = self.local(version, [SETUP, LIST, SUMS], "the files of the draft are not here to compare with")
        base = f"https://github.com/{self.repo}/releases"
        places = [(f"{base}/latest/download/{LIST}", LIST, LIST_LIMIT),
                  (f"{base}/download/v{version}/{SETUP}", SETUP, INSTALLER_LIMIT),
                  (f"{base}/download/v{version}/{SUMS}", SUMS, LIST_LIMIT)]
        with tempfile.TemporaryDirectory() as tmp:
            wrong = []
            for url, name, limit in places:
                out = pathlib.Path(tmp, name)
                if not check("get", url, str(limit), out):
                    wrong.append(f"cannot be read: {url}")
                elif out.read_bytes() != local[name]:
                    wrong.append(f"differs from what was made here: {url}")
            if not wrong and not check("release", pathlib.Path(tmp, LIST), pathlib.Path(tmp, SETUP),
                                       *self.key_files(commit, tmp)):
                wrong.append("the app's own check refuses what is public")
        if wrong:
            raise Refused("\n".join(wrong) + "\nGitHub may need some minutes; confirm can be repeated.")
        print("public and right")

    def rehearse(self, repo):
        """Everything, publish included, against a repository that is thrown away afterwards."""
        url = f"https://github.com/{repo}.git"
        if text(["git", "ls-remote", url]):
            raise Refused(f"{repo} already holds something; make a new, empty repository")
        current = re.search(r'\[workspace\.package\][^\[]*?\nversion = "([^"]*)"',
                            (ROOT / "Cargo.toml").read_text(encoding="utf-8"))[1]
        major, minor, patch = version_of(current)
        version = f"{major}.{minor}.{patch + 1}"
        earlier = RELEASES.expanduser() / f"rehearsal-{repo.replace('/', '-')}" / version
        if earlier.exists():
            raise Refused(f"files of an earlier rehearsal are there; move this folder away: {earlier}")
        if self.dry:
            print(f"would make two throwaway keys and a copy of the source\n"
                  f"would push that copy to {url}\n"
                  f"would run prepare, tag, fetch, draft, publish and confirm {version} there")
            return
        ensure_node(False)
        tmp = pathlib.Path(tempfile.mkdtemp(prefix="harvest-rehearsal-"))
        src, keys = tmp / "src", tmp / "keys"
        src.mkdir(); keys.mkdir()
        must(["git", "archive", "--format=tar", "-o", tmp / "src.tar", "HEAD"])
        with tarfile.open(tmp / "src.tar") as tar:
            tar.extractall(src, filter="data")
        marker = []
        for name in ("main", "spare"):
            must(["npm", "--prefix", ROOT / "app", "run", "tauri", "signer", "generate", "--",
                  "--ci", "-w", keys / f"{name}.key"])
            public = (keys / f"{name}.key.pub").read_bytes()
            (src / f"crates/update/keys/{name}.pub").write_bytes(public)
            marker.append(sha(public))
        (src / THROWAWAY).write_text("\n".join(marker) + "\n")
        notes = src / "docs/releases"
        notes.mkdir(parents=True, exist_ok=True)

        def there(*args):
            if run(args, cwd=src, capture=False)[0]:
                raise Refused(f"the rehearsal stopped at: {' '.join(str(a) for a in args)}\nIts files: {tmp}")

        def commit(message):
            there("git", "add", "-A")
            there("git", "-c", "user.name=rehearsal", "-c", "user.email=noreply@example.com",
                  "commit", "-q", "-m", message)
            there("git", "push", "-q", "-u", "origin", "main")

        def step(command, *extra):
            there(sys.executable, src / "tools/release.py", command, version, *extra)

        there("git", "init", "-q", "-b", "main")
        there("git", "remote", "add", "origin", url)
        commit("A copy for one rehearsal")
        ask(f"Turn on immutable releases and add the rule for v* tags in {repo}, then press Enter. ")
        step("prepare")
        (notes / f"{version}.json").write_text('["A rehearsal."]\n')
        commit(f"Version {version}")
        ask(f"Press Enter when ci and app are green: https://github.com/{repo}/actions ")
        step("tag")
        step("fetch")
        ask("Install exactly that file on the virtual machine, open it, then press Enter. ")
        print("The throwaway key has no password: press Enter when the signer asks for one.")
        step("draft", "--key", keys / "main.key")
        step("publish")
        sleep(30)
        step("confirm")
        print(f"The rehearsal went through. Now delete {repo}, and the folder {tmp}.")


COMMANDS = ("prepare", "tag", "fetch", "draft", "publish", "confirm", "rehearse")


def main(argv):
    args, dry, key = list(argv), False, None
    if "--dry-run" in args:
        args.remove("--dry-run")
        dry = True
    if "--key" in args:
        at = args.index("--key")
        key = args[at + 1] if at + 1 < len(args) else None
        del args[at:at + 2]
        if key is None or args[:1] != ["draft"]:
            args = []
    if len(args) != 2 or args[0] not in COMMANDS:
        print(__doc__)
        return 2
    command, word = args
    release = Release(dry, key)
    try:
        if command == "rehearse":
            if not re.fullmatch(r"[A-Za-z0-9-]+/[A-Za-z0-9_.-]+", word):
                raise Refused("that is not the name of a repository: <owner>/<repository>")
            if word.lower() == REAL.lower():
                raise Refused(f"a rehearsal is never run against {REAL}")
        elif not version_of(word) or version_of(word) < (0, 1, 0):
            raise Refused(f"the version must be x.y.z, 0.1.0 or above, not {word!r}")
        release.ready()
        release.repo = release.repository()
        getattr(release, command)(word)
    except Refused as e:
        print(f"refused: {e}")
        return 1
    except (ValueError, KeyError, TypeError, AttributeError, IndexError) as e:
        print(f"refused: an answer or a file was not what was expected ({type(e).__name__}: {e})")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
