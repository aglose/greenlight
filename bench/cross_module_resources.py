#!/usr/bin/env python3
"""A synthetic multi-module Android build for timing the cross-module resource lookups of
SpUsage, NegativeMargin and AppLinkUrlError (`src/rules/lint/resource_scope.rs`), with a
`.greenlight/model` that lists the project modules on each module's compile classpath.

    python3 bench/cross_module_resources.py OUT [--modules 400] [--deps 100] [--no-model]
        [--local-uses] [--greenlight target/release/greenlight]

Deterministic: the same arguments write the same files. Each module has 200 dimensions and 200
strings, 4 layouts with 100 margins and 100 text sizes given as `@dimen/x` each (its own, a
dependency's, another module's, one nobody defines, one many modules define), 5 `resValue`
dimensions, and a manifest; the first 200 manifests hold a `${applicationId}` placeholder, and 39
an App Links host `@string/app_host` (and an intent filter whose host, `@string/upper_host`, is
`Example.com`, which lint reports). Every tenth module also defines some dimensions in
`src/debug/res`. With `--local-uses`, every `@dimen/x` names one of the module's own or one nobody
defines, so that what is found does not depend on looking across modules. With `--greenlight`, the model's staleness key is that binary's
(`greenlight model --print-key`), so the model is read; without, it is `-` (out of date).
"""

import argparse
import os
import shutil
import subprocess
import sys


