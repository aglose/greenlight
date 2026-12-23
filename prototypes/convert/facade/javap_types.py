#!/usr/bin/env python3
"""javap_types.py OUT.json: for each PSI class of gen.rs and each public zero-argument method, the declared
return type and its @NotNull/@Nullable, from both pinned detekt-cli jars."""
import json, os, re, subprocess, sys
GL = os.environ["GREENLIGHT"]  # a greenlight checkout at 63c162a3
J = os.environ["JARS"]  # holds the two detekt-cli jars
cls = re.findall(r'PsiClassInfo \{ name: "([^"]+)", fq: "([^"]+)"', open(GL + "/src/rulesrc/psi/gen.rs").read())
extra = [("KtPsiUtilKt", "org.jetbrains.kotlin.psi.psiUtil.KtPsiUtilKt"), ("PsiUtilsKt", "org.jetbrains.kotlin.psi.psiUtil.PsiUtilsKt")]
METHOD = re.compile(r"^  public (?:abstract |final |static |default |synchronized |native )*(?:<.*?> )?(\S+(?:<.*>)?) (\w+)\((.*)\)(?: throws .*)?;$")
out = {}
for gen, ver, shade in [("v2", "2.0.0-alpha.7", ""), ("v1", "1.23.8", "org.jetbrains.kotlin.")]:
    fqs = [(shade + fq if fq.startswith("com.intellij.") else fq) for _, fq in cls]
    r = subprocess.run(["javap", "-v", "-public", "-cp", f"{J}/detekt-cli-{ver}-all.jar"] + fqs, capture_output=True, text=True)
    cur = meth = None; table = {}; sect = None
    for l in r.stdout.splitlines():
        m = re.match(r"^(?:public )?(?:abstract |final )*(?:class|interface) ([\w.$]+)", l)
        if m:
            cur = m.group(1); table[cur] = {}; meth = None; continue
        m = METHOD.match(l)
        if m:
            meth = None
            if m.group(3) == "":
                meth = m.group(2)
                ret = m.group(1)
                # covariant bridge methods come later with a wider type: keep the first
                if meth in table[cur]: meth = None
                else: table[cur][meth] = [ret, None]
            continue
        if l.startswith("  public"): meth = None; continue
        if l.strip() in ("RuntimeInvisibleAnnotations:", "RuntimeInvisibleParameterAnnotations:"): sect = l.strip(); continue
        if meth and sect == "RuntimeInvisibleAnnotations:":
            if l.strip() == "org.jetbrains.annotations.NotNull": table[cur][meth][1] = "NotNull"
            if l.strip() == "org.jetbrains.annotations.Nullable": table[cur][meth][1] = "Nullable"
    un = lambda s: s.replace("org.jetbrains.kotlin.com.intellij.", "com.intellij.")
    simple = {un(shade + fq if fq.startswith("com.intellij.") else fq): n for n, fq in cls}
    out[gen] = {simple[un(c)]: {k: [un(v[0]), v[1]] for k, v in ms.items()} for c, ms in table.items() if un(c) in simple}
    print(gen, len(out[gen]), "classes", sum(len(x) for x in out[gen].values()), "methods", r.stderr[-300:] if len(out[gen]) < 100 else "")
json.dump(out, open(sys.argv[1], "w"), indent=0)
