#!/usr/bin/env python3
"""make_release.py — create the Open31 GitHub release with PyGithub.

Project-owner requirement: releases are managed from Python. The script

  1. optionally PURGES every existing release + tag (fresh-start mode,
     --purge) — used for the v1.0.0 from-scratch rewrite whose git
     history was wiped;
  2. creates a new release for the given tag with release notes;
  3. uploads the AppImage and the offline bundle zip.

Usage:
    export GITHUB_TOKEN=ghp_...
    python3 scripts/make_release.py --purge --tag v1.0.0

Requires: pip install PyGithub
"""

import argparse
import os
import sys
from pathlib import Path

try:
    from github import Github, GithubException
except ImportError:
    sys.exit("PyGithub is missing: pip install PyGithub")

REPO = "ebram212131/open3"

RELEASE_NOTES = """\
Open31 v1.0.0 — the complete from-scratch rewrite.

**Every built-in program is its own binary** (like the retail Win 3.1 EXEs):
Program Manager, File Manager, Notepad, Cardfile, Control Panel, Calculator,
Clock, Write, MS-DOS Prompt — each opens a real separate window.

**marco (MATE) is the window manager** — the built-in WM is deleted; open31
only checks and warns when none is running.

**The keyboard model** (screen-reader driven):
- Ctrl+Tab / Ctrl+Shift+Tab and Page Down / Page Up switch between the
  Program Manager groups — only there;
- plain Tab cycles within the current group and never escapes it;
- Ctrl+Esc opens the Windows 3.1 Task List;
- Ctrl cuts speech, Win+Alt+S toggles Orca, Win+Space cycles layouts.

**The system tray is its own group** inside Program Manager (network
status, keyboard layout, clock). **Accessibility labels: default only** —
Orca is never confused. **LINUX-prefixed groups** are built from the
Categories field of every installed .desktop launcher. **Run with NVIDIA
GPU** appears wherever nvidia-smi is present.

Install: unzip the bundle, `./install.sh` (root → /opt/open31, no root →
~/.local). Start marco before open31. Enjoy 1992!
"""


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag", default="v1.0.0")
    ap.add_argument("--repo", default=REPO)
    ap.add_argument("--purge", action="store_true",
                    help="delete every existing release and tag first")
    ap.add_argument("--assets", nargs="*",
                    default=["download/Open31-{tag}-x86_64.AppImage",
                             "download/Open31-{tag}-bundle-x86_64.zip"])
    args = ap.parse_args()

    token = os.environ.get("GITHUB_TOKEN")
    if not token:
        sys.exit("GITHUB_TOKEN is not set")

    gh = Github(token)
    repo = gh.get_repo(args.repo)

    # ---- 1. purge (optional) ------------------------------------------------
    if args.purge:
        n = 0
        for rel in repo.get_releases():
            print(f"purge: deleting release {rel.tag_name}")
            rel.delete_release()
            n += 1
        for tag in [t.name for t in repo.get_tags()]:
            print(f"purge: deleting tag {tag}")
            ref = repo.get_git_ref(f"tags/{tag}")
            ref.delete()
        print(f"purge: {n} release(s) removed")

    # ---- 2. make sure the tag exists (lightweight, at current main) --------
    tags = [t.name for t in repo.get_tags()]
    if args.tag not in tags:
        print(f"creating tag {args.tag} at main")
        main_ref = repo.get_git_ref("heads/main")
        tag_obj = repo.create_git_tag(
            tag=args.tag,
            message=f"Open31 {args.tag}",
            object=main_ref.object.sha,
            type="commit",
        )
        repo.create_git_ref(f"refs/tags/{args.tag}", tag_obj.sha)

    # ---- 3. create the release ---------------------------------------------
    print(f"creating release {args.tag}")
    try:
        release = repo.create_git_release(
            tag=args.tag,
            name=f"Open31 {args.tag}",
            message=RELEASE_NOTES,
            draft=False,
            prerelease=False,
        )
    except GithubException as e:
        sys.exit(f"cannot create release: {e}")

    # ---- 4. upload assets ---------------------------------------------------
    root = Path(__file__).resolve().parent.parent
    for pattern in args.assets:
        path = root / pattern.format(tag=args.tag)
        if not path.is_file():
            print(f"WARNING: asset not found: {path}")
            continue
        print(f"uploading {path.name} ({path.stat().st_size / 1e6:.1f} MB)")
        release.upload_asset(str(path))
    print("done:", release.html_url)


if __name__ == "__main__":
    main()
