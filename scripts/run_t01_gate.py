"""Run and capture the frozen T01 matrix from a clean local Git checkout."""

import argparse
from contextlib import contextmanager
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys

from t01_gate_result import HEADLESS, LINUX, SILENT_COMMANDS, WIN, native_scope, split_command
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
MANIFEST = HERE / "t01_gate_instances.json"
HOSTED = ("CI", "GITHUB_ACTIONS", "TF_BUILD", "GITLAB_CI", "BUILDKITE", "JENKINS_URL")
OUTPUT_DIRS = {"target/", "apps/desktop/.tmp/", "apps/desktop/dist/", "apps/desktop/node_modules/",
               "apps/desktop/src-tauri/gen/schemas/"}


def now():
    return dt.datetime.now(dt.timezone.utc).isoformat()


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def git(cwd, *args):
    return subprocess.check_output(["git", "-C", str(cwd), *args]).decode("utf-8").rstrip("\n")


def reject_hidden_index_entries(root):
    entries = git(root, "ls-files", "-v", "-z").split("\0")
    if any(entry and (entry[0].islower() or entry[0] == "S") for entry in entries):
        raise ValueError("checkout has assume-unchanged or skip-worktree entries")


def verify_inputs(root, head, allowed_outputs=()):
    reject_hidden_index_entries(root)
    allowed = {f"!! {name}" for name in allowed_outputs}
    status = git(root, "status", "--porcelain=v1", "--untracked-files=all", "--ignored=matching", "-z")
    if git(root, "rev-parse", "HEAD") != head or set(status.split("\0")) - (allowed | {""}):
        raise ValueError("checkout HEAD, index, tracked files or non-output inputs changed")


def local_environment():
    info = {"os": platform.system(), "release": platform.release(), "kernel": platform.version(),
            "machine": platform.machine(), "hosted_indicators": [k for k in HOSTED if os.environ.get(k)],
            "gui_indicators": [k for k in ("DISPLAY", "WAYLAND_DISPLAY", "MIR_SOCKET") if os.environ.get(k)]}
    if info["os"] == "Windows":
        import winreg
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") as key:
            for name in ("ProductName", "DisplayVersion", "InstallationType", "CurrentBuildNumber", "UBR"):
                info[name] = winreg.QueryValueEx(key, name)[0]
    elif info["os"] == "Linux":
        info["distribution"] = platform.freedesktop_os_release()
        info["wsl"] = ("microsoft" in (info["release"] + info["kernel"]).lower()
                       or bool(os.environ.get("WSL_INTEROP") or os.environ.get("WSL_DISTRO_NAME")))
        info["container"] = any(Path(p).exists() for p in ("/.dockerenv", "/run/.containerenv", "/run/systemd/container"))
    return info


def headless_inventory(root, env, evidence):
    if any(shutil.which(tool, path=env.get("PATH")) for tool in ("node", "nodejs", "npm", "Xorg", "weston")):
        raise ValueError("headless environment has Node/npm or a display server on PATH")
    inventory = subprocess.check_output(["dpkg-query", "-W", "-f=${db:Status-Status} ${Package} ${Version}\n"],
                                        cwd=root, env=env, timeout=30)
    path = evidence / "headless-packages.log"
    path.write_bytes(inventory)
    if any(line.startswith((b"installed libwebkit2gtk", b"installed xserver-xorg", b"installed nodejs ",
                            b"installed npm ", b"installed weston ", b"installed xvfb ", b"installed ubuntu-desktop"))
           for line in inventory.splitlines()):
        raise ValueError("headless environment contains GUI, WebView or Node packages")
    return digest(path)


