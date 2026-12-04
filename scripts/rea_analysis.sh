#!/bin/bash
# REA-driven rizin analysis of the Windows 3.11 NE binaries.
# Writes normalized text outputs into research/re_out/ for the final package.
set -u
. /home/z/my-project/scripts/env.sh

BIN=/home/z/my-project/research/bin
OUT=/home/z/my-project/research/re_out
mkdir -p "$OUT"

rea_rz() { # $1=artifact $2=rizin command $3=outfile
  timeout 300 bunx rea-agents@latest execute-rizin-command "$1" "$2" --max-output-bytes 44000000 --json \
    > /tmp/rea_tmp.json 2>/tmp/rea_tmp.err
  python3 - "$3" <<'PY'
import json, sys
out_path = sys.argv[1]
raw = open('/tmp/rea_tmp.json', 'r', errors='replace').read()
lines = raw.split('\n')
obj = None
for idx, line in enumerate(lines):
    if line.startswith('{'):
        try:
            obj = json.loads('\n'.join(lines[idx:]))
            break
        except json.JSONDecodeError:
            continue
if obj is None:
    with open(out_path, 'w') as f:
        f.write("; FAILED to parse REA envelope\n")
        f.write(raw[:2000])
    sys.exit(0)
nr = obj.get('normalized_result') or {}
stdout = nr.get('stdout') or ''
stderr = nr.get('stderr') or ''
with open(out_path, 'w', errors='replace') as f:
    f.write(stdout)
    if stderr:
        f.write("\n; ---- stderr ----\n" + stderr)
    if nr.get('output_truncated'):
        f.write("\n; OUTPUT TRUNCATED\n")
PY
  echo "done: $3"
}

for T in PROGMAN.EXE WINFILE.EXE KRNL386.EXE USER.EXE GDI.EXE CLOCK.EXE CALC.EXE NOTEPAD.EXE MORICONS.DLL MMSYSTEM.DLL SND.CPL; do
  F="$BIN/$T"
  [ -f "$F" ] || continue
  B="${T%.*}"
  echo "== $T =="
  rea_rz "$F" "iI" "$OUT/$B.info.txt"
  rea_rz "$F" "iS" "$OUT/$B.segments.txt"
  rea_rz "$F" "iE" "$OUT/$B.exports.txt"
  rea_rz "$F" "ii" "$OUT/$B.imports.txt"
  rea_rz "$F" "iz~?" "$OUT/$B.strings.count.txt"
done

# strings (moderate budget) for the three core UI binaries
for T in PROGMAN.EXE WINFILE.EXE; do
  B="${T%.*}"
  rea_rz "$BIN/$T" "iz" "$OUT/$B.strings.txt"
done

# KRNL386 exports are the kernel API surface: keep full list
rea_rz "$BIN/KRNL386.EXE" "iE" "$OUT/KRNL386.exports.txt"

# entry-point disassembly for PROGMAN and WINFILE
rea_rz "$BIN/PROGMAN.EXE" "pd 60 @ entry0" "$OUT/PROGMAN.entry.asm"
rea_rz "$BIN/WINFILE.EXE" "pd 60 @ entry0" "$OUT/WINFILE.entry.asm"

# code-segment size summary, then full code disassembly for PROGMAN (capped)
rea_rz "$BIN/PROGMAN.EXE" "iS" "$OUT/PROGMAN.segments2.txt"
rea_rz "$BIN/PROGMAN.EXE" "pD 0x4000 @ 0x00000080" "$OUT/PROGMAN.code.asm"

echo "ALL DONE"
