#!/usr/bin/env python3
"""Normalize LLVM and xccov line reports, excluding tests and dependencies."""
import json
from pathlib import Path
import sys

part, source, output = sys.argv[1:]
data = json.loads(Path(source).read_text())
rows = []
if part in ('core', 'db'):
    package = 'AppCore' if part == 'core' else 'AppDatabase'
    for unit in data['data']:
        for file in unit['files']:
            if f'/Packages/{package}/Sources/' in file['filename']:
                lines = file['summary']['lines']
                rows.append((file['filename'], lines['covered'], lines['count']))
    targets = [(package, rows)]
else:
    name = 'OhMyMoney' if part == 'mac' else 'OhMyMoney-iOS'
    targets = []
    for target in data['targets']:
        if target['name'] in (name, name + '.app', 'OhMyMoney.app'):
            files = [(f['path'], f['coveredLines'], f['executableLines'])
                     for f in target['files'] if f['executableLines'] > 0]
            targets.append((name, files))
if not targets or any(not files for _, files in targets):
    sys.exit('coverage: no production source coverage for ' + part)
with open(output, 'a') as out:
    for name, files in targets:
        # LLVM can describe a source in multiple objects; count it once.
        files = list({p: (p, c, n) for p, c, n in files if n > 0}.values())
        covered, total = sum(f[1] for f in files), sum(f[2] for f in files)
        if not total:
            sys.exit('coverage: no executable lines for ' + name)
        out.write(f'{name}\t{covered}/{total}\t{100 * covered / total:.2f}%\n')
        print(f'{name}: 15 least covered source files (covered/total | %)')
        for path, c, n in sorted(files, key=lambda f: (f[1] / f[2], f[0]))[:15]:
            print(f'  {path} | {c}/{n} | {100 * c / n:.2f}%')
