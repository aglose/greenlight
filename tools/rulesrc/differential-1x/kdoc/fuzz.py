#!/usr/bin/env python3
"""fuzz.py SEED COUNT OUT: mutated doc comments (real ones and synthetic), U+0001-separated.
The real ones are GL_KDOC_RECORDS (default records.txt beside this file): every distinct doc comment of
some trees, which the ignored test `kdoc_comments_of_a_tree` (GL_TREE, GL_OUT) writes."""
import random, sys, os
seed, count, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
H = os.path.dirname(os.path.abspath(__file__))
rnd = random.Random(seed)
real = [c for c in open(os.environ.get("GL_KDOC_RECORDS", H + "/records.txt"), encoding="utf-8").read().split("\x01") if c]
frags = ["```", "```kotlin", "~~~", "````", "~~~~", "\n * ```", "\n * ~~~", "\n * ``` x", "\n * ~~~ ", "\n *    ```", "\n * ```\n", "``` ", "``````", "~`~`~`", "@param a ```", "[x]```", " ", "  ", "   ", "    ", "     ", "\t", "\t\t", " \t", "\t ", "\f", "*", "**", "[", "]", "[x]", "[a.b]", "[`x`]", "[a](b)", "](", "](u)", "[a](", "[a b](u\n * v)", "[a\n * b](u)", "(", ")", "\\", "\\[", "\\]", "\\*", "\\`", "`", "``", "`x`", "@see", "@param", "@param x", "@return", "@property", "@constructor", "@throws E", "@sample a.b", "@author", "x", "word", "a.b", ".", "/", "*/", "\n * ", "\n *", "\n", "\n *     ", "\n *\t", "\n * \t", "\n\n", "é", "😀", "{", "}", "<", ">", "_", "$", "-", "- ", "1. ", "#", "|", "~", "'", "\""]

def synth():
    n = rnd.randint(1, 8)
    body = "".join(rnd.choice(frags) for _ in range(n))
    style = rnd.randint(0, 3)
    if style == 0:
        return "/**" + body + "*/"
    if style == 1:
        return "/**" + body + " */"
    if style == 2:
        return "/**\n * " + body.replace("\n", "\n * ") + "\n */"
    return "/** " + body + "\n */"

def mutate(c):
    inner = c
    for _ in range(rnd.randint(1, 4)):
        k = rnd.randint(0, 3)
        pos = rnd.randint(3, max(3, len(inner) - 2))
        if k == 0:
            inner = inner[:pos] + rnd.choice(frags) + inner[pos:]
        elif k == 1 and len(inner) > 8:
            a = rnd.randint(3, len(inner) - 3)
            inner = inner[:a] + inner[a + rnd.randint(1, 3):]
        elif k == 2:
            inner = inner[:pos] + rnd.choice(frags) + inner[pos + 1:]
        else:
            inner = inner[:pos].rstrip(" ") + rnd.choice(["    ", "\t", "   "]) + inner[pos:].lstrip(" ")
    if not inner.startswith("/**"):
        inner = "/**" + inner[3:] if len(inner) > 3 else "/**"
    return inner

res = []
for i in range(count):
    r = rnd.random()
    if r < 0.35:
        alpha = [" ", " ", " ", "\t", "\n", "\n", "*", "*", "[", "]", "(", ")", "\\", "`", "@", ".", "x", "a", "1", "see", "param", "/", "\f", "-", "é"]
        res.append("/**" + "".join(rnd.choice(alpha) for _ in range(rnd.randint(1, 40))) + "*/")
    elif r < 0.65 and real:
        c = rnd.choice(real)
        if len(c) > 600:
            c = synth()
        res.append(mutate(c))
    else:
        res.append(synth())
# comments must be what greenlight's lexer would hand over: they end with `*/` as their last token.
res = [c for c in res if c.endswith("*/") and "\x01" not in c and not c[2:].startswith("/") and c.count("*/") == 1 and "/*" not in c[2:]]
open(out, "w", encoding="utf-8", newline="").write("\x01".join(res))
print(len(res), "comments")
