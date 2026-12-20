"""Capture exact-SHA BOOT-01 build or BOOT-02 CLI evidence; never certify a GUI launch."""
import argparse
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
VERSION = "1.95.0"
# Microsoft Windows release health identifies 26H2 as OS build 26300.


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def host_identity():
    if sys.platform == "win32":
        query = ("$os=Get-CimInstance Win32_OperatingSystem; "
                 "$v=Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion'; "
                 "@{display=$v.DisplayVersion;build=$os.BuildNumber;ubr=$v.UBR;"
                 "client=($os.ProductType -eq 1);arch=$env:PROCESSOR_ARCHITECTURE} | ConvertTo-Json -Compress")
        raw = subprocess.check_output(["powershell.exe", "-NoProfile", "-Command", query], text=True)
        details = json.loads(raw)
        eligible = (details["client"] and details["build"] == "26300" and details["display"] == "26H2"
                    and details["arch"] == "AMD64")
        return {"system": "Windows", **details}, eligible
    if sys.platform == "linux":
        info = platform.freedesktop_os_release()
        virt = subprocess.run(["systemd-detect-virt", "--container"], capture_output=True, text=True)
        # Exit 1 + 'none' is the systemd tool's negative container-probe result.
        eligible = (info.get("ID") == "ubuntu" and info.get("VERSION_ID") == "24.04"
                    and platform.machine() == "x86_64" and "microsoft" not in platform.release().lower()
                    and virt.returncode == 1 and virt.stdout.strip() == "none"
                    and not os.environ.get("GITHUB_ACTIONS"))
        return {"system": "Linux", "release": info.get("PRETTY_NAME"), "machine": platform.machine(),
                "kernel": platform.release(), "container_probe": virt.stdout.strip()}, eligible
    return {"system": sys.platform}, False


def clean_inputs(web_generated=False):
    flags = git("ls-files", "-v", "-z")
    if any(row[0] != "H" for row in flags.split("\0") if row):
        raise ValueError("unexpected index flags (skip-worktree, assume-unchanged, or unresolved inputs)")
    if git("status", "--porcelain=v1", "--untracked-files=all"):
        raise ValueError("checked-out and staged files must match the identified Git input")
    allowed = ("apps/desktop/node_modules/", "apps/desktop/dist/", "apps/desktop/src-tauri/gen/schemas/") if web_generated else ()
    ignored = git("-c", "core.quotePath=false", "ls-files", "--others", "--ignored", "--exclude-standard")
    if any(not row.startswith(allowed) for row in ignored.splitlines()):
        raise ValueError("unexpected ignored input: use a fresh checkout without caches/config overrides")


def external_build_inputs(evidence_dir):
    # Record hashes, not file contents or values that might contain registry credentials.
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    paths = {cargo_home / name for name in ("config", "config.toml")}
    for directory in (ROOT, *ROOT.parents):
        paths.update(directory / ".cargo" / name for name in ("config", "config.toml"))
    non_checkout_files = [path for path in paths if path.is_file() and not path.is_relative_to(ROOT)]
    env_names = sorted(name for name in os.environ if name.startswith(("CARGO_", "RUSTUP_", "RUSTFLAGS", "RUSTC", "NPM_CONFIG_")))
    return {"configuration": {str(path): file_digest(path) for path in sorted(non_checkout_files)},
            "override_names": env_names, "target_dir": str(evidence_dir / "target")}


