"""Run Mail's Rust tests in a disposable copy of the pinned Psibase SDK."""
import argparse
import os
import runpy
from pathlib import Path
import shutil
import subprocess
import tarfile
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
PSIBASE = "dcea9c728f779e3fd1c2b515b4c639d3470f5dba"
PSIO = "c9504032f069cdb49c6d6b7f6cf6a7add4a0413d"
RUST = "1.100.0"


def export(repo, revision, dest, *paths):
    """Take just the pinned platform files, independent of the current branch."""
    dest.mkdir(parents=True, exist_ok=True)
    archive = dest.parent / (revision + ".tar")
    subprocess.run(["git", "--no-replace-objects", "-C", repo, "archive",
                    "-o", archive, revision, *paths], check=True)
    with tarfile.open(archive) as files:
        files.extractall(dest, filter="data")
    archive.unlink()


def replace(source, target):
    if target.exists():
        shutil.rmtree(target)
    shutil.copytree(source, target)


def stage(temp, platform, psio, inputs):
    root = temp / "platform"
    export(platform, PSIBASE, root, "packages", "rust", "external/psizam-artifact-codec",
           "apps", "APPS.toml")
    export(psio, PSIO, root / "external/psio", "rust")
    workspace = root / "packages/user"
    app = workspace / "Mail"
    for unit, crate in [
        ("mail", "service"),
        ("r-mail", "query-service"),
        ("mail-client-plugin", "client-plugin"),
        ("mail-client-api", "client-plugin/api"),
        ("mail-cli-view", "cli-view"),
        ("psibase_app_keys", "../../../rust/psibase_app_keys"),
        ("key-roots-client-api", "../KeyRoots/client-plugin/api"),
        ("ipfs-client-api", "../Ipfs/client-plugin/api"),
        ("xfiles-client-api", "../../local/XFiles/client/api"),
    ]:
        source = inputs.crate(unit)
        replace(source / "src", app / crate / "src")
        if unit in ("mail-client-plugin", "mail-cli-view"):
            replace(source / "tests", app / crate / "tests")
        for schema in ("schema.bin", "schema.graphql"):
            if (source / schema).is_file():
                shutil.copyfile(source / schema, app / crate / schema)
    inputs.link(workspace, {"KeyRoots/client-plugin/api": ["contacts-key-schema"]})
    replace(ROOT / "appstore", app / "listing/appstore")
    shutil.copyfile(ROOT / "profile.json", app / "listing/profile.json")
    # app.toml now generates _csp and _spa. Keep the pinned test package settings.
    # psitest uses a local chain. The package expects these paths even
    # though the tests exercise the service and its query API only.
    for folder in ("ui/dist", "client-plugin/dist"):
        (app / folder).mkdir(exist_ok=True)
    shutil.copyfile(ROOT / "native/tonight.mjs", app / "e2e/tonight.mjs")
    return workspace


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--psibase", required=True, type=Path, help="Git checkout with the pinned revision")
    parser.add_argument("--psio", type=Path, help="Git checkout, defaults to PSIBASE/external/psio")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--chain", action="store_true", help="Run service tests with psitest")
    mode.add_argument("--home", type=int, metavar="HTTPS_PORT", help="Run the live Home walk on a disposable test network")
    parser.add_argument("--cargo-psibase", default="cargo-psibase")
    parser.add_argument("--psitest", default="psitest")
    parser.add_argument("--source", type=Path, help="Directory of provider CIDs or materialized library roots")
    parser.add_argument("--psidk", default="psidk", help="Path to the matching CID-aware SDK")
    parser.add_argument("--psinet", type=Path, help="Psinet checkout, defaults to PSIBASE/..")
    args = parser.parse_args()
    psinet = args.psinet or args.psibase.resolve().parent
    helper = psinet / "tools/native-workspace.py"
    if not helper.is_file():
        parser.error("Use --psinet to select the Psinet native test adapter")
    fixture = runpy.run_path(str(helper))["Fixture"]
    with TemporaryDirectory(prefix="mail-tests-") as scratch:
        temp = Path(scratch)
        inputs = fixture(ROOT, temp, args.psidk, args.source)
        target = Path(os.environ.get("CARGO_TARGET_DIR", temp / "target")).resolve()
        if target.is_relative_to(ROOT):
            parser.error("choose CARGO_TARGET_DIR outside Mail")
        workspace = stage(temp, args.psibase, args.psio or args.psibase / "external/psio", inputs)
        env = dict(os.environ, RUSTUP_TOOLCHAIN=RUST)
        if args.home is not None:
            command = ["node", "Mail/e2e/tonight.mjs", str(args.home)]
        elif args.chain:
            cargo = shutil.which(args.cargo_psibase)
            tester = shutil.which(args.psitest)
            if not cargo or not tester:
                parser.error("select installed tools with --cargo-psibase and --psitest")
            command = [Path(cargo).absolute(), "test", "--manifest-path", "Mail/service/Cargo.toml",
                       "--target-dir", target, "--psitest", Path(tester).absolute()]
        else:
            rustc = subprocess.check_output(["rustc", "-vV"], env=env, text=True)
            host = next(line.split()[1] for line in rustc.splitlines() if line.startswith("host: "))
            command = ["cargo", "test", "--release", "--locked", "--target", host, "--target-dir", target,
                       "-p", "mail-client-plugin", "-p", "mail-cli-view", "-p", "mail-client-api"]
        subprocess.run(command, cwd=workspace, env=env, check=True)


if __name__ == "__main__":
    main()
