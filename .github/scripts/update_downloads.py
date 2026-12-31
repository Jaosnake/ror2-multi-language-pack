"""Update total download counter badge in README.md, README.pt-BR.md and docs/PACKS.md.

Sources:
- Thunderstore (all versions of all packages owned by Jaosnake)
- Hexium (all versions of all packages owned by Jaosnake)
- GitHub Releases (installer binaries and release ZIPs in ror2-multi-language-pack and CENI_Reload)

Usage:
  python .github/scripts/update_downloads.py [--force]
"""
import datetime as dt
import gzip
import json
import os
import pathlib
import re
import sys
import time
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
DATA_FILE = ROOT / "docs" / "downloads.json"

OWNER = "Jaosnake"
THUNDERSTORE_URL = "https://thunderstore.io/c/riskofrain2/api/v1/package/"
HEXIUM_URL = "https://riskofrain2.hexium.gg/api/v1/package/"
GITHUB_RELEASES_URL = "https://api.github.com/repos/Jaosnake/%s/releases?per_page=100"
GITHUB_REPOS = ("ror2-multi-language-pack", "CENI_Reload")
INSTALLER_SUFFIXES = (".exe", "-linux.tar.gz", "-linux-x86_64")

START_MARK = "<!-- DOWNLOADS:START -->"
END_MARK = "<!-- DOWNLOADS:END -->"
BLOCK_RE = re.compile(re.escape(START_MARK) + r".*?" + re.escape(END_MARK), re.S)


def fetch_json(url, headers=None, retries=3):
    req_headers = {"User-Agent": "ror2-multi-language-pack-download-counter", "Accept-Encoding": "gzip"}
    if headers:
        req_headers.update(headers)
    for attempt in range(1, retries + 1):
        try:
            req = urllib.request.Request(url, headers=req_headers)
            with urllib.request.urlopen(req, timeout=180) as resp:
                raw = resp.read()
                if resp.headers.get("Content-Encoding") == "gzip":
                    raw = gzip.decompress(raw)
                return json.loads(raw.decode("utf-8"))
        except Exception as exc:
            if attempt == retries:
                raise
            print(f"warning: attempt {attempt} failed for {url} ({exc}); retrying", flush=True)
            time.sleep(5 * attempt)


def count_store(url):
    total = 0
    packages = 0
    for pkg in fetch_json(url):
        if pkg.get("owner") != OWNER:
            continue
        packages += 1
        total += sum(v.get("downloads", 0) for v in pkg.get("versions", []))
    return packages, total


def count_github():
    headers = {}
    token = os.environ.get("GITHUB_TOKEN")
    if token:
        headers["Authorization"] = f"Bearer {token}"
    total = 0
    for repo in GITHUB_REPOS:
        for rel in fetch_json(GITHUB_RELEASES_URL % repo, headers=headers):
            tag = rel.get("tag_name", "")
            assets = rel.get("assets", [])
            if tag.startswith("installer-v"):
                total += sum(a.get("download_count", 0) for a in assets if a.get("name", "").endswith(INSTALLER_SUFFIXES))
            elif not tag.endswith("-review"):
                total += sum(a.get("download_count", 0) for a in assets if a.get("name", "").endswith(".zip"))
    return total


def fmt_en(n):
    return f"{n:,}"


def fmt_pt(n):
    return f"{n:,}".replace(",", ".")


def badge_markdown(label, formatted_num):
    q_label = urllib.parse.quote(label, safe="")
    q_num = urllib.parse.quote(formatted_num, safe="")
    return f"![{label}](https://img.shields.io/badge/{q_label}-{q_num}-brightgreen?style=flat-square)"


def update_markdown(path, label, formatted_num):
    text = path.read_text(encoding="utf-8")
    if START_MARK not in text or END_MARK not in text:
        raise RuntimeError(f"missing {START_MARK} / {END_MARK} markers in {path.name}")
    replacement = f"{START_MARK}\n{badge_markdown(label, formatted_num)}\n{END_MARK}"
    updated = BLOCK_RE.sub(replacement, text, count=1)
    if updated != text:
        path.write_text(updated, encoding="utf-8", newline="\n")
        return True
    return False


def main():
    force = "--force" in sys.argv
    prev = json.loads(DATA_FILE.read_text(encoding="utf-8")) if DATA_FILE.exists() else {}

    ts_pkgs, ts_total = count_store(THUNDERSTORE_URL)
    if ts_pkgs < 10:
        sys.exit(f"ERROR: Thunderstore returned only {ts_pkgs} packages; aborting")

    try:
        hx_pkgs, hx_total = count_store(HEXIUM_URL)
        if hx_pkgs == 0:
            raise RuntimeError("Hexium returned 0 packages")
    except Exception as exc:
        hx_total = prev.get("hexium", 0)
        print(f"warning: Hexium fetch failed ({exc}); keeping previous value {hx_total}", flush=True)

    try:
        gh_total = count_github()
    except Exception as exc:
        gh_total = prev.get("github", 0)
        print(f"warning: GitHub Releases fetch failed ({exc}); keeping previous value {gh_total}", flush=True)

    total = ts_total + hx_total + gh_total
    prev_total = prev.get("total", 0)
    if not force and prev_total and total < prev_total:
        sys.exit(f"ERROR: total dropped ({prev_total} -> {total}); aborting (use --force to override)")

    payload = {
        "total": total,
        "thunderstore": ts_total,
        "hexium": hx_total,
        "github": gh_total,
        "updated_utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    }
    DATA_FILE.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8", newline="\n")

    changed = []
    for rel, label, formatted in (
        ("README.md", "Total Downloads", fmt_en(total)),
        ("README.pt-BR.md", "Total de Downloads", fmt_pt(total)),
        ("docs/PACKS.md", "Total Downloads", fmt_en(total)),
    ):
        if update_markdown(ROOT / rel, label, formatted):
            changed.append(rel)

    print(
        f"OK: total={total} (thunderstore={ts_total}, hexium={hx_total}, github={gh_total}) | updated={changed}",
        flush=True,
    )


if __name__ == "__main__":
    main()
