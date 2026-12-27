"""Writes THIRD-PARTY.md, every Rust crate and npm package that ships in Prism Meta with its license, and
THIRD-PARTY-LICENSES.txt, the text of those licenses. Fails when one is not under a permissive license (MIT, BSD, Apache 2.0,
ISC, Zlib and the like).

    python tools/third_party.py            write both files
    python tools/third_party.py --check    only check the licenses, and that both files are up to date

Rust crates come from `cargo tree` for Windows and for Apple silicon Macs, without test-only crates and build tools, for the
main workspace and the desktop app's workspace. npm packages come from `npm ls --omit=dev` in app/ui, so run `npm ci` there
first. Adapted from the script in the sibling Prism apps.
"""

import json
import os
import re
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
UI = os.path.join(ROOT, "app", "ui")
MANIFESTS = (os.path.join(ROOT, "Cargo.toml"), os.path.join(ROOT, "app", "src-tauri", "Cargo.toml"))
TARGETS = ("x86_64-pc-windows-msvc", "aarch64-apple-darwin")
# License names counted as permissive. An expression passes when every AND part has a permissive choice.
PERMISSIVE = {
    "MIT", "MIT-0", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "0BSD", "ISC",
    "Zlib", "Unlicense", "BSL-1.0", "CC0-1.0", "Unicode-3.0", "Unicode-DFS-2016", "BlueOak-1.0.0",
}
OWN = re.compile(r"^(prism-meta|meta-(engine|api|cli))$")
# Accepted by name, as in the other Prism apps: MPL-2.0 crates Tauri needs for the window, used unchanged.
EXCEPTIONS = {(n, "MPL-2.0") for n in ("cssparser", "cssparser-macros", "dtoa-short", "selectors", "option-ext")}
LICENSE_FILE = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)", re.I)


def permissive(expr):
    if not expr:
        return False
    e = expr.replace("/", " OR ").replace("(", " ").replace(")", " ")
    parts = (re.split(r"\s+OR\s+", part) for part in re.split(r"\s+AND\s+", e))
    return all(any(c.strip() in PERMISSIVE for c in choices) for choices in parts)


def cargo(*args):
    return subprocess.run(["cargo", *args], capture_output=True, text=True, encoding="utf-8", check=True, cwd=ROOT).stdout


def crates(manifest):
    found = {}
    # The main workspace is listed by the command layer, so the test server's own crates stay out.
    what = ["-p", "meta-api"] if manifest == MANIFESTS[0] else []
    for target in TARGETS:
        out = cargo("tree", "--locked", "--color", "never", "--manifest-path", manifest, "--target", target, "-e", "normal",
                    "--prefix", "none", "--format", "{p}\t{l}", *what)
        for line in out.splitlines():
            if "\t" not in line:
                continue
            package, lic = line.replace(" (*)", "").split("\t", 1)
            name, version = package.split()[:2]
            if not OWN.match(name):
                found[(name, version.lstrip("v"))] = lic.strip()
    return found


def crate_folders():
    folders = {}
    for manifest in MANIFESTS:
        data = json.loads(cargo("metadata", "--locked", "--format-version", "1", "--manifest-path", manifest))
        for p in data["packages"]:
            folders[(p["name"], p["version"])] = os.path.dirname(p["manifest_path"])
    return folders


def npm_packages():
    npm = shutil.which("npm") or shutil.which("npm.cmd")
    if not npm:
        sys.exit("npm was not found; install Node.js so the interface's packages can be listed")
    out = subprocess.run([npm, "ls", "--omit=dev", "--all", "--json"], capture_output=True, text=True, encoding="utf-8", cwd=UI).stdout
    tree = json.loads(out or "{}")
    if not tree.get("dependencies"):
        sys.exit("npm listed no packages for app/ui; run npm ci there first")
    found, folders = {}, {}

    def walk(deps):
        for name, info in (deps or {}).items():
            folder = os.path.join(UI, "node_modules", *name.split("/"))
            package = os.path.join(folder, "package.json")
            if os.path.exists(package):
                key = (name, info.get("version", ""))
                with open(package, encoding="utf-8") as f:
                    found[key] = json.load(f).get("license", "")
                folders[key] = folder
            walk(info.get("dependencies"))

    walk(tree["dependencies"])
    return found, folders


