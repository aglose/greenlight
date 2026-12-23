"""The tables of src/rulesrc/psi/{gen,members}.rs and types.json (javap), read as text."""
import json, os, re
GL = os.environ["GREENLIGHT"]  # a greenlight checkout at 63c162a3
SP = os.environ["OUT"]  # holds types.json, receives facade.tsv
g = open(GL + "/src/rulesrc/psi/gen.rs").read()
mt = open(GL + "/src/rulesrc/psi/members.rs").read()
CLASSES = []
for m in re.finditer(r'PsiClassInfo \{ name: "([^"]+)", fq: "([^"]*)", kind: PsiKind::(\w+), v1: (None|Some\(GenInfo \{ ancestors: &\[([^\]]*)\], accept: (None|Some\(\d+\)) \}\)), v2: (None|Some\(GenInfo \{ ancestors: &\[([^\]]*)\], accept: (None|Some\(\d+\)) \}\)), hand: (\w+)', g):
    anc = lambda s, t: None if s == "None" else [int(x) for x in t.split(",") if x.strip()]
    CLASSES.append(dict(name=m[1], fq=m[2], kind=m[3], v1=anc(m[4], m[5] or ""), v2=anc(m[7], m[8] or ""), hand=m[10] == "true"))
IDX = {c["name"]: i for i, c in enumerate(CLASSES)}
def ancestors(name, gen):
    c = CLASSES[IDX[name]][gen]
    return None if c is None else [CLASSES[i]["name"] for i in c]
def is_sub(a, b, gen): return a == b or (ancestors(a, gen) is not None and b in ancestors(a, gen))
def members(table):
    s = mt.index("pub static %s:" % table); e = mt.index("];", s)
    return [dict(owner=m[2], name=m[3], kind=m[4], verified=m[5] == "true", get=m[6], ext=table == "PSI_UTIL")
            for m in re.finditer(r'(mi?)\("(\w+)", "(\w+)", (P|M), (true|false), (\w+)', mt[s:e])]
MEMBERS = members("MEMBERS") + members("PSI_UTIL")
def visitors(gen):
    s = g.index("pub static VISITORS_%s:" % gen); e = g.index("];", s)
    v = [dict(name=m[1], param=m[2], default=m[3], hand=m[4] == "true") for m in re.finditer(r'VisitorInfo \{ name: "(\w+)", param: "(\w+)", param_class: \d+, default: Default::(\w+(?:\(\d+\))?), hand: (\w+)', g[s:e])]
    for t in ("OVERRIDABLE", "REACHABLE"):
        s = g.index("pub static %s_%s:" % (t, gen)); e = g.index("];", s)
        f = re.findall(r"\b(true|false)\b", g[s:e]); assert len(f) == len(v), (len(f), len(v))
        for x, y in zip(v, f): x[t.lower()] = y == "true"
    for x in v:
        m = re.match(r"Delegate\((\d+)\)", x["default"])
        x["to"] = v[int(m[1])]["name"] if m else x["default"]
    return v
VISITORS = {"v1": visitors("V1"), "v2": visitors("V2")}
TYPES = json.load(open(SP + "/types.json"))
def getters(name):
    cap = name[0].upper() + name[1:]
    return [name, "get" + cap, "is" + cap] if not name.startswith(("get", "is", "has")) else [name]
def java_type(cls, name, gen):
    """(declaring class, java type, nullness) of member `name` on static class `cls`: the most specific declaration."""
    cands = [c for c in [cls] + (ancestors(cls, gen) or []) if c in TYPES[gen] and any(x in TYPES[gen][c] for x in getters(name))]
    best = [c for c in cands if not any(o != c and is_sub(o, c, gen) for o in cands)]
    if not best: return None
    # several unrelated interfaces: the narrowest type is not decided here, take an annotated one first
    best.sort(key=lambda c: (TYPES[gen][c][next(x for x in getters(name) if x in TYPES[gen][c])][1] is None, c))
    c = best[0]; t = TYPES[gen][c][next(x for x in getters(name) if x in TYPES[gen][c])]
    return c, t[0], t[1]
