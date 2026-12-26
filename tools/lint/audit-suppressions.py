#!/usr/bin/env python3
"""Adversarial file suppression sweep. Uses the same environment as oracle.sh."""
import argparse
from pathlib import Path
import json
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET
from collections import Counter

HERE = Path(__file__).resolve().parent
FIXTURES = HERE.parents[1] / 'tests/fixtures/lint'


def cases():
    # For each issue choose the smallest Kotlin source with a recorded positive.
    chosen = {}
    for report in sorted(FIXTURES.glob('*/**/expected.xml')):
        if 'gap-' in str(report):
            continue
        for issue in ET.parse(report).findall('issue'):
            rule = issue.get('id')
            location = issue.find('location')
            if location is None or rule in ('LintError', 'LintBaseline', 'LintBaselineFixed'):
                continue
            path = report.parent / location.get('file', '')
            if path.suffix != '.kt' or not path.is_file():
                continue
            if rule not in chosen or path.stat().st_size < chosen[rule].stat().st_size:
                chosen[rule] = path
    return chosen


def generate(root):
    (root / 'src').mkdir()
    (root / 'AndroidManifest.xml').write_text(
        '<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="test.pkg">'
        '<uses-sdk android:minSdkVersion="21" android:targetSdkVersion="35"/></manifest>')
    probes = {}
    for i, (rule, path) in enumerate(sorted(cases().items())):
        source = path.read_text(encoding='utf-8-sig')
        for variant in ('control', 'suppress'):
            # Give unrelated samples their own package. Both tools see the same
            # mutations. Count only issues that fire in the unsuppressed control.
            namespace = f'probe.p{i}.{variant}'
            body = re.sub(r'(?m)^package [^;\n]+', f'package {namespace}', source, count=1)
            if variant == 'suppress':
                body = f'@file:Suppress("{rule}")\n' + body
            name = f'src/{variant}{i}.kt'
            (root / name).write_text(body)
            probes[name] = (rule, variant)
    return probes


def audit(binary, root, cp):
    probes = generate(root)
    ids = ','.join(sorted({rule for rule, _ in probes.values()}))
    subprocess.run([HERE / 'oracle.sh', root, ids, cp], check=True)
    upstream = Counter()
    for issue in ET.parse(root / 'expected.xml').findall('issue'):
        loc = issue.find('location')
        if loc is None:
            continue
        key = probes.get(loc.get('file'))
        if key and issue.get('id') == key[0]:
            upstream[key] += 1
    checks = [binary, 'check', root, '--root', root, '--only', ids, '--format', 'json', '--exit-zero']
    findings = json.loads(subprocess.check_output(checks))
    observed = Counter()
    for finding in findings:
        key = probes.get(finding['file'])
        if key and finding['rule'] == key[0]:
            observed[key] += 1
    common = sorted(rule for (rule, kind) in upstream if kind == 'control' and observed[rule, kind])
    if not common:
        raise ValueError("no positive controls matched")
    print(f"{len(common)} issues with positive controls in both tools out of {len(probes)//2} sampled")
    print(', '.join(common))
    differences = [rule for rule in common if upstream[rule, 'suppress'] != observed[rule, 'suppress']]
    for rule in differences:
        print(f"{rule}: lint {upstream[rule, 'suppress']}, greenlight {observed[rule, 'suppress']}")
    # Preserve historical misses explicitly. New discrepancies, over-reports
    # and lost positive controls all need a new look at the upstream report.
    known_misses = {"BadHostnameVerifier": 5, "EnsureInitializerMetadata": 3,
                    "EnsureInitializerNoArgConstr": 2, "ParcelCreator": 1,
                    "RecyclerView": 6, "TrustAllX509TrustManager": 2}
    actual = {rule: upstream[rule, 'suppress'] for rule in differences}
    if (len(common) < 132 or actual != known_misses or
            any(observed[rule, 'suppress'] for rule in differences)):
        raise SystemExit("suppression sweep differs from the recorded lint 9.6 audit")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bin', type=Path, default=Path('target/release/greenlight'))
    parser.add_argument('--classpath', type=Path, default=Path('target/ci-libs/lint-classpath.txt'))
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        audit(args.bin.resolve(strict=True), Path(folder), args.classpath.resolve(strict=True))
