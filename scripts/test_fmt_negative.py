"""Run the real formatting check against an isolated malformed Rust fixture."""

from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory


def main():
    toolchain = Path(__file__).resolve().parent.parent / "rust-toolchain.toml"
    with TemporaryDirectory(prefix="projectsight-fmt-negative-") as directory:
        root = Path(directory)
        shutil.copyfile(toolchain, root / toolchain.name)
        (root / "Cargo.toml").write_text('[package]\nname="fmt-negative"\nversion="0.0.0"\nedition="2024"\n', encoding="utf-8")
        (root / "src").mkdir()
        (root / "src" / "lib.rs").write_text('pub fn fmt_negative(   )   {}\n', encoding="utf-8")
        result = subprocess.run(["cargo", "fmt", "--all", "--", "--check"], cwd=root, capture_output=True, text=True)
        print(result.stdout, end="")
        print(result.stderr, end="")
        if result.returncode != 1 or "+pub fn fmt_negative() {}" not in result.stdout:
            print(f"Expected rustfmt to reject the deliberate formatting error, got {result.returncode}")
            return 1
        print("Formatting error rejected (cargo fmt exit 1)")
        return 0


if __name__ == "__main__":
    raise SystemExit(main())