def write_json(path, obj):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(obj, ensure_ascii=True, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def resolve(argv):
    if argv[0] == "python":
        return [sys.executable, *argv[1:]]
    tool = "npm.cmd" if os.name == "nt" and argv[0] == "npm" else argv[0]
    exe = shutil.which(tool)
    if exe is None:
        raise FileNotFoundError(tool)
    return [exe, *argv[1:]]


def run_command(argv, cwd, env, output):
    try:
        with subprocess.Popen(argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                              stdout=output, stderr=subprocess.STDOUT) as process:
            try:
                code = process.wait()
                return code, code in (-15, -2, 130, 143, 0xC000013A, -1073741510), None
            except KeyboardInterrupt:
                # The foreground group receives Ctrl+C; collect the child's actual status.
                try:
                    return process.wait(timeout=5), True, None
                except subprocess.TimeoutExpired:
                    process.kill()
                    return process.wait(), True, None
    except OSError as error:
        return None, False, str(error)


def tool_versions(root, env, choices):
    commands = {"python": ["python", "--version"], "git": ["git", "--version"]}
    if any(i.startswith(("RUST-", "ARCH.", "DEP-LOCK.cargo-", "TAURI-BUILD.", "DOCS.cli-version")) for i in choices):
        commands.update(cargo=["cargo", "--version"], rustc=["rustc", "-vV"],
                        rustfmt=["cargo", "fmt", "--version"], clippy=["cargo", "clippy", "--version"])
    if any(i.startswith(("WEB-", "DEP-LOCK.npm-audit")) for i in choices):
        commands.update(node=["node", "--version"], npm=["npm", "--version"])
    if any(i.startswith("DEP-LOCK.cargo-deny-") for i in choices):
        commands["cargo-deny"] = ["cargo-deny", "--version"]
    if any(i.startswith("SECRET.") for i in choices):
        commands["gitleaks"] = ["gitleaks", "version"]
    if any(i.startswith("TAURI-BUILD.") or i == "RUST-LINT.desktop" for i in choices):
        if os.name == "nt":
            commands["msvc"] = ["cl", "/?"]
        else:
            for library in ("webkit2gtk-4.1", "gtk+-3.0", "ayatana-appindicator3-0.1", "librsvg-2.0"):
                commands[library] = ["pkg-config", "--modversion", library]
    results = {}
    for name, command in commands.items():
        try:
            argv = resolve(command)
            run = subprocess.run(argv, cwd=root, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                 stdin=subprocess.DEVNULL, timeout=30)
            output = run.stdout.decode("utf-8", errors="replace")
            results[name] = {"argv": argv, "exit_code": run.returncode, "output": output[:8192]}
        except (OSError, subprocess.TimeoutExpired) as error:
            results[name] = {"exit_code": None, "error": str(error)}
    return results


def missing_tool(key, tools, pins):
    names = []
    if key.startswith(("RUST-", "ARCH.", "DEP-LOCK.cargo-", "TAURI-BUILD.", "DOCS.cli-version")):
        names.extend(("cargo", "rustc"))
    if key.startswith("RUST-FMT."):
        names.append("rustfmt")
    if key.startswith("RUST-LINT."):
        names.append("clippy")
    if key.startswith(("WEB-", "DEP-LOCK.npm-audit")):
        names.extend(("node", "npm"))
    if key.startswith("DEP-LOCK.cargo-deny-"):
        names.append("cargo-deny")
    if key.startswith("SECRET."):
        names.append("gitleaks")
    for name in names:
        item = tools[name]
        token = pins.get(name)
        if item["exit_code"] != 0 or (token and not re.search(rf"(?<![\d.]){re.escape(token)}(?=\s|$)", item["output"])):
            return f"required tool unavailable or not at expected version: {name} {token or ''}".rstrip()
    return None


def assess(key, output, code, root, target):
    """Read only checker-specific contracts; don't turn a successful zero-test run green."""
    if code is None:
        return "NOT TESTED", "command did not start", {}
    if key == "DEP-LOCK.npm-audit":
        try:
            audit = json.loads(output.read_bytes())
            if "error" in audit or not isinstance(audit["metadata"]["vulnerabilities"], dict):
                raise ValueError
        except (TypeError, ValueError, KeyError):
            return "NOT TESTED", "no completed npm advisory report", {}
    if key == "DEP-LOCK.cargo-deny-advisories":
        if not re.search(rb"\badvisories (?:ok|FAILED)\b", output.read_bytes()):
            return "NOT TESTED", "no completed RustSec advisory result", {}
    if code != 0:
        return "FAIL", "command returned a nonzero exit", {}
    if key == "DOCS.cli-version" and not re.search(
            rb"^projectsight [0-9]+\.[0-9]+\.[0-9]+\r?\nSQLite [0-9]+\.[0-9]+\.[0-9]+\r?$", output.read_bytes(), re.M):
        return "FAIL", "documented version probe did not report both ProjectSight and linked SQLite", {}
    artifacts = {}
    suffix = ".exe" if os.name == "nt" else ""
    if key.startswith("RUST-BUILD."):
        files = [target / f"debug/projectsight{suffix}"]
    elif key.startswith("TAURI-BUILD."):
        files = [target / f"debug/projectsight-desktop{suffix}"]
    elif key == "WEB-BUILD.vite":
        dist = root / "apps/desktop/dist"
        files = [dist / "index.html", *sorted((dist / "assets").glob("*.js"))]
        if len(files) < 2:
            return "FAIL", "expected production web assets are missing", {}
    else:
        files = []
    if any(not file.is_file() for file in files):
        return "FAIL", "expected build artifact is missing", {}
    if key == "RUST-BUILD.ubuntu-no-gui":
        dynamic = subprocess.run(["ldd", str(files[0])], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                 check=False, timeout=30)
        with output.open("ab") as log:
            log.write(b"\n--- ldd CLI ---\n" + dynamic.stdout)
        if dynamic.returncode or any(item in dynamic.stdout.lower() for item in
                                     (b"not found", b"webkit", b"libgtk", b"libx11", b"libwayland", b"libsqlite")):
            return "FAIL", "headless CLI links GUI or non-bundled SQLite", {}
    artifacts = {file.relative_to(root).as_posix(): digest(file) for file in files}
    details = {"artifacts_sha256": artifacts} if artifacts else {}
    if key.startswith("RUST-TEST.") or key in ("WEB-TEST.component", "DOCS.regression"):
        raw = output.read_bytes()
        if key.startswith("RUST-TEST."):
            count = sum(map(int, re.findall(rb"test result: ok\. (\d+) passed", raw)))
        elif key == "WEB-TEST.component":
            count = sum(map(int, re.findall(rb"^(?:# |[^\x00-\x7f]+ )?pass (\d+)\s*$", raw, re.M)))
        else:
            count = sum(map(int, re.findall(rb"Ran (\d+) tests? in", raw)))
            if re.search(rb"OK \(skipped=\d+\)", raw):
                return "NOT TESTED", "documentation regressions skipped a required case", {"reported_tests": count}
        if not count:
            return "FAIL", "no passing tests reported", {}
        details["reported_tests"] = count
    if output.stat().st_size == 0 and key not in SILENT_COMMANDS:
        return "FAIL", "expected command output is empty", details
    return "PASS", None, details


def capture(row, version, execution, root, evidence, env, argv, cwd, offline):
    key = row["id"]
    entry = {**{f: row[f] for f in ("id", "command", "environment")}, "version": version, "mode": execution["mode"]}
    if offline and key == "WEB-INSTALL.npm-ci":
        argv = [*argv, "--offline"]
    part = evidence / f"{key}.output.tmp"
    started = now()
    with part.open("xb") as output:
        try:
            command = resolve(argv)
        except FileNotFoundError as error:
            command, code, cancelled, error = argv, None, False, str(error)
        else:
            code, cancelled, error = run_command(command, root / cwd, env, output)
    status, reason, details = ("NOT TESTED", "cancelled", {}) if cancelled else assess(key, part, code, root, Path(env["CARGO_TARGET_DIR"]))
    entry.update(status=status if status != "PASS" or execution["mode"] == "local" else "NOT TESTED", exit_code=code)
    if execution["mode"] != "local" and status == "PASS":
        entry["reason"] = "preflight only: not a supported local run"
    elif reason:
        entry["reason"] = reason
    entry.update(observed_status=status, cancelled=cancelled)
    header = dict(entry, actual_argv=command, cwd=cwd.as_posix(), started_at=started, ended_at=now(),
                  cargo_target_dir=Path(env["CARGO_TARGET_DIR"]).relative_to(root).as_posix(),
                  host=execution["host"], base=execution["base"], manifest_sha256=execution["manifest_sha256"],
                  run_sha256=digest(evidence / "run.json"), launch_error=error,
                  output_bytes=part.stat().st_size, **details)
    log = evidence / f"{key}.log"
    with log.open("xb") as stream, part.open("rb") as output:
        stream.write(json.dumps(header, ensure_ascii=True).encode() + b"\n")
        shutil.copyfileobj(output, stream)
    part.unlink()
    entry.update(log=log.name, sha256=digest(log))
    return entry


@contextmanager
def checkout(source, head, evidence):
    # No source-worktree config, ignored files, npm modules, or Rust artifacts are reused.
    with TemporaryDirectory(prefix="ps-gate-", dir=evidence.parent) as temporary:
        root = Path(temporary) / "repo"
        for key in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"):
            if os.environ.get(key):
                raise ValueError(f"unset {key} before capture")
        with (evidence / "checkout.log").open("xb") as log:
            subprocess.run(["git", "-c", "core.hooksPath=/dev/null", "clone", "--no-checkout", "--local",
                            "--shared", "--", str(source), str(root)], stdout=log, stderr=subprocess.STDOUT, check=True)
            subprocess.run(["git", "-C", str(root), "-c", "core.hooksPath=/dev/null", "-c", "core.autocrlf=false",
                            "checkout", "--detach", head], stdout=log, stderr=subprocess.STDOUT, check=True)
        verify_inputs(root, head)
        yield root


def run(args):
    source = Path(git(Path.cwd(), "rev-parse", "--show-toplevel")).resolve()
    reject_hidden_index_entries(source)
    evidence = args.output.resolve()
    worktrees = git(source, "worktree", "list", "--porcelain", "-z").split("\0")
    if any(evidence.is_relative_to(Path(line.removeprefix("worktree ")).resolve())
           for line in worktrees if line.startswith("worktree ")):
        raise ValueError("evidence directory must be outside the repository worktrees")
    head = args.version.removeprefix("git:")
    if not re.fullmatch(r"git:[0-9a-f]{40}", args.version) or git(source, "rev-parse", "HEAD") != head:
        raise ValueError("version must match current HEAD as git:<full lowercase SHA>")
    base = args.base
    if (not re.fullmatch(r"[0-9a-f]{40}", base) or base == head
            or git(source, "rev-parse", "--verify", f"{base}^{{commit}}") != base
            or subprocess.run(["git", "-C", str(source), "merge-base", "--is-ancestor", base, head]).returncode != 0):
        raise ValueError("base must be a full ancestor commit SHA distinct from HEAD")
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    known = {row["id"]: row for row in manifest}
    if len(known) != len(manifest) or not known:
        raise ValueError("empty or duplicate instance manifest")
    requested = set(args.only or known)
    chosen = requested.copy()
    if chosen - known.keys():
        raise ValueError(f"unknown instance ids: {sorted(chosen - known.keys())}")
    for row in reversed(manifest):
        if row["id"] in chosen:
            chosen.update(row.get("requires", []))
    machine = local_environment()
    native = native_scope(machine)
    mode = "local" if args.native and native and not args.preflight else "preflight"
    if args.no_gui and (native != LINUX or machine["gui_indicators"] or mode != "local"):
        raise ValueError("--no-gui requires supported native Ubuntu, --native and no GUI session indicators")
    evidence.mkdir(parents=True, exist_ok=False)
    results = []
    index = evidence / "index.json"
    supporting = evidence / "prerequisites.json"
    write_json(index, [])
    if chosen != requested:
        write_json(supporting, [])

    def publish(entry):
        results.append(entry)
        primary = entry["id"] in requested
        write_json(index if primary else supporting, [r for r in results if (r["id"] in requested) == primary])
    with checkout(source, head, evidence) as root:
        if mode == "local":
            for path in (Path(__file__).resolve(), MANIFEST, HERE / "t01_gate_result.py"):
                if path.read_bytes() != (root / "scripts" / path.name).read_bytes():
                    raise ValueError(f"capture script or manifest differs from {args.version}: {path.name}")
        env = os.environ.copy()
        for name in ("CARGO_BUILD_TARGET", "CARGO_TARGET_DIR", "RUSTUP_TOOLCHAIN", "CARGO_NET_OFFLINE",
                     "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER",
                     "RUSTC", "RUSTDOC", "GITLEAKS_CONFIG", "GITLEAKS_CONFIG_TOML"):
            env.pop(name, None)
        env.update(CARGO_TARGET_DIR=str(root / "target"), CARGO_TERM_COLOR="never", PYTHONUTF8="1", NO_COLOR="1",
                   NPM_CONFIG_REGISTRY="https://registry.npmjs.org/", NPM_CONFIG_IGNORE_SCRIPTS="true",
                   NPM_CONFIG_OFFLINE="false", NPM_CONFIG_PREFER_OFFLINE="false")
        env["CARGO_NET_OFFLINE"] = "true" if args.offline else "false"
        tools = tool_versions(root, env, chosen)
        package = json.loads((root / "apps/desktop/package.json").read_text(encoding="utf-8"))
        rust = re.search(r'^channel = "([^\"]+)"', (root / "rust-toolchain.toml").read_text(), re.M)[1]
        pins = dict(cargo=rust, rustc=rust, **package["engines"], **{"cargo-deny": "0.22.3", "gitleaks": "8.30.1"})
        execution = dict(version=args.version, base=base, offline=args.offline, checkout=str(root), manifest_sha256=digest(MANIFEST),
                         capture_sha256=digest(Path(__file__)), summary_sha256=digest(HERE / "t01_gate_result.py"),
                         mode=mode, host=machine, native_scope=native, cargo_build_jobs=env.get("CARGO_BUILD_JOBS"),
                         native_attested=args.native and mode == "local", no_gui_attested=args.no_gui,
                         notes=args.environment_note, tools=tools, lock_sha256={name: digest(root / name) for name in (
                             "Cargo.lock", "apps/desktop/package-lock.json")})
        if args.no_gui:
            execution["headless_inventory_sha256"] = headless_inventory(root, env, evidence)
        write_json(evidence / "run.json", execution)
        completed = set()
        for row in manifest:
            key, scope = row["id"], row["environment"]
            if key not in chosen:
                continue
            reason = None
            if scope != "local-supported" and (mode != "local" or (
                    scope != native and not (scope == HEADLESS and args.no_gui))):
                reason = "required native environment not available in this run"
                if args.preflight and scope in (WIN, LINUX) and machine["os"] == ("Windows" if scope == WIN else "Linux"):
                    reason = None  # same-OS build, still preflight only
            if not reason and set(row.get("requires", [])) - completed:
                reason = "prerequisite did not pass in this checkout"
            if not reason and args.offline and key in ("DEP-LOCK.cargo-deny-advisories", "DEP-LOCK.npm-audit"):
                reason = "offline preflight cannot establish freshness of advisory sources"
            reason = reason or missing_tool(key, tools, pins)
            verify_inputs(root, head, OUTPUT_DIRS)
            if reason:
                entry = {f: row[f] for f in ("id", "command", "environment")}
                entry.update(version=args.version, mode=mode, status="NOT TESTED", exit_code=None, reason=reason)
            else:
                cwd, argv = split_command(row["command"], base, head)
                child_env = env
                if key == "RUST-BUILD.ubuntu-no-gui":
                    child_env = dict(env, CARGO_TARGET_DIR=str(root / "target/ubuntu-no-gui"))
                entry = capture(row, args.version, execution, root, evidence, child_env, argv, cwd, args.offline)
            # Don't publish a PASS if the check changed its own acceptance inputs.
            try:
                verify_inputs(root, head, OUTPUT_DIRS)
            except ValueError as error:
                entry.update(status="FAIL", reason=str(error))
                publish(entry)
                raise
            publish(entry)
            if entry.get("observed_status") == "PASS":
                completed.add(key)
            print(f"{key}: {entry['status']} (exit {entry['exit_code']}; {entry.get('reason', 'passed')})", flush=True)
            if entry.get("cancelled"):
                return 130
    return int(any(item["status"] != "PASS" for item in results) or set(known) != requested)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True, help="git:<full SHA>, must match current HEAD")
    parser.add_argument("--base", required=True, help="full reviewed ancestor SHA used for DOCS/SECRET range")
    parser.add_argument("--output", type=Path, required=True, help="new evidence directory outside all repo worktrees")
    parser.add_argument("--only", action="append", help="select an instance (repeatable); includes prerequisites")
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--preflight", action="store_true", help="never emits formal PASS")
    modes.add_argument("--native", action="store_true", help="operator attests native bare-metal or VM, not hosted CI")
    parser.add_argument("--no-gui", action="store_true", help="operator attests a native Ubuntu environment without GUI")
    parser.add_argument("--environment-note", help="non-secret filesystem, permissions and native library/runtime provenance")
    parser.add_argument("--offline", action="store_true", help="preflight only: no online advisory or install fetch")
    args = parser.parse_args()
    if args.offline and not args.preflight:
        parser.error("--offline is only for --preflight")
    if args.native and not args.environment_note:
        parser.error("--native requires --environment-note")
    try:
        return run(args)
    except KeyboardInterrupt:
        return 130
    except (OSError, subprocess.SubprocessError, ValueError, KeyError, TypeError) as error:
        print(f"Capture stopped: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
