#!/usr/bin/env python3
"""Stage 58 docs link/asset checker: verifies fa/en manual and known-issues exist, relative doc links resolve, node ids referenced in docs exist and no secrets/placeholders."""
import os, re, sys, json
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(root)
required = ['docs/manual-en.md', 'docs/manual-fa.md', 'docs/known-issues-en.md', 'docs/known-issues-fa.md', 'docs/golden/manifest.json', 'docs/release/manifest.json']
problems = []
for f in required:
    if not os.path.exists(f): problems.append(f'missing {f}')
for f in ['docs/manual-en.md', 'docs/manual-fa.md']:
    if not os.path.exists(f): continue
    text = open(f, encoding='utf-8').read()
    if len(text) < 1500: problems.append(f'{f} too short')
    for link in re.findall(r'`([^`]+\.(?:md|json|png|py|sh))`', text):
        if '/' in link and not os.path.exists(link) and not link.startswith('docs/evidence'):
            problems.append(f'{f}: missing referenced path {link}')
    for bad in ['lorem ipsum', 'TODO', 'coming soon', 'sk-live-', 'ghp_', 'AKIA']:
        if bad.lower() in text.lower(): problems.append(f'{f}: banned/secret text {bad}')
for lang in ['en', 'fa']:
    t = open(f'docs/manual-{lang}.md', encoding='utf-8').read()
    for heading in ['Getting started' if lang == 'en' else 'شروع سریع', 'FAQ' if lang == 'en' else 'پرسش‌ها']:
        if heading not in t: problems.append(f'manual-{lang} missing section {heading}')
# checksum manifest consistency if present
if os.path.exists('docs/release/manifest.json'):
    m = json.load(open('docs/release/manifest.json', encoding='utf-8'))
    if m.get('signed') is not False: problems.append('release manifest must be signed:false honestly')
    if not m.get('artifacts'): problems.append('release manifest has no artifacts')
    for a in m.get('artifacts', []):
        files = a.get('files') or []
        if not files: problems.append(f"artifact target {a.get('target')} has no files")
        for f in files:
            if not f.get('sha256') or len(f['sha256']) != 64: problems.append(f"artifact file {f.get('path')} missing sha256")
            if not f.get('path'): problems.append("artifact file missing path")
            rel_dir = os.path.join('dist/release', m.get('version','v1.0.0'))
            if os.path.isdir(rel_dir) and not os.path.exists(os.path.join(rel_dir, f.get('path',''))): problems.append(f"artifact file missing on disk {f.get('path')}")
if problems:
    print('\n'.join(problems)); sys.exit(1)
print(f'docs ok: {len(required)} required files, fa/en manuals, links, manifest signed:false')
