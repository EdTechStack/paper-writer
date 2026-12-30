#!/usr/bin/env python3
"""Write components.json (schema 1, overview §10) for the archives in a dist dir.

Archives are found by name:
  tw-typst-engine-<ver>-<target>.tar.zst, tex-<year>-<target>.tar.zst,
  fonts-thesis-<n>.tar.zst, styles-csl-<n>.tar.zst,
  template-uni-ms-thesis-<ver>.tar.zst, dict-<lang>-<n>.tar.zst
Sidecars: `<archive>.installed` (unpacked bytes), `<archive>.minisig` (signature,
release builds only).

Usage:
  make-manifest.py --dist DIR --base-url URL --out FILE [--dev]
`--base-url file:///abs/dist/` for dev manifests, the GitHub release download
URL for releases.
"""
import argparse
import datetime
import glob
import hashlib
import json
import os
import re

try:
    import tomllib
except ModuleNotFoundError:  # Python 3.10 (Ubuntu 22.04 CI)
    tomllib = None

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
# One TeX archive serves two targets: universal Mac binaries, and x64 Windows binaries
# that ARM64 PCs run under emulation. Linux has one archive per target.
# Raise it when `TEXLIVE_PACKAGES` changes within one TeX Live year, so that people who have
# the older pack get an update. The version stays the year: apps find the pack by it.
TEX_REVISION = 1
# The same for the Typst engine: raise it when our engine changes while Typst's version stays.
# 1: reports letters that no font can print (Issue 12). Set it back to 0 with a new Typst version.
ENGINE_REVISION = 1
TEX_TARGETS = {
    "universal-apple-darwin": ["aarch64-apple-darwin", "x86_64-apple-darwin"],
    "x86_64-pc-windows-msvc": ["aarch64-pc-windows-msvc", "x86_64-pc-windows-msvc"],
}


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def upstream():
    vals = {}
    with open(os.path.join(ROOT, "templates/uni-ms-thesis/UPSTREAM"), encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if line and not line.startswith("#") and "=" in line:
                k, v = line.split("=", 1)
                vals[k] = v
    return vals


def template_metadata():
    path = os.path.join(ROOT, "templates/uni-ms-thesis/adapter/template.toml")
    if tomllib is not None:
        with open(path, "rb") as f:
            return tomllib.load(f)
    # Minimal TOML fallback for Python 3.10: only `universities = [...]` is needed.
    text = open(path, encoding="utf-8").read()
    m = re.search(r'^universities\s*=\s*\[(.*?)\]', text, re.S | re.M)
    if not m:
        return {"universities": []}
    return {"universities": [json.loads(s) for s in re.findall(r'"(?:[^"\\]|\\.)*"', m.group(1))]}


def entry(path, base_url, **fields):
    name = os.path.basename(path)
    e = {"id": None, "version": None}
    e.update(fields)
    e["url"] = base_url + name
    e["size"] = os.path.getsize(path)
    installed = path + ".installed"
    e["installed_size"] = int(open(installed).read().strip()) if os.path.exists(installed) else e["size"]
    e["sha256"] = sha256(path)
    sig = path + ".minisig"
    if os.path.exists(sig):
        e["minisig"] = open(sig, encoding="utf-8").read()
    return e


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dist", required=True)
    ap.add_argument("--base-url", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--dev", action="store_true")
    a = ap.parse_args()
    base = a.base_url if a.base_url.endswith("/") else a.base_url + "/"
    comps = []

    for p in sorted(glob.glob(os.path.join(a.dist, "tw-typst-engine-*.tar.zst"))):
        m = re.match(r"tw-typst-engine-(\d+\.\d+\.\d+)-(.+)\.tar\.zst$", os.path.basename(p))
        if m:
            comps.append(entry(p, base, id="typst-engine", version=m.group(1), revision=ENGINE_REVISION,
                               label="Typst compiler", protocol=4, target=m.group(2)))

    for p in sorted(glob.glob(os.path.join(a.dist, "tex-*.tar.zst"))):
        m = re.match(r"tex-(\d+)-(.+)\.tar\.zst$", os.path.basename(p))
        if not m:
            continue
        targets = TEX_TARGETS.get(m.group(2), [m.group(2)])
        for target in targets:
            comps.append(entry(p, base, id="tex", version=m.group(1), revision=TEX_REVISION, label="TeX Live",
                               detail="pdfLaTeX · XeLaTeX · LuaLaTeX · biber", target=target))

    for p in sorted(glob.glob(os.path.join(a.dist, "fonts-thesis-*.tar.zst"))):
        v = re.match(r"fonts-thesis-(.+)\.tar\.zst$", os.path.basename(p)).group(1)
        comps.append(entry(p, base, id="fonts-thesis", version=v, label="Thesis fonts",
                           detail="Libertinus, New Computer Modern"))

    for p in sorted(glob.glob(os.path.join(a.dist, "styles-csl-*.tar.zst"))):
        v = re.match(r"styles-csl-(.+)\.tar\.zst$", os.path.basename(p)).group(1)
        comps.append(entry(p, base, id="styles-csl", version=v, label="Citation styles",
                           detail="IEEE, APA, Chicago"))

    dict_labels = {
        "en_US": ("English (US) dictionary", "Hunspell · SCOWL · MIT/BSD"),
        "de_DE": ("German dictionary", "Hunspell · igerman98 · GPL"),
    }
    for p in sorted(glob.glob(os.path.join(a.dist, "dict-*.tar.zst"))):
        m = re.match(r"dict-([A-Za-z]{2,3}_[A-Z]{2})-(.+)\.tar\.zst$", os.path.basename(p))
        if m:
            label, detail = dict_labels.get(m.group(1), (f"{m.group(1)} dictionary", "Hunspell"))
            comps.append(entry(p, base, id=f"dict:{m.group(1)}", version=m.group(2), label=label, detail=detail))

    up = upstream()
    tpl = template_metadata()
    for p in sorted(glob.glob(os.path.join(a.dist, "template-uni-ms-thesis-*.tar.zst"))):
        v = re.match(r"template-uni-ms-thesis-(.+)\.tar\.zst$", os.path.basename(p)).group(1)
        raw = up["REPO"].replace("https://github.com/", "https://raw.githubusercontent.com/")
        comps.append(entry(
            p, base,
            id="template:uni-ms-thesis", version=v, label="Münster thesis template",
            detail="Unofficial · Florian Bohlken · MIT",
            unofficial=True,
            universities=tpl["universities"],
            upstream={"repo": up["REPO"], "commit": up["COMMIT"]},
            requires=["fonts-thesis"],
            packages=["@preview/outrageous:0.4.1"],
            extras=[{
                "id": "logo",
                "url": f"{raw}/{up['COMMIT']}/{up['LOGO_PATH']}",
                "sha256": up["LOGO_SHA256"],
                "path": "extras/logo.svg",
                "fallback": "assets/placeholder-logo.svg",
            }],
        ))

    manifest = {
        "schema": 1,
        "generated": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "components": comps,
    }
    if a.dev:
        manifest["dev"] = True
    with open(a.out, "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2, ensure_ascii=False)
        f.write("\n")
    print(f"wrote {a.out} ({len(comps)} components)")


if __name__ == "__main__":
    main()