def license_texts(shipped, folders):
    """Each different license text once, with the components it came with. A component that has no license file is named."""
    texts, without = {}, []
    for key in sorted(shipped):
        folder = folders.get(key, "")
        files = sorted(f for f in (os.listdir(folder) if folder else []) if LICENSE_FILE.match(f) and os.path.isfile(os.path.join(folder, f)))
        for f in files:
            with open(os.path.join(folder, f), encoding="utf-8", errors="replace") as h:
                text = "\n".join(line.rstrip() for line in h.read().strip("\ufeff\n\r ").splitlines())
            users = texts.setdefault(text, [])
            if key not in users:
                users.append(key)
        if not files:
            without.append(key)
    line = "=" * 100
    out = ["The licenses of the components listed in THIRD-PARTY.md, as each component carries them.", ""]
    if without:
        out += ["These carry no license file of their own. THIRD-PARTY.md names the license each is published under:", ""]
        out += [f"  {n} {v}: {shipped[(n, v)]}" for n, v in without] + [""]
    for text, users in sorted(texts.items(), key=lambda t: (t[1], t[0])):
        out += [line, ", ".join(f"{n} {v}" for n, v in users), line, "", text, ""]
    return "\n".join(out)


def table(d, head):
    rows = [f"| {head} | Version | License |", "|---|---|---|"]
    return rows + [f"| {n} | {v} | {lic} |" for (n, v), lic in sorted(d.items(), key=lambda x: (x[0][0].lower(), x[0][1]))]


def main():
    check = "--check" in sys.argv
    engine, app = (crates(m) for m in MANIFESTS)
    window = {k: v for k, v in app.items() if k not in engine}
    npm, npm_folders = npm_packages()
    shipped = {**engine, **window, **npm}
    bad = [(k, v) for k, v in shipped.items() if not permissive(v) and (k[0], v) not in EXCEPTIONS]
    for (n, v), lic in sorted(bad):
        print(f"not permissive or not stated: {n} {v}: {lic or '(none)'}")
    print(f"{len(engine)} engine crates, {len(window)} more for the window, {len(npm)} npm packages; {len(bad)} to look at")
    exceptions = sorted({n for (n, _), lic in shipped.items() if (n, lic) in EXCEPTIONS})

    listing = "\n".join([
        "# Third-party components",
        "",
        "Everything built into Prism Meta that others wrote, each with its license as its authors publish it. Where a component",
        "offers a choice, Prism Meta uses it under the MIT or Apache 2.0 terms where it can. The texts are in",
        "THIRD-PARTY-LICENSES.txt. `python tools/third_party.py` writes both files and checks that every license is permissive.",
        "",
        f"One exception to that rule, by name: {', '.join(exceptions)}.",
        "The window needs them, and they are under MPL-2.0, which asks only that changes to those files be shared. Prism Meta",
        "uses them unchanged. Their source is at crates.io.",
        "",
        "The lists cover Windows and Apple silicon Macs. A few crates are used on only one of them. The window is drawn by the",
        "system's own web view. The interface uses the Inter typeface, whose license is in Inter-OFL.txt.",
        "",
        "## Rust crates in the calculations and reports",
        "",
        *table(engine, "Crate"),
        "",
        "## Rust crates the desktop window adds",
        "",
        *table(window, "Crate"),
        "",
        "## npm packages in the interface",
        "",
        *table(npm, "Package"),
        "",
    ])
    files = {"THIRD-PARTY.md": listing, "THIRD-PARTY-LICENSES.txt": license_texts(shipped, {**crate_folders(), **npm_folders})}
    for name, text in files.items():
        path = os.path.join(ROOT, name)
        if not check:
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                f.write(text)
            print(f"wrote {name}")
            continue
        current = ""
        if os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                current = f.read()
        if current != text:
            print(f"{name} is out of date; run python tools/third_party.py and commit it")
            bad.append(name)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
