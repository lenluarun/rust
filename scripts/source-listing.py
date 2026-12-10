"""Print the tracked file tree and each UTF-8 source file, grouped by milestone."""
from pathlib import Path
import subprocess
import sys


def milestone(path):
    name = path.name
    if "fixtures" in path.parts or "snapshots" in path.parts or name in {
        "profiles.toml", "profiles.rs"
    }:
        return "C • Built-in profiles and fixtures"
    if name in {"tokens.rs", "stats.rs"}:
        return "D • Tokens and statistics"
    if "assets" in path.parts or name in {"branding.rs", "mascot.rs", "main.rs", "cli.rs"}:
        return "E • CLI commands and Lenlu Groups branding"
    if name in {"config.rs", "profile.rs", "engine.rs", "capture.rs", "rules.rs"}:
        return "B • Configuration and filters"
    if name in {"runner.rs", "Cargo.toml", "Cargo.lock", ".gitignore", "lib.rs"}:
        return "A • Workspace and runner"
    return "F • Benchmarks, workflows and documentation"


def print_tree(tree, prefix=""):
    items = sorted(tree.items())
    for index, (name, children) in enumerate(items):
        last = index + 1 == len(items)
        print(prefix + ("└── " if last else "├── ") + name)
        print_tree(children, prefix + ("    " if last else "│   "))


def main():
    root = Path(__file__).resolve().parents[1]
    listing = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
    files = [Path(name) for name in listing.decode().split("\x00") if name]
    tree = {}
    for path in files:
        branch = tree
        for part in path.parts:
            branch = branch.setdefault(part, {})
    sys.stdout.reconfigure(encoding="utf-8")
    print("rustycli/")
    print_tree(tree)
    for group in sorted({milestone(path) for path in files}):
        print(f"\n{group}")
        for path in sorted(path for path in files if milestone(path) == group):
            print(f"\n──── {path.as_posix()} ────")
            print((root / path).read_text(encoding="utf-8"), end="")


if __name__ == "__main__":
    main()
