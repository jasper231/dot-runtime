#!/bin/sh
# Explicit read-only baseline selection. Python is used here only to construct an isolated test fixture.
set -eu
[ "$#" -eq 1 ] || { echo "Usage: $0 AUTHORIZED_V1_FOLDER" >&2; exit 2; }
v1="$1"
cd "$(dirname "$0")/.."
pkg="$PWD/dist/Dot Runtime.app/Contents/MacOS"
test -x "$pkg/dot-runtime-report"
cmp assets/v1.html "$v1/index.html"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/dr-interop.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
cp "$v1/report.py" "$tmp/"
cat > "$tmp/input.json" <<'JSON'
{"schema":"dot-runtime-status-v1","project":"Synthetic isolated compatibility fixture","taskState":"running","mainEnvironment":"local","realApiCalls":null,"maxConcurrentAgents":2,"agents":[{"name":"Fixture agent","state":"running"}],"findings":["本地测试"],"findingsEn":["Local test"]}
JSON
(cd "$tmp" && python3 report.py publish < input.json)
"$pkg/dot-runtime-report" publish --status-file "$tmp/rust-status.json" < "$tmp/input.json"
python3 - "$tmp/status.json" "$tmp/rust-status.json" <<'PY'
import json, sys
from pathlib import Path
def read(path):
    data=json.loads(Path(path).read_bytes())
    assert data.pop('time') == data.pop('dotHeartbeatAt')
    return data
assert read(sys.argv[1]) == read(sys.argv[2]), 'V1 normalized snapshots differ'
print("Legacy Python and native Rust reporters produce equal normalized V1 snapshots.")
PY
