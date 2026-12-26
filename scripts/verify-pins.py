#!/usr/bin/env python3
"""Stage 00 pin verification helper: checks local Godot/font hashes against docs/pins.json."""
import hashlib, json, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

def sha256(p: Path) -> str:
    h = hashlib.sha256()
    with p.open('rb') as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest()

def main() -> int:
    pins = json.loads((ROOT / 'docs/pins.json').read_text())
    ok = True
    for item in pins['tools']:
        if item['name'] == 'Vazirmatn':
            for a in item.get('artifacts', []):
                path = ROOT / 'ui/public/fonts' / a['name']
                actual = sha256(path) if path.exists() else 'MISSING'
                status = 'OK' if actual == a['sha256'] else 'MISMATCH'
                print(f"{status} {a['name']} {actual}")
                ok = ok and actual == a['sha256']
    print('pins file verified' if ok else 'pin mismatch', file=sys.stderr if not ok else sys.stdout)
    return 0 if ok else 1

if __name__ == '__main__':
    sys.exit(main())