def file_digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("desktop-build", "headless"))
    parser.add_argument("sha")
    parser.add_argument("evidence_dir", type=Path, help="new directory outside the checkout")
    parser.add_argument("--development", action="store_true", help="allow a development host, never formal evidence")
    args = parser.parse_args()
    out = args.evidence_dir.resolve()
    if out.is_relative_to(ROOT) or ROOT.is_relative_to(out) or out.exists():
        parser.error("evidence directory must be new and outside the checkout")
    if git("rev-parse", "HEAD") != args.sha:
        parser.error("HEAD must match the exact requested SHA")
    try:
        clean_inputs()
    except ValueError as exc:
        parser.error(str(exc))
    out.mkdir(parents=True)
    manifest = {"version": args.sha, "mode": args.mode, "development": args.development,
                "utc": dt.datetime.now(dt.timezone.utc).isoformat(), "steps": []}
    env = dict(os.environ, CARGO_TARGET_DIR=str(out / "target"), CARGO_TERM_COLOR="never",
               NO_COLOR="1", NPM_CONFIG_IGNORE_SCRIPTS="true")

    def run(name, *command, cwd=ROOT):
        print(f"{name}: {subprocess.list2cmdline(command)}", flush=True)
        record = {"command": list(command), "cwd": str(cwd), "log": f"{name}.log"}
        manifest["steps"].append(record)
        with (out / record["log"]).open("wb") as log:
            try:
                result = subprocess.run(command, cwd=cwd, env=env, stdout=log, stderr=subprocess.STDOUT, timeout=1800)
            except OSError as exc:
                log.write(f"Tool did not start: {exc}\n".encode())
                record["error"] = type(exc).__name__
                raise
            except subprocess.TimeoutExpired:
                log.write(b"Tool exceeded the evidence capture time budget\n")
                record["error"] = "timeout"
                raise
            finally:
                log.flush()
                record["sha256"] = file_digest(out / record["log"])
        record["exit_code"] = result.returncode
        if result.returncode:
            raise subprocess.CalledProcessError(result.returncode, command)
        return (out / record["log"]).read_bytes()

    status = "NOT TESTED"
    try:
        manifest["host"], candidate = host_identity()
        manifest["external_build_inputs"] = external_build_inputs(out)
        if not candidate and not args.development:
            raise ValueError("host does not match a required native environment")
        for file in ("Cargo.lock", "apps/desktop/package-lock.json", "rust-toolchain.toml"):
            manifest[file] = file_digest(ROOT / file)
        if not run("rustc", "rustc", "-vV").startswith(f"rustc {VERSION} ".encode()):
            raise ValueError("unexpected Rust version")
        run("cargo", "cargo", "--version")
        if args.mode == "headless":
            if sys.platform != "linux":
                raise ValueError("the headless path requires Ubuntu/Linux")
            if any(os.environ.get(key) for key in ("DISPLAY", "WAYLAND_DISPLAY")):
                raise ValueError("use a genuine headless environment, not a desktop session")
            if any(shutil.which(cmd) for cmd in ("node", "nodejs", "npm", "Xorg", "weston")):
                raise ValueError("headless host must not have Node/npm or a display server on PATH")
            inventory = run("packages", "dpkg-query", "-W", "-f=${db:Status-Status} ${Package} ${Version}\n")
            if any(line.startswith((b"installed libwebkit2gtk", b"installed xserver-xorg", b"installed nodejs ",
                                    b"installed npm ", b"installed weston ", b"installed xvfb ")) for line in inventory.splitlines()):
                raise ValueError("headless host has a desktop, WebView or Node package")
            run("cc", "cc", "--version")
            run("build", "cargo", "build", "--locked", "-p", "projectsight-cli")
            run("graph", sys.executable, "-B", "scripts/check_arch.py")
            exe = out / "target/debug/projectsight"
            linked = run("dynamic", "ldd", str(exe)).lower()
            if any(lib in linked for lib in (b"not found", b"webkit", b"libgtk", b"libx11", b"libwayland", b"libsqlite")):
                raise ValueError("unexpected desktop or non-bundled SQLite dependency in CLI")
            if b"\nSQLite " not in run("sqlite", str(exe), "--version"):
                raise ValueError("CLI did not report actual bundled SQLite version")
        else:
            npm = "npm.cmd" if sys.platform == "win32" else "npm"
            if run("node", "node", "--version").strip() != b"v26.13.0" or run("npm", npm, "--version").strip() != b"11.20.0":
                raise ValueError("unexpected Node/npm version")
            if sys.platform == "linux":
                run("native-libs", "pkg-config", "--modversion", "webkit2gtk-4.1", "gtk+-3.0", "libsoup-3.0")
                run("cc", "cc", "--version")
            else:
                run("msvc", "where.exe", "cl.exe")
                query = ("Get-Item (Get-Command cl.exe).Source | Select-Object -ExpandProperty VersionInfo | "
                         "Select-Object FileVersion,ProductVersion; "
                         "Write-Output (\"WindowsSDKVersion=\" + $env:WindowsSDKVersion); "
                         "Get-ChildItem \"${env:ProgramFiles(x86)}\\Microsoft\\EdgeWebView\\Application\" "
                         "-Filter msedgewebview2.exe -Recurse -ErrorAction SilentlyContinue | "
                         "ForEach-Object { $_.VersionInfo.ProductVersion }")
                run("windows-sdk-webview", "powershell.exe", "-NoProfile", "-Command", query)
            web = ROOT / "apps/desktop"
            run("npm-ci", npm, "ci", "--ignore-scripts", "--no-audit", "--no-fund", cwd=web)
            run("web-build", npm, "run", "build", cwd=web)
            run("build", "cargo", "build", "--locked", "-p", "projectsight-desktop")
            exe = out / "target/debug" / ("projectsight-desktop.exe" if sys.platform == "win32" else "projectsight-desktop")
            manifest["launch"] = "NOT TESTED: record actual UI/rendering separately"
        clean_inputs(web_generated=args.mode == "desktop-build")
        if git("rev-parse", "HEAD") != args.sha:
            raise ValueError("candidate changed while capturing evidence")
        manifest["artifact"] = {"path": str(exe), "sha256": file_digest(exe)}
        status = "DEVELOPMENT ONLY" if args.development else "CAPTURED: independent review required"
        print(f"{status}: {exe}")
        return 0
    except (ValueError, OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired) as exc:
        if isinstance(exc, (subprocess.CalledProcessError, subprocess.TimeoutExpired)):
            status = "FAIL"
        manifest["reason"] = str(exc)
        print(f"{status}: {exc}", file=sys.stderr)
        return 1 if status == "FAIL" else 2
    finally:
        manifest["capture_status"] = status
        (out / "boot.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main())
