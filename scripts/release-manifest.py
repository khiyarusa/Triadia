#!/usr/bin/env python3
"""Build release checksum manifest (stage 58/59) from dist/release/v1.0.0. Never signs: signed:false honestly."""
import hashlib, json, os, sys
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(root)
ver = sys.argv[1] if len(sys.argv) > 1 else 'v1.0.0'
base = os.path.join('dist', 'release', ver)
targets = [
    ('linux', 'linux', 'slice-boundle', 'Linux x86_64 exported slice game (ELF64, unsigned)'),
    ('windows', 'windows', 'windows', 'Windows x86_64 exported slice game (PE32+, unsigned)'),
    ('android', 'android', 'android', 'Android APK test build (Debug test-signed, verified by CI apksigner)'),
    ('macos', 'macos', 'macos', 'macOS x86_64 exported slice game ZIP (codesign disabled, not notarized; not launch-tested on Linux)'),
]
arts = []
for target, folder, kind, note in targets:
    d = os.path.join(base, folder)
    if not os.path.isdir(d):
        print(f'missing {d}', file=sys.stderr); sys.exit(1)
    # package a deterministic tar-free list: include every file in folder with hash; main artifact first
    files = []
    for rootdir, _, fnames in os.walk(d):
        for f in sorted(fnames):
            p = os.path.join(rootdir, f)
            rel = os.path.relpath(p, base)
            data = open(p, 'rb').read()
            files.append({'path': rel, 'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()})
    files.sort(key=lambda x: x['path'])
    arts.append({'target': target, 'kind': kind, 'note': note, 'folder': os.path.relpath(d, base), 'files': files, 'totalBytes': sum(f['bytes'] for f in files)})
manifest = {
    'product': 'Triadia',
    'tentativeName': True,
    'version': ver,
    'signed': False,
    'signatureNoteFa': 'همهٔ خروجی‌ها صادقانه signed:false هستن؛ APK تست با امضای Debug ابزار اندروید (TEST-SIGNED) ساخته شده و امضای انتشار با گواهی امین تنظیم نشده.',
    'signatureNoteEn': 'All artefacts are honestly signed:false; the Android APK is test-signed with the Android Debug key (TEST-SIGNED) and release signing with Amin certificate is not configured.',
    'artifacts': arts,
    'checksumsFile': f'docs/release/SHA256SUMS-{ver}.txt',
    'knownIssues': ['docs/known-issues-en.md', 'docs/known-issues-fa.md'],
    'docs': ['docs/manual-en.md', 'docs/manual-fa.md'],
    'releaseNotes': 'docs/release/release-notes-fa.md',
    'releaseNotesEn': 'docs/release/release-notes-en.md',
}
os.makedirs('docs/release', exist_ok=True)
open('docs/release/manifest.json', 'w', encoding='utf-8').write(json.dumps(manifest, ensure_ascii=False, indent=2) + '\n')
lines = []
for a in arts:
    for f in a['files']:
        lines.append(f"{f['sha256']}  dist/release/{ver}/{f['path']}")
open(f'docs/release/SHA256SUMS-{ver}.txt', 'w', encoding='utf-8').write('\n'.join(lines) + '\n')
print('manifest targets', len(arts), 'files', sum(len(a['files']) for a in arts), 'bytes', sum(a['totalBytes'] for a in arts))
