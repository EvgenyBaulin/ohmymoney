#!/bin/bash
# Coverage is informational; failed tests or missing reports are errors.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${DERIVED:?run make coverage}" "${SPM_SCRATCH:?}" "${LOGS:?}" "${SPM_PKGS:?}"
mkdir -p "${LOGS}"
case "${COVERAGE_ONLY:-all}" in all) parts='core db mac ios';; core|db|mac|ios) parts="${COVERAGE_ONLY}";; *) echo 'coverage: COVERAGE_ONLY must be core|db|mac|ios' >&2; exit 2;; esac
report="${LOGS}/coverage-$(date +%Y%m%d-%H%M%S)-$$.tsv"
printf 'target\tlines covered\t%%\n' > "${report}"
trap 'echo "coverage: failed at line ${LINENO}; see ${LOGS}" >&2' ERR
swift=(xcrun --toolchain default swift)
for part in ${parts}; do
  case "${part}" in
    core|db)
      package=AppCore
      [ "${part}" = core ] || package=AppDatabase
      scratch="${SPM_SCRATCH}/coverage-${part}"
      if [ "${part}" = db ] && [ ! -f "${scratch}/workspace-state.json" ]; then
        seed="${SPM_SOURCES:?}/appdatabase"
        [ -f "${seed}/workspace-state.json" ] || { echo 'coverage: local GRDB cache missing; run make packages'; exit 1; }
        mkdir -p "${scratch}"
        cp -c -R "${seed}/repositories" "${seed}/checkouts" "${seed}/workspace-state.json" "${scratch}/"
      fi
      /usr/bin/perl -e 'alarm shift; exec @ARGV' 3600 "${swift[@]}" test --package-path "Packages/${package}" --scratch-path "${scratch}" \
        --disable-automatic-resolution --enable-code-coverage 2>&1 | tee "${LOGS}/coverage-${part}.log"
      bin="$("${swift[@]}" build --package-path "Packages/${package}" --scratch-path "${scratch}" --disable-automatic-resolution --show-bin-path)"
      # The test bundles' names depend on the build system SwiftPM uses (one per package or one per
      # test target): every bundle found under the products is read.
      objects=()
      while IFS= read -r bundle; do
        name="$(basename "${bundle}" .xctest)"
        [ -f "${bundle}/Contents/MacOS/${name}" ] && objects+=(-object "${bundle}/Contents/MacOS/${name}")
      done < <(find "${bin}" -maxdepth 2 -name '*.xctest' -type d | sort)
      [ "${#objects[@]}" -gt 0 ] || { echo "coverage: no test bundle under ${bin}"; exit 1; }
      profile="$(find "${bin}" "${scratch}" -name 'default.profdata' -path '*codecov*' 2>/dev/null | head -1)"
      [ -n "${profile}" ] || { echo "coverage: no profile data under ${scratch}"; exit 1; }
      xcrun llvm-cov report "${objects[@]:1}" -instr-profile="${profile}" > "${LOGS}/coverage-${part}-llvm.txt"
      xcrun llvm-cov export "${objects[@]:1}" -instr-profile="${profile}" > "${LOGS}/coverage-${part}.json"
      ;;
    mac|ios)
      scheme=OhMyMoney; target=OhMyMoneyTests; dest='platform=macOS,arch=arm64'
      sign=(CODE_SIGN_IDENTITY="${SIGN_IDENTITY:--}" CODE_SIGN_STYLE=Manual DEVELOPMENT_TEAM=)
      if [ "${part}" = ios ]; then
        scheme=OhMyMoney-iOS; target=OhMyMoneyTests-iOS
        dest="platform=iOS Simulator,name=${IOS_SIM:-$(scripts/ios-sim.sh)}"
        sign=(CODE_SIGNING_ALLOWED=NO)
      fi
      result="${DERIVED}/coverage-${part}-$$.xcresult"
      /usr/bin/perl -e 'alarm shift; exec @ARGV' 7200 xcodebuild -project OhMyMoney.xcodeproj -scheme "${scheme}" -toolchain com.apple.dt.toolchain.XcodeDefault \
        -configuration Debug -destination "${dest}" -derivedDataPath "${DERIVED}/${part}" \
        -clonedSourcePackagesDirPath "${SPM_PKGS}" -skipPackageUpdates -disableAutomaticPackageResolution \
        "${sign[@]}" -only-testing:"${target}" -enableCodeCoverage YES -resultBundlePath "${result}" \
        -test-timeouts-enabled YES -default-test-execution-time-allowance 60 -maximum-test-execution-time-allowance 120 test \
        2>&1 | tee "${LOGS}/coverage-${part}.log"
      ! grep -q 'Executed 0 tests' "${LOGS}/coverage-${part}.log" || { echo 'coverage: no tests ran'; exit 1; }
      xcrun xccov view --report --json "${result}" > "${LOGS}/coverage-${part}.json"
      ;;
  esac
  python3 scripts/coverage-report.py "${part}" "${LOGS}/coverage-${part}.json" "${report}"
done
python3 - "${report}" <<'PY'
import sys
print(open(sys.argv[1]).read().replace('\t', ' | '), end='')
print('coverage: TSV: ' + sys.argv[1])
PY
