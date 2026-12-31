#!/usr/bin/env python3
"""Writes the licences of all crates in FurlApp for Linux to standard output; build-linux.sh --app puts them into the package."""
import json, pathlib, subprocess

TARGET = "x86_64-unknown-linux-gnu"
run = lambda *a: subprocess.run(["cargo", *a], check=True, capture_output=True, text=True).stdout
tree = run("tree", "--locked", "--target", TARGET, "-p", "furl-app", "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}")
used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
packages = json.loads(run("metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET))["packages"]

texts, rows = {}, []
for p in sorted(packages, key=lambda p: (p["name"], p["version"])):
    if (p["name"], "v" + p["version"]) not in used or p["source"] is None:
        continue
    name = f'{p["name"]} {p["version"]}'
    folder = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(("LICEN", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")))
    authors = ", ".join(a.split(" <")[0] for a in p["authors"])
    rows.append(f'{name}: {p["license"]}' + (f", by {authors}" if authors else "") + (f', {p["repository"]}' if p["repository"] else "")
                + ("" if files else " (its package has no text of the licence)"))
    for f in files:
        text = "\n".join(line.rstrip() for line in f.read_text("utf-8", "replace").strip().splitlines())
        texts.setdefault(text, []).append(name)

print("FurlApp for Linux contains these crates of Rust beside Furl itself, each under the licence named. Where there is a choice, it is MIT.\n")
print("\n".join(rows))
for text, names in texts.items():
    print("\n" + "=" * 100 + "\n" + ", ".join(names) + "\n" + "-" * 100 + "\n" + text)
