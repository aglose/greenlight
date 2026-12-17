#!/usr/bin/env python3
"""Deterministic corpora for benchmarking `greenlight fix --lint` (python3 stdlib only).

    bench/lintfix_corpus.py OUT_DIR

writes, under OUT_DIR (which must not exist yet, or is replaced):

- `layouts/`  one module of 1,000 layouts, each with 5 `DisableBaselineAlignment` findings, so
  5 edits a file, in varied shapes: attributes before and after `baselineAligned` in lint's order,
  roots without the `android` namespace declared (lint declares it), empty elements, one-line
  elements, CRLF line ends, and layouts with nothing to fix.
- `big/`      one module whose one layout (about 1.9 MB) has 5,000 findings, 5,000 edits.
- `repo/`     100 Android modules with Kotlin, Java and XML: per module 10 layouts (two fixable),
  values (styles, strings), 20 Kotlin files, 5 Java files, a manifest and a build script.

The output depends on nothing but the script: same bytes every run.
"""

import os
import random
import shutil
import sys

NS = 'xmlns:android="http://schemas.android.com/apk/res/android"'


def write(path, text, crlf=False):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if crlf:
        text = text.replace("\n", "\r\n")
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def manifest(pkg):
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        f'<manifest {NS} package="{pkg}">\n'
        '    <uses-sdk android:minSdkVersion="24" android:targetSdkVersion="35" />\n'
        "</manifest>\n"
    )


def build_script():
    return 'plugins { id("com.android.library") }\nandroid { namespace = "x"; defaultConfig { minSdk = 24 } }\n'


def fixable(rng, indent, k):
    """A horizontal LinearLayout whose children are all layouts, one of them weighted, and no
    `baselineAligned`: lint reports DisableBaselineAlignment and its fix sets it to false."""
    shape = k % 5
    pad = " " * indent
    attrs = []
    if shape in (0, 3):
        attrs.append(f'android:id="@+id/row{k}"')
    attrs.append('android:layout_width="match_parent"')
    attrs.append('android:layout_height="wrap_content"')
    if shape in (1, 3):
        # Sorts after baselineAligned: the edit goes before it.
        attrs.append('android:orientation="horizontal"')
    if shape == 2:
        attrs.append('android:padding="4dp"')
        attrs.append('tools:ignore="UselessParent"')
    if shape == 4:
        attrs.append(f'app:layout_constraintTop_toTopOf="parent"')
    sep = " " if rng.random() < 0.6 else f"\n{pad}    "
    open_tag = f"{pad}<LinearLayout " + sep.join(attrs) + ">"
    children = [
        f'{pad}    <FrameLayout android:layout_width="0dp" android:layout_height="wrap_content" android:layout_weight="1" />',
        f'{pad}    <RelativeLayout android:layout_width="wrap_content" android:layout_height="wrap_content" />',
    ]
    if shape == 3:
        children.append(f'{pad}    <include layout="@layout/l0000" />')
    return "\n".join([open_tag, *children, f"{pad}</LinearLayout>"])


def unfixable(indent, k):
    pad = " " * indent
    return (
        f'{pad}<LinearLayout android:layout_width="match_parent" android:layout_height="wrap_content" android:orientation="vertical">\n'
        f'{pad}    <TextView android:id="@+id/t{k}" android:layout_width="wrap_content" android:layout_height="wrap_content" android:text="x" />\n'
        f"{pad}</LinearLayout>"
    )


def layout(rng, n_fix, n_other, variant):
    """A layout with `n_fix` findings. `variant` picks the root: a LinearLayout declaring the
    namespaces, a `<merge>` without `android` declared (lint declares it), or a FrameLayout."""
    blocks = [fixable(rng, 4, k) for k in range(n_fix)] + [unfixable(4, k) for k in range(n_other)]
    rng.shuffle(blocks)
    body = "\n".join(blocks)
    head = '<?xml version="1.0" encoding="utf-8"?>\n'
    tools = 'xmlns:tools="http://schemas.android.com/tools" xmlns:app="http://schemas.android.com/apk/res-auto"'
    if variant == 1:
        # Children carry their own android declaration; the root has none.
        body = body.replace("<LinearLayout ", f"<LinearLayout {NS} ", n_fix + n_other)
        return f"{head}<merge {tools}>\n{body}\n</merge>\n"
    if variant == 2:
        return f'{head}<FrameLayout {NS} {tools} android:layout_width="match_parent" android:layout_height="match_parent">\n{body}\n</FrameLayout>\n'
    return f'{head}<LinearLayout {NS} {tools} android:layout_width="match_parent" android:layout_height="match_parent" android:orientation="vertical">\n{body}\n</LinearLayout>\n'