def write(root, rel, text):
    path = os.path.join(root, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def name(i):
    return "m%03d" % i


def dimen_value(k):
    # dp (SpUsage), sp, negative dp (NegativeMargin and SpUsage), dip.
    return ["%ddp" % k, "%dsp" % k, "-%ddp" % k, "%ddip" % k][k % 4]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out")
    ap.add_argument("--modules", type=int, default=400)
    ap.add_argument("--deps", type=int, default=100, help="project modules on each module's compile classpath")
    ap.add_argument("--no-model", action="store_true")
    ap.add_argument("--local-uses", action="store_true", help="name only the module's own dimensions, or undefined ones")
    ap.add_argument("--greenlight", help="binary whose `model --print-key` gives the model's key")
    a = ap.parse_args()
    n, k_deps = a.modules, min(a.deps, a.modules - 1)
    out = a.out
    if os.path.exists(out):
        shutil.rmtree(out)
    os.makedirs(out)

    def deps(i):
        return [(i + 1 + j) % n for j in range(k_deps)]

    write(out, "settings.gradle.kts", 'rootProject.name = "xmod"\ninclude(%s)\n' % ", ".join('":%s"' % name(i) for i in range(n)))
    write(out, "build.gradle.kts", 'plugins {\n    id("com.android.application") version "9.3.2" apply false\n    id("com.android.library") version "9.3.2" apply false\n}\n')
    write(out, "gradle.properties", "android.useAndroidX=true\n")

    model = ["greenlight-model\t2", "key\t-", "module\t:\t."]
    for i in range(n):
        m = name(i)
        plugin = "com.android.application" if i == 0 else "com.android.library"
        lines = ['plugins { id("%s") }' % plugin, 'android { namespace = "com.ex.%s"; compileSdk = 35; defaultConfig { minSdk = 26 } }' % m, "dependencies {"]
        for j, d in enumerate(deps(i)):
            config = "api" if j % 4 == 0 else "implementation"
            lines.append('    %s(project(":%s"))' % (config, name(d)))
        lines.append("}")
        write(out, "%s/build.gradle.kts" % m, "\n".join(lines) + "\n")

        # Values.
        dimens = ['<?xml version="1.0" encoding="utf-8"?>', "<resources>"]
        for k in range(200):
            dimens.append('    <dimen name="d%d_%d">%s</dimen>' % (i, k, dimen_value(k)))
        if i % 5 == 0:
            for k in range(20):
                dimens.append('    <dimen name="s_%d">%s</dimen>' % (k, dimen_value(k)))
        dimens.append("</resources>")
        write(out, "%s/src/main/res/values/dimens.xml" % m, "\n".join(dimens) + "\n")
        strings = ['<?xml version="1.0" encoding="utf-8"?>', "<resources>"]
        for k in range(200):
            strings.append('    <string name="str%d_%d">Text %d %d</string>' % (i, k, i, k))
        if i % 10 == 0:
            strings.append('    <string name="app_host">example.com</string>')
            strings.append('    <string name="upper_host">Example.com</string>')
        strings.append("</resources>")
        write(out, "%s/src/main/res/values/strings.xml" % m, "\n".join(strings) + "\n")
        if i % 10 == 3:
            debug = ['<?xml version="1.0" encoding="utf-8"?>', "<resources>"]
            for k in range(10):
                debug.append('    <dimen name="d%d_%d">%s</dimen>' % (i, k, dimen_value(k + 1)))
            debug.append('    <dimen name="s_1">3dp</dimen>')
            debug.append("</resources>")
            write(out, "%s/src/debug/res/values/dimens.xml" % m, "\n".join(debug) + "\n")

        # Layouts.
        ds = deps(i)
        for layout in range(4):
            body = ['<?xml version="1.0" encoding="utf-8"?>', '<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"', '    android:layout_width="match_parent"', '    android:layout_height="match_parent">']
            for u in range(100):
                k = (u * 7 + layout) % 200
                cat = (u + layout) % 5
                if a.local_uses:
                    cat = 0 if cat in (0, 1, 4) else 2
                if cat == 0:
                    ref = "d%d_%d" % (i, k)
                elif cat == 1:
                    ref = "d%d_%d" % (ds[(u + layout) % len(ds)] if ds else i, k)
                elif cat == 2:
                    ref = "none_%d" % u
                elif cat == 3:
                    ref = "d%d_%d" % ((i + n // 2) % n, k)
                else:
                    ref = "s_%d" % (k % 20)
                body.append('    <TextView android:layout_width="wrap_content" android:layout_height="wrap_content"')
                body.append('        android:layout_marginTop="@dimen/%s" android:textSize="@dimen/%s" />' % (ref, ref))
            body.append("</LinearLayout>")
            write(out, "%s/src/main/res/layout/layout_%d.xml" % (m, layout), "\n".join(body) + "\n")

        # Manifest.
        manifest = ['<manifest xmlns:android="http://schemas.android.com/apk/res/android">']
        if i < 200:
            manifest.append('    <permission android:name="${applicationId}.permission.P%d" />' % i)
        if i % 10 == 5:
            manifest += [
                "    <application>",
                '        <activity android:name=".Main" android:exported="true">',
                '            <intent-filter android:autoVerify="true">',
                '                <action android:name="android.intent.action.VIEW" />',
                '                <category android:name="android.intent.category.DEFAULT" />',
                '                <category android:name="android.intent.category.BROWSABLE" />',
                '                <data android:scheme="https" />',
                '                <data android:host="@string/app_host" />',
                "            </intent-filter>",
                "            <intent-filter>",
                '                <action android:name="android.intent.action.VIEW" />',
                '                <category android:name="android.intent.category.BROWSABLE" />',
                '                <data android:scheme="https" />',
                '                <data android:host="@string/upper_host" />',
                "            </intent-filter>",
                "        </activity>",
                "    </application>",
            ]
        manifest.append("</manifest>")
        write(out, "%s/src/main/AndroidManifest.xml" % m, "\n".join(manifest) + "\n")

        # The model's module.
        model += ["module\t:%s\t%s" % (m, m), "kind\t%s" % ("app" if i == 0 else "lib"), "agp\t9.3.2"]
        projects = " ".join(sorted(":%s" % name(d) for d in ds))
        for cp in ["debugAndroidTestCompileClasspath", "debugCompileClasspath", "debugUnitTestCompileClasspath", "releaseCompileClasspath"]:
            model.append("classpath\t%s\t" % cp)
        for cp in ["debugAndroidTestCompileClasspath", "debugCompileClasspath", "debugUnitTestCompileClasspath", "releaseCompileClasspath"]:
            model.append("classpath-projects\t%s\t%s" % (cp, projects))
        model.append("namespace\tcom.ex.%s" % m)
        for j in range(5):
            model.append("res-value\tdefaultConfig\tdimen\td%d_%d\t%s" % (i, 40 * j + 4, dimen_value(40 * j + 4)))
        for s in ["debug", "main", "release"]:
            model.append("src-dir\t%s\tres\t%s/src/%s/res" % (s, m, s))
        model.append("src-dir\tmain\tmanifest\t%s/src/main/AndroidManifest.xml" % m)

    if not a.no_model:
        if a.greenlight:
            key = subprocess.run([a.greenlight, "model", "--print-key", out], check=True, capture_output=True, text=True).stdout.strip()
            model[1] = "key\t%s" % key
        write(out, ".greenlight/model", "\n".join(model) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
