#!/usr/bin/env python3
"""Checks that the Rust tests of a crate carry the names of the Swift tests of its target.

Each Swift test file `…/FooBarTests.swift` maps to `<crate>/tests/foo_bar_tests.rs`; every
`@Test … func name(` and XCTest `func testName(` of the Swift file must be a `fn name(` there.

    python3 Packages/CoreRust/test-names.py Packages/AppCore/Tests/CoreAccountingTests \
        Packages/CoreRust/crates/core-accounting/tests

Prints the missing names by file and a total; exits 1 when any is missing.
"""
import os
import re
import sys

FUNC = re.compile(r"\bfunc\s+(\w+)\s*\(")
XCTEST = re.compile(r"^\s*func\s+(test\w+)\s*\(", re.M)
RUST_FN = re.compile(r"\bfn\s+(\w+)\s*\(")


def snake(name: str) -> str:
    return re.sub(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", "_", name).lower()


def swift_names(text: str) -> list:
    names = []
    for match in re.finditer(r"@Test\b", text):
        found = FUNC.search(text, match.end())
        if found:
            names.append(found.group(1))
    names += XCTEST.findall(text)
    return names


def main() -> int:
    swift_dir, rust_dir = sys.argv[1], sys.argv[2]
    total = missing_total = 0
    for root, _, files in os.walk(swift_dir):
        for name in sorted(files):
            if not name.endswith(".swift"):
                continue
            text = open(os.path.join(root, name), encoding="utf-8").read()
            names = swift_names(text)
            if not names:
                continue
            total += len(names)
            rust_path = os.path.join(rust_dir, snake(name[: -len(".swift")]) + ".rs")
            have = set(RUST_FN.findall(open(rust_path, encoding="utf-8").read())) if os.path.exists(rust_path) else set()
            missing = [n for n in names if n not in have]
            missing_total += len(missing)
            if missing:
                where = os.path.relpath(os.path.join(root, name), swift_dir)
                state = "no file" if not have else f"{len(missing)} of {len(names)}"
                print(f"{where} → {os.path.basename(rust_path)}: {state} missing")
                if have:
                    for n in missing:
                        print(f"    {n}")
    print(f"Swift tests: {total}; carried over: {total - missing_total}; missing: {missing_total}")
    return 1 if missing_total else 0


if __name__ == "__main__":
    sys.exit(main())
