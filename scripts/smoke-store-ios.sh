#!/bin/bash
# Fresh-install AppStore launch smoke test. Only the clone is erased or deleted.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${DERIVED:?run make smoke-store-ios}" "${LOGS:?run make smoke-store-ios}"
mkdir -p "${LOGS}"
clone=""
bundle=io.github.EvgenyBaulin.ohmymoney
cleanup() {
  if [ -n "${clone}" ]; then
    xcrun simctl uninstall "${clone}" "${bundle}" >/dev/null 2>&1 || true
    xcrun simctl shutdown "${clone}" >/dev/null 2>&1 || true
    xcrun simctl delete "${clone}" || return 1
    clone=""
  fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'echo "smoke-store-ios: failed at line ${LINENO}" >&2' ERR
source_name="${IOS_SIM:-$(scripts/ios-sim.sh)}"
if [ "${IPAD:-0}" = 1 ]; then source_name="${IPAD_SIM:-iPad}"; fi
xcrun simctl list devices available --json > "${LOGS}/smoke-devices.json"
source_id="$(python3 - "${LOGS}/smoke-devices.json" "${source_name}" <<'PY'
import json, sys
items = [d for ds in json.load(open(sys.argv[1]))['devices'].values() for d in ds]
name = sys.argv[2]
matches = [d for d in items if d['udid'] == name or d['name'] == name]
if not matches and name == 'iPad':
    matches = [d for d in items if d['name'].startswith('iPad')]
if not matches:
    sys.exit('smoke-store-ios: no available simulator matching ' + name)
print(matches[0]['udid'])
PY
)"
clone="$(xcrun simctl clone "${source_id}" "OhMyMoney smoke $$")"
xcrun simctl erase "${clone}"
xcrun simctl boot "${clone}"
xcrun simctl bootstatus "${clone}" -b
/usr/bin/perl -e 'alarm shift; exec @ARGV' 1800 xcodebuild -project OhMyMoney.xcodeproj -scheme OhMyMoney-iOS -toolchain com.apple.dt.toolchain.XcodeDefault \
  -configuration AppStore -destination "platform=iOS Simulator,id=${clone}" \
  -derivedDataPath "${DERIVED}" -clonedSourcePackagesDirPath "${SPM_PKGS:?}" \
  -skipPackageUpdates -disableAutomaticPackageResolution CODE_SIGNING_ALLOWED=NO ARCHS=arm64 build \
  2>&1 | tee "${LOGS}/smoke-store-ios.log"
app="${DERIVED}/Build/Products/AppStore-iphonesimulator/OhMyMoney.app"
[ -d "${app}" ] || { echo "smoke-store-ios: missing ${app}" >&2; exit 1; }
xcrun simctl install "${clone}" "${app}"
for launch in 1 2; do
  start="$(python3 -c 'import time; print(time.time())')"
  output="$(xcrun simctl launch "${clone}" "${bundle}")"
  pid="${output##*: }"
  case "${pid}" in ''|*[!0-9]*) echo "smoke-store-ios: missing launch PID: ${output}" >&2; exit 1;; esac
  sleep 15
  # Simulator processes have host PIDs. Never address a process by app name.
  alive=1
  kill -0 "${pid}" 2>/dev/null || alive=0
  python3 - "${start}" <<'PY'
import pathlib, sys
root = pathlib.Path.home() / 'Library/Logs/DiagnosticReports'
for p in root.rglob('*'):
    if p.is_file() and p.stat().st_mtime >= float(sys.argv[1]) and p.suffix in ('.ips', '.crash'):
        text = p.read_text(errors='replace')
        if 'OhMyMoney' in p.name and ('Simulator' in text or 'simulator' in text):
            sys.exit('smoke-store-ios: new OhMyMoney simulator crash report: ' + str(p))
PY
  [ "${alive}" = 1 ] || { echo "smoke-store-ios: app exited after launch ${launch} (PID ${pid})" >&2; exit 1; }
  echo "smoke-store-ios: launch ${launch} survived"
  if [ "${launch}" = 1 ]; then xcrun simctl terminate "${clone}" "${bundle}"; fi
done
cleanup
echo 'smoke-store-ios: passed'
