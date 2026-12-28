#!/usr/bin/env python3
"""Collects the licenses of what gets into dist/*.bin: tools/make_licenses.py

Fills licenses/ from cargo's folder and the `esp` toolchain, and writes the
table of the crates to licenses/rust-crates/README.md. Run it after build.sh
when a version changed. Copyright (c) 2026 haruka_apps. MIT License.
"""
import json
import os
import re
import shutil
import subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "licenses")
TARGET = "xtensa-esp32s3-none-elf"
# Crates whose package has no license file: from their repository.
REPOSITORY = {"embassy-rs/embassy": "embassy", "embedded-storage": "embedded-storage", "esp-rs/esp-hal": "esp-hal",
              "esp-rs/esp-pacs": "esp-pacs", "yvt/rlsf": "rlsf", "japaric/ufmt": "ufmt", "reem/rust-void": "void"}
NAMES = re.compile(r"(licen[cs]e|copying|notice|unlicense|copyright)", re.I)


def run(*args):
    return subprocess.run(args, cwd=ROOT, check=True, capture_output=True, text=True).stdout


def main():
    tree = run("cargo", "tree", "--locked", "--target", TARGET, "-e", "normal,no-proc-macro", "--prefix", "none",
               "--format", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
    meta = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1"))
    out = os.path.join(OUT, "rust-crates")
    shutil.rmtree(out, ignore_errors=True)
    rows = []
    for p in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
        name, version = p["name"], p["version"]
        if (name, "v" + version) not in used or p["authors"] == ["haruka_apps"]:
            continue  # not in the program, or this repository's own
        top = os.path.dirname(p["manifest_path"])
        to = os.path.join(out, "%s-%s" % (name, version))
        files = [f for f in sorted(os.listdir(top)) if NAMES.search(f)]
        for f in files:
            os.makedirs(to, exist_ok=True)
            copy = shutil.copytree if os.path.isdir(os.path.join(top, f)) else shutil.copyfile
            copy(os.path.join(top, f), os.path.join(to, f))
        there = next((v for k, v in REPOSITORY.items() if k in (p["repository"] or "")), None)
        there = "`../from-repositories/%s-*.txt`" % there if there else "(none in the package)"
        rows.append("| %s | %s | %s | %s | %s | %s |" % (
            name, version, p["license"] or "?", "changed copy" if top.startswith(ROOT) else "as it is",
            p["repository"] or "https://crates.io/crates/" + name,
            "`%s-%s/`" % (name, version) if files else there))
    with open(os.path.join(out, "README.md"), "w") as f:
        f.write("# Rust crates in the firmware\n\nMade by tools/make_licenses.py from `cargo tree`.\n\n"
                "| Crate | Version | License | | Repository | License files |\n|---|---|---|---|---|---|\n")
        f.write("\n".join(rows) + "\n")
    print(len(rows), "crates;", sum("(none" in r for r in rows), "without a license file")
    root = run("rustc", "+esp", "--print", "sysroot").strip()
    to = os.path.join(OUT, "rust-std")
    shutil.rmtree(to, ignore_errors=True)
    shutil.copytree(root + "/share/doc/rust", to, ignore=shutil.ignore_patterns("html", "COPYRIGHT.html", "README.md"))


if __name__ == "__main__":
    main()
