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
Open31 v1.1.0 — the session-owning shell with the notification center.

**open31 owns its session.** When no window manager is running yet
(display manager, startx), open31 **starts marco itself** and stops it
again on log off. Started inside an existing desktop (GNOME, KDE, XFCE,
MATE, Wayland...) it refuses with a classic Session Error dialog — two
desktops never fight over one screen.

**Open31 is the notification server of its session** (zbus,
org.freedesktop.Notifications): every notification — notify-send, GNOME
apps, anything speaking the spec — lands in the **Notifications group**
of the Program Manager, pops up as a **Win 3.1-style toast bottom-right**,
plays RINGIN and **is read aloud by Orca**. The system tray has a
notification indicator with the unread count; right-click it for **Open
Notifications**, **Do Not Disturb** and **Clear All Notifications**.
Critical (urgency-2) notifications bypass Do Not Disturb.

Everything from v1.0.0 stays: separate binaries per program, marco as
the window manager, Ctrl+Tab / Page Up / Page Down as the only group
switch keys, plain Tab locked inside the current group, default
accessibility labels only, LINUX-prefixed groups from the .desktop scan,
Run with NVIDIA GPU (PRIME render offload) wherever nvidia-smi is
present.

Install: unzip the bundle, `./install.sh` (root → /opt/open31, no root →
~/.local), then log out and pick 'Open31' in your display manager —
marco must be installed (`apt install marco`), open31 starts it itself.
Enjoy 1992!
"""


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag", default="v1.1.0")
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