def gen_layouts(out):
    rng = random.Random(1)
    root = os.path.join(out, "layouts")
    write(os.path.join(root, "settings.gradle.kts"), 'include(":app")\n')
    write(os.path.join(root, "app/build.gradle.kts"), build_script())
    write(os.path.join(root, "app/src/main/AndroidManifest.xml"), manifest("com.example.layouts"))
    for i in range(1000):
        text = layout(rng, 5, rng.randrange(0, 4), i % 3)
        write(os.path.join(root, f"app/src/main/res/layout/l{i:04}.xml"), text, crlf=i % 10 == 7)
    for i in range(50):
        write(os.path.join(root, f"app/src/main/res/layout/clean{i:02}.xml"), layout(rng, 0, 3, 0))


def gen_big(out):
    rng = random.Random(2)
    root = os.path.join(out, "big")
    write(os.path.join(root, "settings.gradle.kts"), 'include(":app")\n')
    write(os.path.join(root, "app/build.gradle.kts"), build_script())
    write(os.path.join(root, "app/src/main/AndroidManifest.xml"), manifest("com.example.big"))
    write(os.path.join(root, "app/src/main/res/layout/big.xml"), layout(rng, 5000, 0, 0))


KT = """package com.example.m{m}

import android.view.View
import android.widget.TextView

class Screen{m}x{k}(private val view: View) {{
    private val title: TextView = view.findViewById(R.id.t{k})

    fun bind(items: List<String>) {{
        title.text = items.joinToString(", ")
        if (items.isEmpty()) {{
            view.visibility = View.GONE
        }}
    }}

    companion object {{
        const val TAG = "Screen{m}x{k}"
    }}
}}
"""

JAVA = """package com.example.m{m};

import java.util.List;

public class Helper{k} {{
    public static String join(List<String> items) {{
        StringBuilder sb = new StringBuilder();
        for (String s : items) {{
            sb.append(s);
        }}
        return sb.toString();
    }}
}}
"""


def gen_repo(out):
    rng = random.Random(3)
    root = os.path.join(out, "repo")
    mods = [f"feature{m:03}" for m in range(100)]
    write(os.path.join(root, "settings.gradle.kts"), "".join(f'include(":{m}")\n' for m in mods))
    write(os.path.join(root, "build.gradle.kts"), "")
    for m, name in enumerate(mods):
        base = os.path.join(root, name)
        write(os.path.join(base, "build.gradle.kts"), build_script())
        main = os.path.join(base, "src/main")
        write(os.path.join(main, "AndroidManifest.xml"), manifest(f"com.example.m{m}"))
        for k in range(10):
            n_fix = 1 if k < 2 else 0
            write(os.path.join(main, f"res/layout/m{m:03}_l{k}.xml"), layout(rng, n_fix, 3, k % 3))
        styles = "".join(
            f'    <style name="S{m}.{k}" parent="Base{k % 3}">\n        <item name="android:layout_width">0dp</item>\n    </style>\n' for k in range(10)
        )
        write(os.path.join(main, "res/values/styles.xml"), f'<?xml version="1.0" encoding="utf-8"?>\n<resources>\n{styles}</resources>\n')
        strings = "".join(f'    <string name="s{m}_{k}">Text {k}</string>\n' for k in range(30))
        write(os.path.join(main, "res/values/strings.xml"), f'<?xml version="1.0" encoding="utf-8"?>\n<resources>\n{strings}</resources>\n')
        for k in range(20):
            write(os.path.join(main, f"kotlin/com/example/m{m}/Screen{k}.kt"), KT.format(m=m, k=k))
        for k in range(5):
            write(os.path.join(main, f"java/com/example/m{m}/Helper{k}.java"), JAVA.format(m=m, k=k))


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = sys.argv[1]
    if os.path.exists(out):
        shutil.rmtree(out)
    gen_layouts(out)
    gen_big(out)
    gen_repo(out)


if __name__ == "__main__":
    main()
