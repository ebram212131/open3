#!/bin/bash
# update.sh — refresh an existing Open31 install (v0.3).
#
# Copies the newest AppImage next to this script over the installed one and
# re-registers the session script + .desktop entries + icon — the same steps
# as install.sh. The AppImage embeds the FUSE 3 runtime, so no launcher and
# no extract-and-run are involved.
#
# USAGE
#   sudo ./update.sh --appimage=/path/to/new.AppImage   # system install
#   ./update.sh                                          # auto (root→system, else user)

set -eu
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# delegate to install.sh (same auto/system/user logic)
exec "$HERE/install.sh" install "$@"
