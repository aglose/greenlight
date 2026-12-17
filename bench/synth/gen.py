#!/usr/bin/env python3
"""bench/synth/gen.py: a synthetic, deterministic Android monorepo for greenlight's perf benchmark.

    python3 bench/synth/gen.py --out DIR [--modules 400] [--seed 1] [--android-home SDK]
                               [--libs DIR] [--no-git] [--force]

Writes a Gradle-shaped project into DIR (never committed) the way a large Hilt + KSP + Compose app
looks on a developer's disk after a debug build:

  - settings.gradle.kts with every module and an included build-logic/ of convention plugins,
    gradle/libs.versions.toml, per-module build.gradle.kts in mixed styles (convention plugins,
    catalog accessors, literal coordinates; ksp(...) in most modules, kapt(...) in some);
  - app / feature (api, impl, testing) / core / data / domain (JVM) modules in a layered DAG;
  - hand-written Kotlin: Hilt/Dagger (entry points, modules, @Binds/@Provides/@IntoSet/@IntoMap,
    assisted injection, qualifiers, scopes, components and subcomponents), Room, Moshi, Compose
    screens, ViewModels with StateFlow, sealed UI state, workers, services, receivers, fragments,
    navigation graphs, use cases, repositories, mappers; JUnit/MockK/Turbine tests and
    androidTest; resources (strings in several locales, plurals, dimens, colors, themes, vectors,
    mipmaps, raw, xml), a manifest per module;
  - what the annotation processors leave under build/ (Dagger/Hilt Java from KSP, Room and Moshi
    Kotlin from KSP, kapt Java, kapt stubs, Hilt component sources, BuildConfig, resValues) and
    some build/intermediates noise (.class files, R.txt, merged manifests), several times the
    hand-written volume, as in a real Hilt app: greenlight must never report anything there;
  - generated sources kept in src (src/main/gen, **/generated/**), excluded via detekt's config;
  - config/detekt/detekt.yml, lint.xml, .editorconfig, greenlight.toml, and a deterministic
    sprinkling of real detekt, lint and ktlint findings (a few per hundred files);
  - .greenlight/model consistent with all of it (modules, kinds, SDK levels, project deps,
    ksp/kapt codegen records, android.jar boot, library artifacts), so the typed pass runs without
    Gradle. Its `key` is filled in by run.py with each binary's `model --print-key`.

Library jars: the model's artifacts are the jars tools/ci/classpath.sh and
tools/ci/lint-classpath.sh fetch and checksum (Kotlin stdlib, coroutines, AndroidX core,
lifecycle, activity, fragment, navigation, work, Compose runtime/ui/foundation/material3, ...)
found in --libs; java.base from $JAVA_HOME; android.jar from --android-home. Dagger, Hilt, Room,
Moshi, Retrofit, OkHttp, javax.inject, JUnit, MockK and Turbine are not fetched: the typed pass
sees their annotations and types as unresolved (it reports nothing it cannot resolve).

Python 3 standard library only. The same --modules and --seed always give the same bytes.
"""

import argparse
import json
import os
import random
import re
import shutil
import struct
import subprocess
import sys
import time
import zipfile
import zlib
from collections import Counter

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))

AGP = "8.13.0"
KOTLIN = "2.2.21"
KSP = "2.2.21-2.0.4"
HILT = "2.57.2"
ROOM = "2.8.3"
MOSHI = "1.15.2"
COMPOSE_BOM = "2025.11.00"
COROUTINES = "1.10.2"
COMPILE_SDK = 35
TARGET_SDK = 35
BASE_PKG = "dev.synth"

# --------------------------------------------------------------------------------------------
# Names
# --------------------------------------------------------------------------------------------

FEATURES = """account auth onboarding home search cart checkout orders profile settings notifications
chat feed explore wishlist reviews payments wallet rewards coupons catalog product inventory
shipping tracking returns support faq inbox calendar events tickets media gallery camera scanner
maps stores delivery subscriptions billing invoices referrals social friends groups stories live
video music podcasts news articles bookmarks history downloads offline sync backup security privacy
consent accessibility language themes widgets shortcuts deeplinks promotions banners loyalty
giftcards recipes fitness health sleep goals achievements leaderboard challenges quiz learning
courses lessons notes tasks projects teams workspace files sharing contacts dialer messages
voicemail weather travel bookings hotels flights rentals insurance banking loans investments
crypto budget expenses reports analytics admin moderation feedback surveys polls debug
experiments""".split()

DOMAINS = """user product order basket payment address message conversation notice review asset
location session preference subscription invoice voucher reward ticket schedule booking store
category stock shipment refund purse transfer contact circle post comment story playlist track
clip article course lesson quizset todo plan crew document folder device summary metric target
habit dish ingredient workout appointment doctor vehicle journey flight lodging policy claim credit
ledger allowance outlay badge opinion questionnaire toggle trial banner offer topic shortcut tile
alert""".split()

CORE_FIXED = ["common", "model", "ui", "designsystem", "network", "database", "datastore",
              "analytics", "navigation", "testing"]
CORE_EXTRA = """logging crash featureflags permissions location notifications media image security
crypto locale time format webview deeplink work startup config session cache files share
biometrics haptics accessibility resources preview paging download upload telemetry remoteconfig
proto icons clipboard""".split()
JVM_CORE = {"common", "model"}

ENTITY_NOUNS = ["Item", "Summary", "Detail", "Entry", "Record", "Snapshot", "Draft", "Group", "Tag", "Link"]
SCREENS = ["List", "Detail", "Edit", "Overview", "Filters", "History", "Search", "Summary", "Picker",
           "Share", "Insights", "Compose", "Archive", "Review", "Manage", "Welcome", "Status"]
LOCALES = ["de", "fr", "es", "ja", "pt-rBR"]
WORDS = """quick bright calm daring eager fancy gentle happy jolly kind lively merry nice proud
silly witty zesty brave clever fresh golden lucky mighty noble rapid smart steady swift tidy vivid
warm""".split()

FIELD_POOL = [
    ("subtitle", "String?"), ("description", "String?"), ("priceCents", "Long"), ("quantity", "Int"),
    ("rating", "Double"), ("isFavorite", "Boolean"), ("createdAt", "Long"), ("imageUrl", "String?"),
    ("category", "String"), ("position", "Int"), ("isArchived", "Boolean"), ("ownerId", "String?"),
]
DEFAULTS = {"String": '""', "String?": "null", "Long": "0L", "Int": "0", "Double": "0.0", "Boolean": "false"}
JAVA_TYPES = {"String": "String", "String?": "String", "Long": "long", "Int": "int", "Double": "double", "Boolean": "boolean"}
SQL_TYPES = {"String": "TEXT", "String?": "TEXT", "Long": "INTEGER", "Int": "INTEGER", "Double": "REAL", "Boolean": "INTEGER"}


def cap(s):
    return s[:1].upper() + s[1:]


def low(s):
    return s[:1].lower() + s[1:]


def snake(s):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", s).lower()


def camel(name):
    parts = re.split(r"[^a-zA-Z0-9]", name)
    return "".join(cap(p) for p in parts if p)


def fill(tpl, **kw):
    """Replace «key» placeholders; every placeholder must be filled."""
    out = tpl
    for k, v in kw.items():
        out = out.replace("«" + k + "»", str(v))
    if "«" in out:
        i = out.index("«")
        raise ValueError("unfilled placeholder near: " + out[i:i + 40])
    return out


def tidy(text):
    """Drop the leading newline of a template and make sure the file ends with one newline."""
    return text.lstrip("\n").rstrip("\n") + "\n"


def import_key(name):
    """ktlint's android_studio import layout (`*`): one lexicographic list."""
    return name


def imports(names):
    return "\n".join("import " + n for n in sorted(set(names), key=import_key))


IMPORT_BLOCK = re.compile(r"^(import [^\n]+\n)+", re.M)


def sort_imports(text):
    m = IMPORT_BLOCK.search(text)
    if not m:
        return text
    names = [l[len("import "):] for l in m.group(0).splitlines()]
    return text[:m.start()] + imports(names) + "\n" + text[m.end():]


HAND_KOTLIN = {"main-kotlin", "test-kotlin", "android-test-kotlin", "build-logic-kotlin"}


# --------------------------------------------------------------------------------------------
# Output
# --------------------------------------------------------------------------------------------

class Out:
    def __init__(self, root):
        self.root = root
        self.files = Counter()
        self.lines = Counter()
        self.bytes = Counter()
        self.dirs = set()

    def _path(self, rel):
        p = os.path.join(self.root, rel)
        d = os.path.dirname(p)
        if d not in self.dirs:
            os.makedirs(d, exist_ok=True)
            self.dirs.add(d)
        return p

    def text(self, rel, content, cat):
        if cat in HAND_KOTLIN:
            content = sort_imports(content)
        data = content.encode("utf-8")
        with open(self._path(rel), "wb") as f:
            f.write(data)
        self.files[cat] += 1
        self.lines[cat] += content.count("\n")
        self.bytes[cat] += len(data)

    def binary(self, rel, data, cat):
        with open(self._path(rel), "wb") as f:
            f.write(data)
        self.files[cat] += 1
        self.bytes[cat] += len(data)


def png(width, height, rgb):
    """An RGBA PNG: a filled circle of colour rgb on a transparent square."""
    c, rad = (width - 1) / 2.0, width * 0.42
    rows = []
    for y in range(height):
        row = bytearray(b"\x00")
        for x in range(width):
            inside = (x - c) ** 2 + (y - c) ** 2 <= rad * rad
            row += bytes(rgb) + (b"\xff" if inside else b"\x00")
        rows.append(bytes(row))
    raw = b"".join(rows)
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def class_bytes(name, rng, size):
    body = bytes(rng.getrandbits(8) for _ in range(size))
    return b"\xca\xfe\xba\xbe\x00\x00\x00\x41" + name.encode() + body


# --------------------------------------------------------------------------------------------
# The plan: modules, kinds, dependencies, what each declares
# --------------------------------------------------------------------------------------------

class Entity:
    """A domain entity: its model, repository and use cases (domain), Room/Moshi/API (data)."""

    def __init__(self, base, noun, rng, domain_pkg):
        self.name = base + noun
        self.var = low(self.name)
        self.plural = self.name + "s"
        self.table = snake(self.name)
        self.pkg = domain_pkg
        extra = rng.sample(FIELD_POOL, rng.randint(3, 6))
        self.fields = [("title", "String")] + extra + [("updatedAt", "Long")]
        self.id = self.name + "Id"
        self.status = self.name + "Status"
        self.repo = self.name + "Repository"
        self.observe_uc = "Observe" + self.plural + "UseCase"
        self.get_uc = "Get" + self.name + "UseCase"
        self.update_uc = "Update" + self.name + "UseCase"
        self.refresh_uc = "Refresh" + self.plural + "UseCase"


class Module:
    def __init__(self, gpath, kind, name):
        self.gpath = gpath
        self.dir = gpath.strip(":").replace(":", "/")
        self.kind = kind  # app benchmark core core-jvm feature-api feature-impl feature-testing data domain
        self.name = name
        self.deps = []        # (module, "api"|"implementation")
        self.test_deps = []
        self.android = kind not in ("domain", "core-jvm")
        self.compose = kind in ("app", "feature-impl") or (kind == "core" and name in ("ui", "designsystem", "preview", "icons", "resources"))
        self.hilt = kind in ("app", "feature-impl", "data") or (kind == "core" and name not in ("testing", "designsystem", "ui", "preview", "icons", "resources", "proto"))
        self.codegen = []      # "ksp" / "kapt"
        self.entities = []     # domain/data
        self.screens = []      # feature-impl
        self.units = 0
        self.min_sdk = 24
        self.style = "convention"
        self.extras = set()    # activity fragment service receiver worker assisted gen-src generated-pkg
        self.inject = []       # injectables (for Dagger factories)
        self.vms = []
        self.entry_points = []  # (pkg, name, android base class kind)
        self.dagger_modules = []  # (pkg, name, component, [provides names], companion: bool)
        self.daos = []
        self.dbs = []
        self.dtos = []
        self.workers = []
        self.assisted = []
        self.classes = []      # (pkg, name) of every hand-written class, for kapt stubs and .class noise
        self.strings = []
        self.layouts = []
        self.domain = None     # data module: its domain module

    @property
    def pkg(self):
        parts = self.gpath.strip(":").split(":")
        if parts[0] == "features":
            parts[0] = "feature"
        return BASE_PKG + "." + ".".join(p.replace("-", "") for p in parts)

    @property
    def src(self):
        return self.dir + "/src/main/kotlin/" + self.pkg.replace(".", "/")

    @property
    def test_src(self):
        return self.dir + "/src/test/kotlin/" + self.pkg.replace(".", "/")

    @property
    def atest_src(self):
        return self.dir + "/src/androidTest/kotlin/" + self.pkg.replace(".", "/")

    @property
    def accessor(self):
        return "projects." + ".".join(lowcamel(p) for p in self.gpath.strip(":").split(":"))

    def dep_mods(self, kind=None):
        return [m for m, _ in self.deps if kind is None or m.kind == kind]


def lowcamel(seg):
    parts = seg.split("-")
    return parts[0] + "".join(cap(p) for p in parts[1:])


def names(base_list, count, rng):
    out = list(base_list[:count])
    k = 2
    while len(out) < count:
        for b in base_list:
            if len(out) >= count:
                break
            out.append(b + str(k))
        k += 1
    return out


def plan(n, seed):
    if n < 12:
        raise SystemExit("--modules must be at least 12")
    rng = random.Random("plan:%d" % seed)
    mods = []
    app = Module(":app", "app", "app")
    mods.append(app)
    bench = Module(":benchmark", "benchmark", "benchmark")
    mods.append(bench)
    # Reserve the app, benchmark, two feature pairs, a testing module and a domain/data pair.
    n_core = min(n - 9, max(len(CORE_FIXED), round(n * 0.09)))
    n_feat = max(3, round(n * 0.25))
    while 2 * n_feat + max(1, n_feat // 4) > n - n_core - 4:
        n_feat -= 1
    n_testing = max(1, n_feat // 4)
    rest = n - 2 - n_core - 2 * n_feat - n_testing
    n_domain = rest // 2
    n_data = rest - n_domain

    core_names = (CORE_FIXED + names(CORE_EXTRA, max(0, n_core - len(CORE_FIXED)), rng))[:n_core]
    cores = {}
    for c in core_names:
        m = Module(":core:" + c, "core-jvm" if c in JVM_CORE else "core", c)
        cores[c] = m
        mods.append(m)
    domains = []
    for d in names(DOMAINS, n_domain, rng):
        m = Module(":domain:" + d, "domain", d)
        domains.append(m)
        mods.append(m)
    datas = []
    for i, d in enumerate(names(DOMAINS, n_data, rng)):
        m = Module(":data:" + d, "data", d)
        m.domain = domains[i % len(domains)]
        datas.append(m)
        mods.append(m)
    feats = names(FEATURES, n_feat, rng)
    apis, impls, testings = [], [], []
    for i, f in enumerate(feats):
        a = Module(":features:%s:api" % f, "feature-api", f)
        b = Module(":features:%s:impl" % f, "feature-impl", f)
        apis.append(a)
        impls.append(b)
        mods.extend([a, b])
    for f in feats[:n_testing]:
        t = Module(":features:%s:testing" % f, "feature-testing", f)
        testings.append(t)
        mods.append(t)

    def core(name):
        return cores.get(name)

    def add(m, dep, how="implementation"):
        if dep is not None and dep is not m and dep not in [d for d, _ in m.deps]:
            m.deps.append((dep, how))

    def add_test(m, dep):
        if dep is not None and dep is not m and dep not in m.test_deps:
            m.test_deps.append(dep)

    # Per-module sizes and flavours; every choice comes from a per-module generator, so a module
    # does not change when another is added.
    for m in mods:
        r = random.Random("%d:%s" % (seed, m.gpath))
        m.rng_seed = "%d:%s" % (seed, m.gpath)
        m.min_sdk = r.choice([24, 24, 24, 26, 26, 28])
        m.style = r.choice(["convention"] * 6 + ["catalog"] * 3 + ["literal"])
        if m.kind == "domain":
            m.units = r.randint(4, 7)
        elif m.kind == "data":
            m.units = r.randint(4, 7)
        elif m.kind == "feature-impl":
            m.units = r.randint(6, 12)
            m.screens = r.sample(SCREENS, m.units)
            for x, p in (("activity", 0.3), ("fragment", 0.35), ("service", 0.12), ("receiver", 0.12),
                         ("worker", 0.25), ("assisted", 0.3)):
                if r.random() < p:
                    m.extras.add(x)
        elif m.kind == "feature-api":
            m.units = r.randint(4, 9)
        elif m.kind == "feature-testing":
            m.units = r.randint(3, 6)
        elif m.kind in ("core", "core-jvm"):
            m.units = r.randint(6, 12)
        if m.kind in ("data", "feature-impl") and r.random() < 0.12:
            m.codegen = ["kapt"]
        elif m.kind in ("data", "feature-impl", "app") or (m.kind == "core" and m.hilt):
            m.codegen = ["ksp"]
        if m.kind == "feature-impl" and r.random() < 0.05:
            m.codegen = ["kapt", "ksp"]  # a module half migrated: Hilt on kapt, Room/Moshi on ksp
    # Generated-in-src cases
    if core("proto"):
        core("proto").extras.add("gen-src")
    if core("icons"):
        core("icons").extras.add("generated-pkg")
    elif core("designsystem"):
        core("designsystem").extras.add("generated-pkg")

    # Entities
    for m in domains:
        r = random.Random("ent:%d:%s" % (seed, m.gpath))
        base = camel(m.name)
        nouns = r.sample(ENTITY_NOUNS, m.units)
        m.entities = [Entity(base, noun, r, m.pkg) for noun in nouns]
    for m in datas:
        m.entities = m.domain.entities[:m.units] if m.domain.entities else []
        m.units = len(m.entities)

    # Dependencies: a layered DAG.
    common, model, ui, ds, net, db = core("common"), core("model"), core("ui"), core("designsystem"), core("network"), core("database")
    nav, analytics, testing = core("navigation"), core("analytics"), core("testing")
    jvm_cores = [c for c in cores.values() if c.kind == "core-jvm"]
    android_cores = [c for c in cores.values() if c.kind == "core"]
    for i, c in enumerate(android_cores):
        r = random.Random("dep:%d:%s" % (seed, c.gpath))
        add(c, common, "api")
        if c.name not in ("designsystem", "testing"):
            add(c, model)
        lower = android_cores[:i]
        for d in r.sample(lower, min(len(lower), r.randint(0, 2))):
            if d.name != "testing":
                add(c, d)
    if ui is not None:
        add(ui, ds, "api")
    add(model, common, "api")
    for i, m in enumerate(domains):
        r = random.Random("dep:%d:%s" % (seed, m.gpath))
        add(m, common, "api")
        add(m, model)
        lower = domains[:i]
        for d in r.sample(lower, min(len(lower), r.randint(0, 2))):
            add(m, d)
        add_test(m, testing if testing and testing.kind == "core-jvm" else None)
    for m in datas:
        r = random.Random("dep:%d:%s" % (seed, m.gpath))
        add(m, m.domain, "api")
        add(m, common)
        add(m, net)
        add(m, db)
        add(m, core("datastore"))
        if r.random() < 0.5:
            add(m, analytics)
        add_test(m, testing)
    for i, (a, b) in enumerate(zip(apis, impls)):
        r = random.Random("dep:%d:%s" % (seed, b.gpath))
        add(a, nav, "api")
        add(a, model)
        add(b, a, "api")
        for c in (common, ui, ds, nav, analytics):
            add(b, c)
        for d in r.sample(domains, min(len(domains), r.randint(1, 3))):
            add(b, d)
        others = [x for x in apis if x is not a]
        for d in r.sample(others, min(len(others), r.randint(1, 4))):
            add(b, d)
        add_test(b, testing)
        if i < len(testings):
            add_test(b, testings[i])
    for t, a in zip(testings, apis):
        add(t, a, "api")
        add(t, common)
    for b in impls:
        add(app, b)
    for d in datas:
        add(app, d)
    for c in cores.values():
        if c.name != "testing":
            add(app, c)
    add_test(app, testing)
    add(bench, app)
    return mods


# --------------------------------------------------------------------------------------------
# Findings: deterministic defects, a few per hundred files
# --------------------------------------------------------------------------------------------

DEFECT_RATE = 0.03


def defect(r, m, stem):
    """Top-level declarations (and maybe an import) that real detekt/lint/ktlint report. Returns
    (extra imports, extra lines) or None."""
    if r.random() >= DEFECT_RATE:
        return None
    kinds = ["magic", "long-line", "todo", "empty", "complex", "unused", "swallow", "semi", "trailing", "wildcard"]
    if m.android:
        kinds += ["obsolete-sdk", "default-locale", "log-tag"]
    k = r.choice(kinds)
    v = low(stem)
    if k == "magic":
        return [], ["", "internal fun %sRetryDelayMillis(attempt: Int): Long = attempt * 1375L" % v]
    if k == "long-line":
        return [], ["", 'internal const val %s_HELP_TEXT = "%s"' % (snake(stem).upper(), " ".join(r.choice(WORDS) for _ in range(28)))]
    if k == "todo":
        return [], ["", "// TODO: remove once the %s migration has shipped everywhere" % v,
                    "internal fun %sMigrationDone(): Boolean = true" % v]
    if k == "empty":
        return [], ["", "internal fun %sOnTrimMemory(level: Int) {" % v, "}"]
    if k == "complex":
        return [], ["", "internal fun %sIsEligible(count: Int, limit: Int, name: String?, enabled: Boolean): Boolean =" % v,
                    "    count > 0 && limit > count && name != null && enabled && name.isNotBlank()"]
    if k == "unused":
        return [], ["", "private val %sUnusedLabel = \"%s\"" % (v, r.choice(WORDS))]
    if k == "swallow":
        return [], ["", "internal fun %sParseCount(text: String): Int? =" % v,
                    "    try {", "        text.trim().toInt()", "    } catch (e: Exception) {", "        null", "    }"]
    if k == "wildcard":
        return ["kotlinx.coroutines.flow.*"], ["", "internal fun %sTicks(): Flow<Int> = flowOf(1, 2)" % v]
    if k == "semi":
        return [], ["", "internal val %sEnabledByDefault: Boolean = true;" % v]
    if k == "trailing":
        return [], ["", "internal fun %sLabel(): String = \"%s\"    " % (v, r.choice(WORDS))]
    if k == "obsolete-sdk":
        return ["android.os.Build"], ["", "internal fun %sSupportsElevation(): Boolean = Build.VERSION.SDK_INT >= Build.VERSION_CODES.LOLLIPOP" % v]
    if k == "default-locale":
        return [], ["", "internal fun %sFormatAmount(value: Double): String = String.format(\"%%.2f\", value)" % v]
    if k == "log-tag":
        return ["android.util.Log"], ["", "internal fun %sLogRefresh(count: Int) {" % v,
                                      "    Log.d(\"%sSynchronizationCoordinatorTag\", \"refreshed $count\")" % stem, "}"]
    return None


def with_defect(text, r, m, stem):
    d = defect(r, m, stem)
    if d is None:
        return text
    extra_imports, lines = d
    if extra_imports:
        # Put them into the import list, keeping it sorted (or add one after the package line).
        head, sep, rest = text.partition("\n\nimport ")
        if sep:
            text = head + "\n\n" + "".join("import %s\n" % i for i in extra_imports) + "import " + rest
        else:
            first, _, body = text.partition("\n")
            text = first + "\n\n" + "\n".join("import " + i for i in sorted(extra_imports)) + "\n" + body
    return text.rstrip("\n") + "\n" + "\n".join(lines) + "\n"


# --------------------------------------------------------------------------------------------
# Kotlin: domain (JVM)
# --------------------------------------------------------------------------------------------

def kt_default(t):
    return DEFAULTS[t]


def gen_domain(m, out, reg):
    r = random.Random("src:" + m.rng_seed)
    pkg = m.pkg
    base = camel(m.name)
    for e in m.entities:
        # model
        params = ["    val id: %s," % e.id, "    val status: %s," % e.status] + ["    val %s: %s," % (n, t) for n, t in e.fields]
        empty = ["                id = %s(\"\")," % e.id, "                status = %s.DRAFT," % e.status] + \
                ["                %s = %s," % (n, kt_default(t)) for n, t in e.fields]
        sub = next((n for n, t in e.fields if t == "String?"), None)
        display = ('subtitle?.let { "$title · $it" } ?: title' if sub == "subtitle" else
                   ('%s?.let { "$title ($it)" } ?: title' % sub if sub else "title"))
        text = fill('''
package «pkg».model

/**
 * «name» as the rest of the app sees it: built by the data layer from its entity or DTO.
 */
data class «name»(
«params»
) {
    val isActive: Boolean
        get() = status == «status».ACTIVE

    fun displayTitle(): String = «display»

    companion object {
        val EMPTY =
            «name»(
«empty»
            )
    }
}

@JvmInline
value class «id»(val value: String) {
    init {
        require(value.length <= MAX_LENGTH) { "«name» id too long: ${value.length}" }
    }

    override fun toString(): String = value

    companion object {
        const val MAX_LENGTH = 64
    }
}

enum class «status»(val wireName: String) {
    DRAFT("draft"),
    ACTIVE("active"),
    ARCHIVED("archived"),
    ;

    companion object {
        fun fromWire(name: String?): «status» = entries.firstOrNull { it.wireName == name } ?: DRAFT
    }
}

fun List<«name»>.activeOnly(): List<«name»> = filter { it.isActive }

fun List<«name»>.sortedForDisplay(): List<«name»> =
    sortedWith(compareBy<«name»> { it.status.ordinal }.thenBy { it.title.lowercase() })
''', pkg=pkg, name=e.name, params="\n".join(params), empty="\n".join(empty), status=e.status, id=e.id, display=display)
        out.text("%s/model/%s.kt" % (m.src, e.name), with_defect(tidy(text), r, m, e.name), "main-kotlin")
        m.classes += [(pkg + ".model", e.name), (pkg + ".model", e.id), (pkg + ".model", e.status)]

        text = fill('''
package «pkg».repository

import «pkg».model.«name»
import «pkg».model.«id»
import kotlinx.coroutines.flow.Flow

interface «repo» {
    fun observeAll(): Flow<List<«name»>>

    fun observe(id: «id»): Flow<«name»?>

    suspend fun refresh(force: Boolean = false): Result<Unit>

    suspend fun save(item: «name»)

    suspend fun delete(id: «id»)
}
''', pkg=pkg, name=e.name, id=e.id, repo=e.repo)
        out.text("%s/repository/%s.kt" % (m.src, e.repo), tidy(text), "main-kotlin")
        m.classes.append((pkg + ".repository", e.repo))

        text = fill('''
package «pkg».usecase

import «pkg».model.«name»
import «pkg».model.activeOnly
import «pkg».model.sortedForDisplay
import «pkg».repository.«repo»
import javax.inject.Inject
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map

class «uc» @Inject constructor(
    private val repository: «repo»,
) {
    operator fun invoke(query: String = ""): Flow<List<«name»>> =
        repository
            .observeAll()
            .map { items ->
                items.activeOnly().filter { query.isBlank() || it.title.contains(query, ignoreCase = true) }
            }.map { it.sortedForDisplay() }
            .distinctUntilChanged()
}
''', pkg=pkg, name=e.name, repo=e.repo, uc=e.observe_uc)
        out.text("%s/usecase/%s.kt" % (m.src, e.observe_uc), with_defect(tidy(text), r, m, e.observe_uc), "main-kotlin")
        reg_inject(m, pkg + ".usecase", e.observe_uc, [("repository", e.repo, pkg + ".repository." + e.repo)])

        text = fill('''
package «pkg».usecase

import «pkg».«base»Error
import «pkg».model.«name»
import «pkg».model.«id»
import «pkg».repository.«repo»
import javax.inject.Inject
import kotlinx.coroutines.flow.first

class «uc» @Inject constructor(
    private val repository: «repo»,
) {
    suspend operator fun invoke(id: String): Result<«name»> {
        if (id.isBlank() || id.length > «id».MAX_LENGTH) {
            return Result.failure(«base»Error.Invalid("bad id '$id'"))
        }
        val item = repository.observe(«id»(id)).first()
        return item?.let { Result.success(it) } ?: Result.failure(«base»Error.NotFound(id))
    }
}
''', pkg=pkg, name=e.name, repo=e.repo, uc=e.get_uc, id=e.id, base=base)
        out.text("%s/usecase/%s.kt" % (m.src, e.get_uc), with_defect(tidy(text), r, m, e.get_uc), "main-kotlin")
        reg_inject(m, pkg + ".usecase", e.get_uc, [("repository", e.repo, pkg + ".repository." + e.repo)])

        text = fill('''
package «pkg».usecase

import «pkg».«base»Error
import «pkg».model.«name»
import «pkg».model.«status»
import «pkg».repository.«repo»
import javax.inject.Inject

class «uc» @Inject constructor(
    private val repository: «repo»,
) {
    suspend operator fun invoke(item: «name», archive: Boolean = false): Result<«name»> {
        val title = item.title.trim()
        val updated =
            when {
                title.isEmpty() -> return Result.failure(«base»Error.Invalid("title is empty"))
                archive -> item.copy(title = title, status = «status».ARCHIVED)
                item.status == «status».DRAFT -> item.copy(title = title, status = «status».ACTIVE)
                else -> item.copy(title = title)
            }
        repository.save(updated)
        return Result.success(updated)
    }
}
''', pkg=pkg, name=e.name, repo=e.repo, uc=e.update_uc, status=e.status, base=base)
        out.text("%s/usecase/%s.kt" % (m.src, e.update_uc), with_defect(tidy(text), r, m, e.update_uc), "main-kotlin")
        reg_inject(m, pkg + ".usecase", e.update_uc, [("repository", e.repo, pkg + ".repository." + e.repo)])

        text = fill('''
package «pkg».usecase

import «pkg».repository.«repo»
import «cpkg».DispatcherProvider
import javax.inject.Inject
import kotlinx.coroutines.withContext

class «uc» @Inject constructor(
    private val repository: «repo»,
    private val dispatchers: DispatcherProvider,
) {
    suspend operator fun invoke(force: Boolean = false): Result<Unit> =
        withContext(dispatchers.io) {
            repository.refresh(force)
        }
}
''', pkg=pkg, repo=e.repo, uc=e.refresh_uc, cpkg=BASE_PKG + ".core.common")
        out.text("%s/usecase/%s.kt" % (m.src, e.refresh_uc), tidy(text), "main-kotlin")
        reg_inject(m, pkg + ".usecase", e.refresh_uc, [("repository", e.repo, pkg + ".repository." + e.repo),
                                                       ("dispatchers", "DispatcherProvider", BASE_PKG + ".core.common.DispatcherProvider")])

    text = fill('''
package «pkg»

sealed class «base»Error(message: String) : Exception(message) {
    class NotFound(val id: String) : «base»Error("no «name» with id $id")

    class Invalid(val reason: String) : «base»Error("invalid «name»: $reason")

    class Unexpected(cause: Throwable) : «base»Error(cause.message ?: "unexpected «name» failure")
}
''', pkg=pkg, base=base, name=m.name)
    out.text("%s/%sError.kt" % (m.src, base), tidy(text), "main-kotlin")
    lines = []
    for e in m.entities:
        lines.append(fill('''
fun «name».matches(query: String): Boolean =
    query.isBlank() ||
        title.contains(query, ignoreCase = true) ||
        id.value.equals(query, ignoreCase = true)

fun «name».describe(): String =
    when (status) {
        «status».DRAFT -> "Draft: $title"
        «status».ACTIVE -> title
        «status».ARCHIVED -> "$title (archived)"
    }
''', name=e.name, status=e.status))
    imps = ["%s.model.%s" % (pkg, e.name) for e in m.entities] + ["%s.model.%s" % (pkg, e.status) for e in m.entities]
    text = "package %s\n\n%s\n%s" % (pkg, imports(imps), "".join(lines))
    out.text("%s/%sValidators.kt" % (m.src, base), with_defect(tidy(text), r, m, base + "Validators"), "main-kotlin")
    # A use case across domains, when this one depends on another.
    other = next((d for d in m.dep_mods("domain") if d.entities), None)
    if other is not None and m.entities:
        e, o = m.entities[0], other.entities[0]
        text = fill('''
package «pkg».usecase

import «opkg».model.«oname»
import «opkg».repository.«orepo»
import «pkg».model.«name»
import «pkg».repository.«repo»
import javax.inject.Inject
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.combine

data class «name»With«oname»(
    val item: «name»,
    val related: List<«oname»>,
)

class Observe«name»With«oname»UseCase @Inject constructor(
    private val repository: «repo»,
    private val otherRepository: «orepo»,
) {
    operator fun invoke(): Flow<List<«name»With«oname»>> =
        combine(repository.observeAll(), otherRepository.observeAll()) { items, others ->
            items.map { item ->
                «name»With«oname»(item, others.filter { it.title.startsWith(item.title.take(1)) })
            }
        }
}
''', pkg=pkg, opkg=other.pkg, oname=o.name, orepo=o.repo, name=e.name, repo=e.repo)
        out.text("%s/usecase/Observe%sWith%sUseCase.kt" % (m.src, e.name, o.name), tidy(text), "main-kotlin")
        reg_inject(m, pkg + ".usecase", "Observe%sWith%sUseCase" % (e.name, o.name),
                   [("repository", e.repo, pkg + ".repository." + e.repo), ("otherRepository", o.repo, other.pkg + ".repository." + o.repo)])

    # Tests
    for e in m.entities:
        text = fill('''
package «pkg».usecase

import app.cash.turbine.test
import «pkg».model.«name»
import «pkg».model.«id»
import «pkg».model.«status»
import «pkg».repository.«repo»
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class «uc»Test {
    private val repository = Fake«repo»()
    private val useCase = «uc»(repository)

    @Test
    fun `only active items are emitted, sorted`() =
        runTest {
            repository.items.value =
                listOf(
                    sample("b", «status».ACTIVE),
                    sample("a", «status».ACTIVE),
                    sample("c", «status».ARCHIVED),
                )
            useCase().test {
                assertEquals(listOf("a", "b"), awaitItem().map { it.title })
            }
        }

    @Test
    fun `query filters by title`() =
        runTest {
            repository.items.value = listOf(sample("apple", «status».ACTIVE), sample("pear", «status».ACTIVE))
            useCase("app").test {
                val items = awaitItem()
                assertEquals(1, items.size)
                assertTrue(items.single().title.startsWith("app"))
            }
        }

    private fun sample(
        title: String,
        status: «status»,
    ): «name» = «name».EMPTY.copy(id = «id»(title), title = title, status = status)

    private class Fake«repo» : «repo» {
        val items = MutableStateFlow<List<«name»>>(emptyList())

        override fun observeAll(): Flow<List<«name»>> = items

        override fun observe(id: «id»): Flow<«name»?> = items.map { list -> list.firstOrNull { it.id == id } }

        override suspend fun refresh(force: Boolean): Result<Unit> = Result.success(Unit)

        override suspend fun save(item: «name») {
            items.value = items.value.filterNot { it.id == item.id } + item
        }

        override suspend fun delete(id: «id») {
            items.value = items.value.filterNot { it.id == id }
        }
    }
}
''', pkg=pkg, name=e.name, id=e.id, status=e.status, repo=e.repo, uc=e.observe_uc)
        out.text("%s/usecase/%sTest.kt" % (m.test_src, e.observe_uc), tidy(text), "test-kotlin")
    if m.entities:
        e = m.entities[0]
        text = fill('''
package «pkg»

import «pkg».model.«name»
import «pkg».model.«id»
import «pkg».model.«status»
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class «base»ValidatorsTest {
    @Test
    fun matchesIgnoresCase() {
        val item = «name».EMPTY.copy(id = «id»("x1"), title = "Hello")
        assertTrue(item.matches("hel"))
        assertTrue(item.matches("X1"))
        assertFalse(item.matches("zzz"))
    }

    @Test
    fun describeArchived() {
        val item = «name».EMPTY.copy(title = "Old", status = «status».ARCHIVED)
        assertEquals("Old (archived)", item.describe())
    }
}
''', pkg=pkg, name=e.name, id=e.id, status=e.status, base=base)
        out.text("%s/%sValidatorsTest.kt" % (m.test_src, base), tidy(text), "test-kotlin")


def reg_inject(m, pkg, name, params, scope=None, kind="class"):
    m.inject.append({"pkg": pkg, "name": name, "params": params, "scope": scope, "kind": kind})
    m.classes.append((pkg, name))


# --------------------------------------------------------------------------------------------
# Kotlin: core
# --------------------------------------------------------------------------------------------

def gen_core(m, out, reg):
    r = random.Random("src:" + m.rng_seed)
    pkg = m.pkg
    base = camel(m.name)
    if m.name == "common":
        files = {
            "DispatcherProvider.kt": '''
package «pkg»

import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers

interface DispatcherProvider {
    val main: CoroutineDispatcher
    val io: CoroutineDispatcher
    val default: CoroutineDispatcher
}

@Suppress("InjectDispatcher")
@Singleton
class DefaultDispatcherProvider @Inject constructor() : DispatcherProvider {
    override val main: CoroutineDispatcher = Dispatchers.Main
    override val io: CoroutineDispatcher = Dispatchers.IO
    override val default: CoroutineDispatcher = Dispatchers.Default
}
''',
            "Qualifiers.kt": '''
package «pkg»

import javax.inject.Qualifier

@Qualifier
@Retention(AnnotationRetention.BINARY)
annotation class ApplicationScope

@Qualifier
@Retention(AnnotationRetention.BINARY)
annotation class IoDispatcher

@Qualifier
@Retention(AnnotationRetention.BINARY)
annotation class BaseUrl
''',
            "AppInitializer.kt": '''
package «pkg»

/** Something to run once when the process starts; contributed with `@IntoSet`. */
interface AppInitializer {
    val priority: Int
        get() = 0

    fun initialize()
}
''',
            "Results.kt": '''
package «pkg»

import kotlin.coroutines.cancellation.CancellationException

/** runCatching that does not swallow cancellation. */
inline fun <T> runCatchingCancellable(block: () -> T): Result<T> =
    try {
        Result.success(block())
    } catch (e: CancellationException) {
        throw e
    } catch (
        @Suppress("TooGenericExceptionCaught") e: Exception,
    ) {
        Result.failure(e)
    }

inline fun <T, R> Result<T>.flatMap(transform: (T) -> Result<R>): Result<R> = fold(onSuccess = transform, onFailure = { Result.failure(it) })

fun <T> Result<T>.orDefault(default: T): T = getOrElse { default }
''',
            "Clock.kt": '''
package «pkg»

import javax.inject.Inject

fun interface Clock {
    fun nowMillis(): Long
}

class SystemClock @Inject constructor() : Clock {
    override fun nowMillis(): Long = System.currentTimeMillis()
}
''',
            "Strings.kt": '''
package «pkg»

fun String.ellipsize(max: Int): String = if (length <= max) this else take(max - 1) + "…"

fun String?.orPlaceholder(placeholder: String = "—"): String = this?.takeIf { it.isNotBlank() } ?: placeholder

fun CharSequence.wordCount(): Int = split(' ', '\\n', '\\t').count { it.isNotBlank() }

fun <K, V> Map<K, V>.describe(): String = entries.joinToString(prefix = "{", postfix = "}") { (k, v) -> "$k=$v" }
''',
        }
        for fname, tpl in files.items():
            out.text("%s/%s" % (m.src, fname), tidy(fill(tpl, pkg=pkg)), "main-kotlin")
            m.classes.append((pkg, fname[:-3]))
        reg_inject(m, pkg, "DefaultDispatcherProvider", [], scope="Singleton")
        reg_inject(m, pkg, "SystemClock", [])
    if m.name == "navigation":
        text = fill('''
package «pkg»

import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder

/** A feature's navigation graph, contributed to the app with `@IntoSet`. */
interface FeatureEntry {
    val route: String

    fun NavGraphBuilder.register(navController: NavController)
}

/** Routes with arguments: `detail/{id}` filled in as `detail/42`. */
fun String.withArgs(vararg args: Pair<String, String>): String = args.fold(this) { acc, (k, v) -> acc.replace("{$k}", v) }
''', pkg=pkg)
        out.text("%s/FeatureEntry.kt" % m.src, tidy(text), "main-kotlin")
        m.classes.append((pkg, "FeatureEntry"))
    if m.name == "analytics":
        text = fill('''
package «pkg»

import javax.inject.Inject
import javax.inject.Singleton

interface AnalyticsTracker {
    fun track(event: String, properties: Map<String, Any?> = emptyMap())

    fun screen(name: String) = track("screen_view", mapOf("name" to name))
}

@Singleton
class LoggingAnalyticsTracker @Inject constructor() : AnalyticsTracker {
    private val buffer = ArrayDeque<String>()

    override fun track(event: String, properties: Map<String, Any?>) {
        if (buffer.size >= MAX_BUFFER) buffer.removeFirst()
        buffer.addLast("$event ${properties.entries.joinToString { "${it.key}=${it.value}" }}")
    }

    private companion object {
        const val MAX_BUFFER = 200
    }
}
''', pkg=pkg)
        out.text("%s/AnalyticsTracker.kt" % m.src, tidy(text), "main-kotlin")
        reg_inject(m, pkg, "LoggingAnalyticsTracker", [], scope="Singleton")
    if m.name == "designsystem":
        text = fill('''
package «pkg»

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

@Immutable
data class Spacing(
    val small: Dp = 4.dp,
    val medium: Dp = 8.dp,
    val large: Dp = 16.dp,
    val extraLarge: Dp = 24.dp,
)

val LocalSpacing = staticCompositionLocalOf { Spacing() }

private val LightColors =
    lightColorScheme(
        primary = Color(0xFF3F51B5),
        secondary = Color(0xFF009688),
        tertiary = Color(0xFFFF9800),
    )

private val DarkColors =
    darkColorScheme(
        primary = Color(0xFF9FA8DA),
        secondary = Color(0xFF80CBC4),
        tertiary = Color(0xFFFFCC80),
    )

@Composable
fun SynthTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    CompositionLocalProvider(LocalSpacing provides Spacing()) {
        MaterialTheme(colorScheme = if (darkTheme) DarkColors else LightColors, content = content)
    }
}
''', pkg=pkg)
        out.text("%s/SynthTheme.kt" % m.src, tidy(text), "main-kotlin")
    if m.name == "ui":
        text = fill('''
package «pkg»

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable
fun LoadingIndicator(modifier: Modifier = Modifier) {
    Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator()
    }
}

@Composable
fun ErrorState(
    message: String,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    retryLabel: String = "Retry",
) {
    Column(
        modifier = modifier.fillMaxSize().padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(text = message, style = MaterialTheme.typography.bodyLarge)
        Button(onClick = onRetry) { Text(text = retryLabel) }
    }
}

@Composable
fun EmptyState(
    message: String,
    modifier: Modifier = Modifier,
) {
    Box(modifier = modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
        Text(text = message, style = MaterialTheme.typography.bodyMedium)
    }
}
''', pkg=pkg)
        out.text("%s/States.kt" % m.src, tidy(text), "main-kotlin")
    if m.name == "testing":
        text = fill('''
package «pkg»

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestDispatcher
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.rules.TestWatcher
import org.junit.runner.Description

@OptIn(ExperimentalCoroutinesApi::class)
class MainDispatcherRule(
    val dispatcher: TestDispatcher = UnconfinedTestDispatcher(),
) : TestWatcher() {
    override fun starting(description: Description) {
        Dispatchers.setMain(dispatcher)
    }

    override fun finished(description: Description) {
        Dispatchers.resetMain()
    }
}
''', pkg=pkg)
        out.text("%s/MainDispatcherRule.kt" % m.src, tidy(text), "main-kotlin")

    # The bulk of a core module: managers (interface + @Singleton impl), extensions, a composable.
    for u in range(m.units):
        stem = base + cap(r.choice(WORDS)) + ["Manager", "Store", "Helper", "Controller", "Registry", "Policy"][u % 6]
        if (pkg, stem) in m.classes:
            stem += str(u)
        iface = stem
        impl = "Default" + stem
        params = []
        ctor = ")"
        use_ctx = ""
        if m.android and m.hilt and u % 3 == 0:
            ctor = "\n    @ApplicationContext private val context: Context,\n)"
            use_ctx = " in ${context.packageName}"
            params.append(("context", "Context", "android.content.Context"))
        imps = ["javax.inject.Inject", "javax.inject.Singleton", "kotlinx.coroutines.flow.MutableStateFlow",
                "kotlinx.coroutines.flow.StateFlow", "kotlinx.coroutines.flow.asStateFlow", "kotlinx.coroutines.flow.update"]
        if use_ctx:
            imps += ["android.content.Context", "dagger.hilt.android.qualifiers.ApplicationContext"]
        text = fill('''
package «pkg»

«imports»

interface «iface» {
    val state: StateFlow<Map<String, Int>>

    fun record(key: String, delta: Int = 1)

    fun reset(key: String? = null)
}

@Singleton
class «impl» @Inject constructor(«ctor» : «iface» {
    private val values = MutableStateFlow<Map<String, Int>>(emptyMap())
    override val state: StateFlow<Map<String, Int>> = values.asStateFlow()

    override fun record(key: String, delta: Int) {
        require(key.isNotBlank()) { "key must not be blank«use_ctx»" }
        values.update { current -> current + (key to (current[key] ?: 0) + delta) }
    }

    override fun reset(key: String?) {
        values.update { current ->
            when (key) {
                null -> emptyMap()
                else -> current - key
            }
        }
    }
}
''', pkg=pkg, imports=imports(imps), iface=iface, impl=impl, ctor=ctor, use_ctx=use_ctx)
        out.text("%s/%s.kt" % (m.src, stem), with_defect(tidy(text), r, m, stem), "main-kotlin")
        m.classes.append((pkg, iface))
        reg_inject(m, pkg, impl, params, scope="Singleton")
        if m.hilt:
            m.core_bindings = getattr(m, "core_bindings", []) + [(iface, impl)]
        ext = base + cap(WORDS[(u * 7) % len(WORDS)]) + "Extensions"
        text = fill('''
package «pkg».ext

inline fun <T> Iterable<T>.sumOfLong(selector: (T) -> Long): Long = fold(0L) { acc, t -> acc + selector(t) }

fun <T> List<T>.chunkedPairs(): List<Pair<T, T?>> = chunked(2) { it[0] to it.getOrNull(1) }

fun Int.clampTo(range: IntRange): Int = coerceIn(range.first, range.last)

fun «name»Label(count: Int, singular: String, plural: String = singular + "s"): String =
    when (count) {
        0 -> "no $plural"
        1 -> "one $singular"
        else -> "$count $plural"
    }

fun <T : Comparable<T>> MutableList<T>.insertSorted(value: T) {
    val index = binarySearch(value).let { if (it < 0) -it - 1 else it }
    add(index, value)
}
''', pkg=pkg, name=low(ext))
        if u % 2 == 0:
            out.text("%s/ext/%s.kt" % (m.src, ext), with_defect(tidy(text), r, m, ext), "main-kotlin")
        if m.compose and u % 2 == 1:
            comp = base + cap(WORDS[(u * 5) % len(WORDS)]) + "Chip"
            text = fill('''
package «pkg».component

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp

@Composable
fun «comp»(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var clicks by remember { mutableIntStateOf(0) }
    AssistChip(
        onClick = {
            clicks++
            onClick()
        },
        label = { Text(text = if (clicks > 0) "$label ($clicks)" else label) },
        modifier = modifier.padding(horizontal = 4.dp),
    )
}

@Preview
@Composable
private fun «comp»Preview() {
    «comp»(label = "Preview", onClick = {})
}
''', pkg=pkg, comp=comp)
            out.text("%s/component/%s.kt" % (m.src, comp), with_defect(tidy(text), r, m, comp), "main-kotlin")
    if m.hilt and getattr(m, "core_bindings", None):
        lines = []
        for iface, impl in m.core_bindings:
            lines += ["    @Binds", "    abstract fun bind%s(impl: %s): %s" % (iface, impl, iface), ""]
        text = fill('''
package «pkg».di

«imports»

@Module
@InstallIn(SingletonComponent::class)
abstract class «base»Module {
«binds»
}
''', pkg=pkg, base=base, binds="\n".join(lines).rstrip(),
            imports=imports(["dagger.Binds", "dagger.Module", "dagger.hilt.InstallIn", "dagger.hilt.components.SingletonComponent"]
                            + ["%s.%s" % (pkg, x) for b in m.core_bindings for x in b]))
        out.text("%s/di/%sModule.kt" % (m.src, base), tidy(text), "main-kotlin")
        m.dagger_modules.append((pkg + ".di", base + "Module", "SingletonComponent", [], False))
    if m.name == "common" and m.hilt is False:
        pass
    if "gen-src" in m.extras:
        gen_wire(m, out, r)
    if "generated-pkg" in m.extras:
        gen_imagevectors(m, out, r)
    # Tests
    for u in range(max(1, m.units // 3)):
        name = base + "Test%d" % u
        text = fill('''
package «pkg»

import org.junit.Assert.assertEquals
import org.junit.Test

class «name» {
    @Test
    fun `labels pluralise`() {
        assertEquals("no items", label(0))
        assertEquals("one item", label(1))
        assertEquals("3 items", label(3))
    }

    private fun label(count: Int): String =
        when (count) {
            0 -> "no items"
            1 -> "one item"
            else -> "$count items"
        }
}
''', pkg=pkg, name=name)
        out.text("%s/%s.kt" % (m.test_src, name), tidy(text), "test-kotlin")


def gen_wire(m, out, r):
    """Checked-in protobuf (Wire) output under src/main/gen: reported by nothing, as detekt and ktlint
    are told to skip **/gen/** and lint reads it like any source."""
    pkg = m.pkg + ".wire"
    for i in range(12 + m.units):
        name = "Proto%s%d" % (cap(WORDS[i % len(WORDS)]), i)
        fields = []
        for j in range(4 + i % 5):
            fields.append(("field%d" % j, ["String", "Long", "Int", "Boolean"][j % 4], j + 1))
        props = "\n".join(
            '    @field:WireField(tag = %d, adapter = "com.squareup.wire.ProtoAdapter#%s", label = WireField.Label.OMIT_IDENTITY)\n'
            "    @JvmField\n    val %s: %s = %s," % (tag, t.upper(), n, t, DEFAULTS[t]) for n, t, tag in fields)
        size = " + ".join("ProtoAdapter.%s.encodedSizeWithTag(%d, value.%s)" % (t.upper(), tag, n) for n, t, tag in fields)
        text = fill('''
// Code generated by Wire protocol buffer compiler, do not edit.
// Source: synth.«pkgtail».«name» in synth/«lname».proto
@file:Suppress("DEPRECATION")

package «pkg»

import com.squareup.wire.FieldEncoding
import com.squareup.wire.Message
import com.squareup.wire.ProtoAdapter
import com.squareup.wire.ProtoReader
import com.squareup.wire.ProtoWriter
import com.squareup.wire.Syntax.PROTO_3
import com.squareup.wire.WireField
import okio.ByteString

public class «name»(
«props»
    unknownFields: ByteString = ByteString.EMPTY,
) : Message<«name», Nothing>(ADAPTER, unknownFields) {
    override fun newBuilder(): Nothing = throw AssertionError("Builders are deprecated and only available in a javaInterop build")

    override fun hashCode(): Int {
        var result = super.hashCode
        if (result == 0) {
            result = unknownFields.hashCode()
            result = result * 37 + «first».hashCode()
            super.hashCode = result
        }
        return result
    }

    public companion object {
        @JvmField
        public val ADAPTER: ProtoAdapter<«name»> =
            object : ProtoAdapter<«name»>(FieldEncoding.LENGTH_DELIMITED, «name»::class, "type.googleapis.com/synth.«name»", PROTO_3, null, "synth/«lname».proto") {
                override fun encodedSize(value: «name»): Int = value.unknownFields.size + «size»

                override fun encode(writer: ProtoWriter, value: «name») {
                    writer.writeBytes(value.unknownFields)
                }

                override fun decode(reader: ProtoReader): «name» {
                    val unknownFields = reader.forEachTag { tag -> reader.readUnknownField(tag) }
                    return «name»(unknownFields = unknownFields)
                }

                override fun redact(value: «name»): «name» = value.copy(unknownFields = ByteString.EMPTY)
            }

        private const val serialVersionUID: Long = 0L
    }
}
''', pkg=pkg, pkgtail=m.name, name=name, lname=name.lower(), props=props, first=fields[0][0], size=size)
        out.text("%s/src/main/gen/%s/%s.kt" % (m.dir, pkg.replace(".", "/"), name), tidy(text), "src-generated-kotlin")


def gen_imagevectors(m, out, r):
    """svg2compose-style icons under a `generated` package: detekt's **/generated/** exclude."""
    pkg = m.pkg + ".generated"
    for i in range(20 + m.units):
        name = "Synth%sIcon%d" % (cap(WORDS[i % len(WORDS)]), i)
        path = "\n".join("                moveTo(%d.0f, %d.5f)\n                lineTo(%d.25f, %d.75f)\n                curveTo(%d.0f, %d.0f, %d.5f, %d.5f, %d.0f, %d.0f)"
                         % (r.randint(0, 24), r.randint(0, 24), r.randint(0, 24), r.randint(0, 24), r.randint(0, 24),
                            r.randint(0, 24), r.randint(0, 24), r.randint(0, 24), r.randint(0, 24), r.randint(0, 24)) for _ in range(6))
        text = fill('''
package «pkg»

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

public val «name»: ImageVector
    get() {
        if (_«lname» != null) return _«lname»!!
        _«lname» = ImageVector.Builder(name = "«name»", defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 24f, viewportHeight = 24f).apply {
            path(fill = SolidColor(Color(0xFF1C1B1F)), strokeLineWidth = 0f) {
«path»
                close()
            }
        }.build()
        return _«lname»!!
    }

private var _«lname»: ImageVector? = null
''', pkg=pkg, name=name, lname=low(name), path=path)
        out.text("%s/generated/%s.kt" % (m.src, name), tidy(text), "src-generated-kotlin")


# --------------------------------------------------------------------------------------------
# Kotlin: data (Room, Moshi, API, repositories, Hilt module, worker)
# --------------------------------------------------------------------------------------------

def gen_data(m, out, reg):
    r = random.Random("src:" + m.rng_seed)
    pkg = m.pkg
    dpkg = m.domain.pkg
    base = camel(m.name)
    db = base + "Database"
    for e in m.entities:
        ent = e.name + "Entity"
        cols = ["    @PrimaryKey @ColumnInfo(name = \"id\") val id: String,", "    @ColumnInfo(name = \"status\") val status: String,"] + \
               ["    @ColumnInfo(name = \"%s\") val %s: %s," % (snake(n), n, t) for n, t in e.fields]
        text = fill('''
package «pkg».local

import androidx.room.ColumnInfo
import androidx.room.Entity
import androidx.room.Index
import androidx.room.PrimaryKey

@Entity(
    tableName = "«table»",
    indices = [Index(value = ["updated_at"])],
)
data class «ent»(
«cols»
)
''', pkg=pkg, table=e.table, ent=ent, cols="\n".join(cols))
        out.text("%s/local/%s.kt" % (m.src, ent), with_defect(tidy(text), r, m, ent), "main-kotlin")
        m.classes.append((pkg + ".local", ent))
        dao = e.name + "Dao"
        text = fill('''
package «pkg».local

import androidx.room.Dao
import androidx.room.Query
import androidx.room.Upsert
import kotlinx.coroutines.flow.Flow

@Dao
interface «dao» {
    @Query("SELECT * FROM «table» ORDER BY updated_at DESC")
    fun observeAll(): Flow<List<«ent»>>

    @Query("SELECT * FROM «table» WHERE id = :id LIMIT 1")
    fun observe(id: String): Flow<«ent»?>

    @Upsert
    suspend fun upsert(item: «ent»)

    @Upsert
    suspend fun upsertAll(items: List<«ent»>)

    @Query("DELETE FROM «table» WHERE id = :id")
    suspend fun delete(id: String)

    @Query("SELECT COUNT(*) FROM «table»")
    suspend fun count(): Int
}
''', pkg=pkg, dao=dao, table=e.table, ent=ent)
        out.text("%s/local/%s.kt" % (m.src, dao), tidy(text), "main-kotlin")
        m.classes.append((pkg + ".local", dao))
        m.daos.append((pkg + ".local", dao, ent, e))
        dto = e.name + "Dto"
        props = ["    @Json(name = \"id\") val id: String,", "    @Json(name = \"status\") val status: String? = null,"] + \
                ["    @Json(name = \"%s\") val %s: %s%s," % (snake(n), n, t if t.endswith("?") else t,
                                                          " = " + DEFAULTS[t] if t != "String" else "") for n, t in e.fields]
        text = fill('''
package «pkg».remote

import com.squareup.moshi.Json
import com.squareup.moshi.JsonClass

@JsonClass(generateAdapter = true)
data class «dto»(
«props»
)
''', pkg=pkg, dto=dto, props="\n".join(props))
        out.text("%s/remote/%s.kt" % (m.src, dto), tidy(text), "main-kotlin")
        m.classes.append((pkg + ".remote", dto))
        m.dtos.append((pkg + ".remote", dto, e))
        api = e.name + "Api"
        path = "v1/%s/%s" % (m.name, snake(e.name).replace("_", "-"))
        text = fill('''
package «pkg».remote

import retrofit2.http.Body
import retrofit2.http.DELETE
import retrofit2.http.GET
import retrofit2.http.PUT
import retrofit2.http.Path
import retrofit2.http.Query

interface «api» {
    @GET("«path»")
    suspend fun fetchAll(
        @Query("page") page: Int = 0,
        @Query("updated_since") updatedSince: Long? = null,
    ): List<«dto»>

    @GET("«path»/{id}")
    suspend fun fetch(@Path("id") id: String): «dto»

    @PUT("«path»/{id}")
    suspend fun put(
        @Path("id") id: String,
        @Body body: «dto»,
    ): «dto»

    @DELETE("«path»/{id}")
    suspend fun delete(@Path("id") id: String)
}
''', pkg=pkg, api=api, dto=dto, path=path)
        out.text("%s/remote/%s.kt" % (m.src, api), tidy(text), "main-kotlin")
        m.classes.append((pkg + ".remote", api))
        mapper = e.name + "Mapper"
        to_dom = ["            id = %s(entity.id)," % e.id, "            status = %s.fromWire(entity.status)," % e.status] + \
                 ["            %s = entity.%s," % (n, n) for n, _ in e.fields]
        to_ent = ["            id = item.id.value,", "            status = item.status.wireName,"] + \
                 ["            %s = item.%s," % (n, n) for n, _ in e.fields]
        from_dto = ["            id = dto.id,", "            status = dto.status ?: %s.DRAFT.wireName," % e.status] + \
                   ["            %s = dto.%s," % (n, n) for n, _ in e.fields]
        text = fill('''
package «pkg».mapper

import «dpkg».model.«name»
import «dpkg».model.«id»
import «dpkg».model.«status»
import «pkg».local.«ent»
import «pkg».remote.«dto»
import javax.inject.Inject

class «mapper» @Inject constructor() {
    fun toDomain(entity: «ent»): «name» =
        «name»(
«to_dom»
        )

    fun toEntity(item: «name»): «ent» =
        «ent»(
«to_ent»
        )

    fun fromDto(dto: «dto»): «ent» =
        «ent»(
«from_dto»
        )
}
''', pkg=pkg, dpkg=dpkg, name=e.name, id=e.id, status=e.status, ent=ent, dto=dto, mapper=mapper,
                    to_dom="\n".join(to_dom), to_ent="\n".join(to_ent), from_dto="\n".join(from_dto))
        out.text("%s/mapper/%s.kt" % (m.src, mapper), with_defect(tidy(text), r, m, mapper), "main-kotlin")
        reg_inject(m, pkg + ".mapper", mapper, [])
        impl = e.repo + "Impl"
        text = fill('''
package «pkg».repository

import «cpkg».DispatcherProvider
import «cpkg».runCatchingCancellable
import «dpkg».model.«name»
import «dpkg».model.«id»
import «dpkg».repository.«repo»
import «pkg».local.«dao»
import «pkg».mapper.«mapper»
import «pkg».remote.«api»
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.withContext

@Singleton
class «impl» @Inject constructor(
    private val dao: «dao»,
    private val api: «api»,
    private val mapper: «mapper»,
    private val dispatchers: DispatcherProvider,
) : «repo» {
    override fun observeAll(): Flow<List<«name»>> =
        dao
            .observeAll()
            .map { list -> list.map(mapper::toDomain) }
            .flowOn(dispatchers.io)

    override fun observe(id: «id»): Flow<«name»?> = dao.observe(id.value).map { it?.let(mapper::toDomain) }

    override suspend fun refresh(force: Boolean): Result<Unit> =
        withContext(dispatchers.io) {
            runCatchingCancellable {
                if (force || dao.count() == 0) {
                    val remote = api.fetchAll()
                    dao.upsertAll(remote.map(mapper::fromDto))
                }
            }
        }

    override suspend fun save(item: «name») {
        withContext(dispatchers.io) {
            dao.upsert(mapper.toEntity(item))
        }
    }

    override suspend fun delete(id: «id») {
        withContext(dispatchers.io) {
            api.delete(id.value)
            dao.delete(id.value)
        }
    }
}
''', pkg=pkg, dpkg=dpkg, cpkg=BASE_PKG + ".core.common", name=e.name, id=e.id, repo=e.repo, dao=dao, api=api, mapper=mapper, impl=impl)
        out.text("%s/repository/%s.kt" % (m.src, impl), with_defect(tidy(text), r, m, impl), "main-kotlin")
        reg_inject(m, pkg + ".repository", impl, [("dao", dao, pkg + ".local." + dao), ("api", api, pkg + ".remote." + api),
                                                 ("mapper", mapper, pkg + ".mapper." + mapper),
                                                 ("dispatchers", "DispatcherProvider", BASE_PKG + ".core.common.DispatcherProvider")], scope="Singleton")
    # Database
    ents = "\n".join("        %sEntity::class," % e.name for e in m.entities)
    version = r.randint(1, 6)
    daos = "\n\n".join("    abstract fun %sDao(): %sDao" % (e.var, e.name) for e in m.entities)
    text = fill('''
package «pkg».local

import androidx.room.Database
import androidx.room.RoomDatabase

@Database(
    entities = [
«ents»
    ],
    version = «version»,
    exportSchema = true,
)
abstract class «db» : RoomDatabase() {
«daos»
}
''', pkg=pkg, ents=ents, db=db, daos=daos, version=version)
    out.text("%s/local/%s.kt" % (m.src, db), tidy(text), "main-kotlin")
    # Room's exported schemas, committed beside the module (room { schemaDirectory(...) }).
    for v in range(1, version + 1):
        schema = {"formatVersion": 1, "database": {"version": v, "identityHash": "%032x" % (hash_str("%s%d" % (db, v)) % (1 << 128)),
                  "entities": [{"tableName": e.table, "createSql": "CREATE TABLE IF NOT EXISTS `${TABLE_NAME}` (`id` TEXT NOT NULL, PRIMARY KEY(`id`))",
                                "fields": [{"fieldPath": n, "columnName": snake(n), "affinity": SQL_TYPES[t], "notNull": not t.endswith("?")}
                                           for n, t in [("id", "String"), ("status", "String")] + e.fields],
                                "primaryKey": {"autoGenerate": False, "columnNames": ["id"]}} for e in m.entities[:max(1, len(m.entities) - version + v)]]}}
        out.text("%s/schemas/%s.local.%s/%d.json" % (m.dir, pkg, db, v), json.dumps(schema, indent=2) + "\n", "room-schemas")
    m.classes.append((pkg + ".local", db))
    m.dbs.append((pkg + ".local", db, m.entities))
    # Hilt module
    binds = []
    provides = []
    imps = ["android.content.Context", "androidx.room.Room", "dagger.Binds", "dagger.Module", "dagger.Provides",
            "dagger.hilt.InstallIn", "dagger.hilt.android.qualifiers.ApplicationContext", "dagger.hilt.components.SingletonComponent",
            "dagger.multibindings.IntoSet", "javax.inject.Singleton", "retrofit2.Retrofit", BASE_PKG + ".core.common.AppInitializer",
            pkg + ".local." + db, pkg + ".sync." + base + "SyncInitializer"]
    for e in m.entities:
        binds += ["    @Binds", "    abstract fun bind%s(impl: %sImpl): %s" % (e.repo, e.repo, e.repo), ""]
        imps += [m.domain.pkg + ".repository." + e.repo, pkg + ".repository." + e.repo + "Impl",
                 pkg + ".local." + e.name + "Dao", pkg + ".remote." + e.name + "Api"]
    binds += ["    @Binds", "    @IntoSet", "    abstract fun bindSyncInitializer(impl: %sSyncInitializer): AppInitializer" % base]
    provides += ["        @Provides", "        @Singleton",
                 "        fun provideDatabase(",
                 "            @ApplicationContext context: Context,",
                 "        ): %s =" % db,
                 "            Room",
                 "                .databaseBuilder(context, %s::class.java, \"%s.db\")" % (db, m.name),
                 "                .fallbackToDestructiveMigration(dropAllTables = true)",
                 "                .build()"]
    pnames = ["Database"]
    for e in m.entities:
        provides += ["", "        @Provides", "        fun provide%sDao(db: %s): %sDao = db.%sDao()" % (e.name, db, e.name, e.var)]
        provides += ["", "        @Provides", "        fun provide%sApi(retrofit: Retrofit): %sApi = retrofit.create(%sApi::class.java)" % (e.name, e.name, e.name)]
        pnames += [e.name + "Dao", e.name + "Api"]
    text = fill('''
package «pkg».di

«imports»

@Module
@InstallIn(SingletonComponent::class)
abstract class «base»DataModule {
«binds»

    companion object {
«provides»
    }
}
''', pkg=pkg, imports=imports(imps), base=base, binds="\n".join(binds), provides="\n".join(provides))
    out.text("%s/di/%sDataModule.kt" % (m.src, base), tidy(text), "main-kotlin")
    m.dagger_modules.append((pkg + ".di", base + "DataModule", "SingletonComponent", pnames, True))
    # Sync: initializer + worker (Hilt work, assisted injection)
    e0 = m.entities[0]
    text = fill('''
package «pkg».sync

import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import «cpkg».AppInitializer
import dagger.hilt.android.qualifiers.ApplicationContext
import java.util.concurrent.TimeUnit
import javax.inject.Inject

class «base»SyncInitializer @Inject constructor(
    @ApplicationContext private val context: Context,
) : AppInitializer {
    override val priority: Int = «prio»

    override fun initialize() {
        val request =
            PeriodicWorkRequestBuilder<«base»SyncWorker>(SYNC_INTERVAL_HOURS, TimeUnit.HOURS)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .build()
        WorkManager.getInstance(context).enqueueUniquePeriodicWork(WORK_NAME, ExistingPeriodicWorkPolicy.KEEP, request)
    }

    private companion object {
        const val WORK_NAME = "«name»-sync"
        const val SYNC_INTERVAL_HOURS = 6L
    }
}
''', pkg=pkg, base=base, name=m.name, prio=r.randint(0, 9), cpkg=BASE_PKG + ".core.common")
    out.text("%s/sync/%sSyncInitializer.kt" % (m.src, base), tidy(text), "main-kotlin")
    reg_inject(m, pkg + ".sync", base + "SyncInitializer", [("context", "Context", "android.content.Context")])
    text = fill('''
package «pkg».sync

import android.content.Context
import androidx.hilt.work.HiltWorker
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import «dpkg».repository.«repo»
import dagger.assisted.Assisted
import dagger.assisted.AssistedInject

@HiltWorker
class «base»SyncWorker @AssistedInject constructor(
    @Assisted context: Context,
    @Assisted params: WorkerParameters,
    private val repository: «repo»,
) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val outcome = repository.refresh(force = runAttemptCount > 0)
        return when {
            outcome.isSuccess -> Result.success()
            runAttemptCount < MAX_ATTEMPTS -> Result.retry()
            else -> Result.failure()
        }
    }

    private companion object {
        const val MAX_ATTEMPTS = 3
    }
}
''', pkg=pkg, base=base, dpkg=dpkg, repo=e0.repo)
    out.text("%s/sync/%sSyncWorker.kt" % (m.src, base), tidy(text), "main-kotlin")
    m.workers.append((pkg + ".sync", base + "SyncWorker", [("repository", e0.repo, dpkg + ".repository." + e0.repo)]))
    m.classes.append((pkg + ".sync", base + "SyncWorker"))
    # Preferences
    text = fill('''
package «pkg».local

import android.content.Context
import android.content.SharedPreferences
import androidx.core.content.edit
import dagger.hilt.android.qualifiers.ApplicationContext
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class «base»Preferences @Inject constructor(
    @ApplicationContext context: Context,
) {
    private val prefs: SharedPreferences = context.getSharedPreferences(FILE_NAME, Context.MODE_PRIVATE)

    var lastSyncMillis: Long
        get() = prefs.getLong(KEY_LAST_SYNC, 0L)
        set(value) = prefs.edit { putLong(KEY_LAST_SYNC, value) }

    var sortOrder: String?
        get() = prefs.getString(KEY_SORT, null)
        set(value) = prefs.edit { putString(KEY_SORT, value) }

    fun clear() = prefs.edit { clear() }

    private companion object {
        const val FILE_NAME = "«name»_prefs"
        const val KEY_LAST_SYNC = "last_sync"
        const val KEY_SORT = "sort_order"
    }
}
''', pkg=pkg, base=base, name=m.name)
    out.text("%s/local/%sPreferences.kt" % (m.src, base), with_defect(tidy(text), r, m, base + "Preferences"), "main-kotlin")
    reg_inject(m, pkg + ".local", base + "Preferences", [("context", "Context", "android.content.Context")], scope="Singleton")

    # Tests
    for e in m.entities:
        impl = e.repo + "Impl"
        text = fill('''
package «pkg».repository

import «cpkg».DispatcherProvider
import «dpkg».model.«id»
import «pkg».local.«name»Dao
import «pkg».mapper.«name»Mapper
import «pkg».remote.«name»Api
import io.mockk.coEvery
import io.mockk.coVerify
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class «impl»Test {
    private val dispatcher = UnconfinedTestDispatcher()
    private val dispatchers =
        object : DispatcherProvider {
            override val main = dispatcher
            override val io = dispatcher
            override val default = dispatcher
        }
    private val dao: «name»Dao = mockk(relaxed = true)
    private val api: «name»Api = mockk()
    private val repository = «impl»(dao, api, «name»Mapper(), dispatchers)

    @Test
    fun `refresh skips the network when the cache is warm`() =
        runTest(dispatcher) {
            coEvery { dao.count() } returns 3
            assertTrue(repository.refresh().isSuccess)
            coVerify(exactly = 0) { api.fetchAll(any(), any()) }
        }

    @Test
    fun `observe maps the entity`() =
        runTest(dispatcher) {
            every { dao.observe("a") } returns flowOf(entity("a"))
            assertEquals("a", repository.observe(«id»("a")).first()?.id?.value)
        }

    private fun entity(id: String) = «name»Mapper().toEntity(«dpkg».model.«name».EMPTY).copy(id = id)
}
''', pkg=pkg, dpkg=dpkg, cpkg=BASE_PKG + ".core.common", name=e.name, id=e.id, impl=impl)
        out.text("%s/repository/%sTest.kt" % (m.test_src, impl), tidy(text), "test-kotlin")
        text = fill('''
package «pkg».mapper

import «dpkg».model.«name»
import «dpkg».model.«id»
import «dpkg».model.«status»
import org.junit.Assert.assertEquals
import org.junit.Test

class «name»MapperTest {
    private val mapper = «name»Mapper()

    @Test
    fun roundTrip() {
        val item = «name».EMPTY.copy(id = «id»("42"), title = "Answer", status = «status».ACTIVE)
        assertEquals(item, mapper.toDomain(mapper.toEntity(item)))
    }
}
''', pkg=pkg, dpkg=dpkg, name=e.name, id=e.id, status=e.status)
        out.text("%s/mapper/%sMapperTest.kt" % (m.test_src, e.name), tidy(text), "test-kotlin")
    e = m.entities[0]
    text = fill('''
package «pkg».local

import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class «name»DaoTest {
    private lateinit var db: «db»

    @Before
    fun setUp() {
        db = Room.inMemoryDatabaseBuilder(ApplicationProvider.getApplicationContext(), «db»::class.java).build()
    }

    @After
    fun tearDown() = db.close()

    @Test
    fun upsertThenObserve() =
        runTest {
            val dao = db.«var»Dao()
            dao.upsert(
                «name»Entity(
«args»
                ),
            )
            assertEquals(1, dao.observeAll().first().size)
        }
}
''', pkg=pkg, name=e.name, db=db, var=e.var,
                args="\n".join("                    %s," % a for a in ["id = \"1\"", "status = \"active\""] + ["%s = %s" % (n, DEFAULTS[t]) for n, t in e.fields]))
    out.text("%s/local/%sDaoTest.kt" % (m.atest_src, e.name), tidy(text), "android-test-kotlin")


# --------------------------------------------------------------------------------------------
# Kotlin: features
# --------------------------------------------------------------------------------------------

def gen_feature_api(m, out, reg):
    r = random.Random("src:" + m.rng_seed)
    pkg = m.pkg
    base = camel(m.name)
    impl_screens = getattr(m, "impl_screens", ["List", "Detail"])
    routes = "\n\n".join(fill('''    data object «s» : «base»Destination("«name»/«ls»")''', s=s, base=base, name=m.name, ls=s.lower())
                         for s in impl_screens if s != "Detail")
    text = fill('''
package «pkg»

sealed class «base»Destination(val route: String) {
«routes»

    data object Detail : «base»Destination("«name»/detail/{id}") {
        fun create(id: String): String = "«name»/detail/$id"
    }

    companion object {
        const val ROOT = "«name»"
    }
}
''', pkg=pkg, base=base, name=m.name, routes=routes)
    out.text("%s/%sDestination.kt" % (m.src, base), tidy(text), "main-kotlin")
    m.classes.append((pkg, base + "Destination"))
    text = fill('''
package «pkg»

/** How other features open «name»; bound in :features:«name»:impl. */
interface «base»Navigator {
    fun open«base»(): String

    fun open«base»Detail(id: String): String

    fun deepLink(id: String? = null): String = id?.let { "synth://«name»/$it" } ?: "synth://«name»"
}
''', pkg=pkg, base=base, name=m.name)
    out.text("%s/%sNavigator.kt" % (m.src, base), tidy(text), "main-kotlin")
    m.classes.append((pkg, base + "Navigator"))
    for u in range(m.units - 2):
        name = base + ["Args", "Result", "Filter", "Sort", "Mode", "Origin", "Options", "Request", "Payload"][u % 9]
        if u % 3 == 0:
            text = fill('''
package «pkg»

data class «name»(
    val id: String,
    val label: String,
    val origin: String? = null,
    val extras: Map<String, String> = emptyMap(),
) {
    fun withExtra(
        key: String,
        value: String,
    ): «name» = copy(extras = extras + (key to value))
}
''', pkg=pkg, name=name)
        elif u % 3 == 1:
            text = fill('''
package «pkg»

enum class «name»(val key: String) {
    DEFAULT("default"),
    COMPACT("compact"),
    EXPANDED("expanded"),
    ;

    val isDense: Boolean
        get() = this == COMPACT

    companion object {
        fun parse(key: String?): «name» = entries.find { it.key == key } ?: DEFAULT
    }
}
''', pkg=pkg, name=name)
        else:
            text = fill('''
package «pkg»

sealed interface «name» {
    data object None : «name»

    data class Selected(val ids: Set<String>) : «name»

    data class Failed(val reason: String) : «name»
}

fun «name».count(): Int =
    when (this) {
        «name».None -> 0
        is «name».Selected -> ids.size
        is «name».Failed -> 0
    }
''', pkg=pkg, name=name)
        out.text("%s/%s.kt" % (m.src, name), with_defect(tidy(text), r, m, name), "main-kotlin")
        m.classes.append((pkg, name))


def gen_feature_testing(m, out, reg):
    pkg = m.pkg
    base = camel(m.name)
    api_pkg = BASE_PKG + ".feature.%s.api" % m.name.replace("-", "")
    text = fill('''
package «pkg»

import «api»«base»Navigator

class Fake«base»Navigator : «base»Navigator {
    val opened = mutableListOf<String>()

    override fun open«base»(): String = "«name»".also { opened += it }

    override fun open«base»Detail(id: String): String = "«name»/detail/$id".also { opened += it }
}
''', pkg=pkg, api=api_pkg + ".", base=base, name=m.name)
    out.text("%s/Fake%sNavigator.kt" % (m.src, base), tidy(text), "main-kotlin")
    for u in range(m.units):
        name = "%sTestData%d" % (base, u)
        text = fill('''
package «pkg»

object «name» {
    val ids: List<String> = List(SIZE) { index -> "«lname»-$index" }

    fun titles(prefix: String = "Item"): List<String> = ids.mapIndexed { index, id -> "$prefix #$index ($id)" }

    private const val SIZE = 8
}
''', pkg=pkg, name=name, lname=name.lower())
        out.text("%s/%s.kt" % (m.src, name), tidy(text), "main-kotlin")


def vm_deps(m, s):
    """What a screen's ViewModel injects: use cases of a domain module it depends on."""
    doms = [d for d in m.dep_mods("domain") if d.entities]
    d = doms[(SCREENS.index(s)) % len(doms)]
    e = d.entities[SCREENS.index(s) % len(d.entities)]
    return d, e


def gen_feature_impl(m, out, reg):
    r = random.Random("src:" + m.rng_seed)
    pkg = m.pkg
    base = camel(m.name)
    api_pkg = BASE_PKG + ".feature.%s.api" % m.name.replace("-", "")
    common = BASE_PKG + ".core.common"
    strings = m.strings
    if "fragment" in m.extras:
        strings.append(("%s_title" % m.name, base))
    for s in m.screens:
        d, e = vm_deps(m, s)
        S = base + s
        key = "%s_%s" % (m.name, s.lower())
        strings += [(key + "_title", "%s %s" % (base, s.lower())), (key + "_empty", "Nothing here yet"),
                    (key + "_retry", "Try again"),
                    (key + "_search_hint", "Search %s" % e.plural.lower())]
        # UI state
        text = fill('''
package «pkg».ui.«ls»

import androidx.compose.runtime.Immutable

sealed interface «S»UiState {
    data object Loading : «S»UiState

    @Immutable
    data class Content(
        val rows: List<«S»Row>,
        val query: String,
        val isRefreshing: Boolean,
    ) : «S»UiState {
        val isEmpty: Boolean
            get() = rows.isEmpty()
    }

    data class Error(val message: String) : «S»UiState
}

@Immutable
data class «S»Row(
    val id: String,
    val title: String,
    val subtitle: String?,
    val isHighlighted: Boolean,
)

sealed interface «S»Action {
    data class QueryChanged(val query: String) : «S»Action

    data object Refresh : «S»Action

    data class RowClicked(val id: String) : «S»Action

    data class RowArchived(val id: String) : «S»Action
}

sealed interface «S»Event {
    data class OpenDetail(val id: String) : «S»Event

    data class ShowMessage(val text: String) : «S»Event
}
''', pkg=pkg, ls=s.lower(), S=S)
        out.text("%s/ui/%s/%sUiState.kt" % (m.src, s.lower(), S), with_defect(tidy(text), r, m, S + "UiState"), "main-kotlin")
        m.classes += [(pkg + ".ui." + s.lower(), S + "UiState"), (pkg + ".ui." + s.lower(), S + "Row")]
        # ViewModel
        assisted = "assisted" in m.extras and s == m.screens[-1]
        dp = d.pkg
        if assisted:
            ctor_head = "@HiltViewModel(assistedFactory = %sViewModel.Factory::class)\nclass %sViewModel @AssistedInject constructor(\n    @Assisted initialQuery: String," % (S, S)
            extra_imps = ["dagger.assisted.Assisted", "dagger.assisted.AssistedFactory", "dagger.assisted.AssistedInject"]
            query_init = "initialQuery"
            factory = '''

    @AssistedFactory
    interface Factory {
        fun create(initialQuery: String): «S»ViewModel
    }'''.replace("«S»", S)
        else:
            ctor_head = "@HiltViewModel\nclass %sViewModel @Inject constructor(" % S
            extra_imps = ["javax.inject.Inject"]
            query_init = "savedStateHandle.get<String>(KEY_QUERY).orEmpty()"
            factory = ""
        text = fill('''
package «pkg».ui.«ls»

«imports»

«ctor_head»
    private val observeItems: «obs»,
    private val refreshItems: «ref»,
    private val updateItem: «upd»,
    private val analytics: AnalyticsTracker,
    private val savedStateHandle: SavedStateHandle,
) : ViewModel() {
    private val query = MutableStateFlow(«query_init»)
    private val refreshing = MutableStateFlow(false)
    private val events = Channel<«S»Event>(Channel.BUFFERED)

    val eventFlow: Flow<«S»Event> = events.receiveAsFlow()

    val uiState: StateFlow<«S»UiState> =
        combine(query, refreshing, query.flatMapLatest { observeItems(it) }) { q, isRefreshing, items ->
            «S»UiState.Content(
                rows = items.map { it.toRow(highlight = q) },
                query = q,
                isRefreshing = isRefreshing,
            ) as «S»UiState
        }.catch { emit(«S»UiState.Error(it.message ?: "unknown error")) }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(STOP_TIMEOUT_MILLIS), «S»UiState.Loading)

    init {
        analytics.screen("«S»")
        refresh(force = false)
    }

    fun onAction(action: «S»Action) {
        when (action) {
            is «S»Action.QueryChanged -> {
                query.value = action.query
                savedStateHandle[KEY_QUERY] = action.query
            }

            «S»Action.Refresh -> refresh(force = true)

            is «S»Action.RowClicked -> viewModelScope.launch { events.send(«S»Event.OpenDetail(action.id)) }

            is «S»Action.RowArchived -> archive(action.id)
        }
    }

    private fun refresh(force: Boolean) {
        viewModelScope.launch {
            refreshing.value = true
            refreshItems(force)
                .onFailure { events.send(«S»Event.ShowMessage(it.message ?: "refresh failed")) }
            refreshing.value = false
        }
    }

    private fun archive(id: String) {
        viewModelScope.launch {
            val current = observeItems(query.value).first().firstOrNull { it.id.value == id } ?: return@launch
            updateItem(current, archive = true)
                .onSuccess { analytics.track("«lS»_archived", mapOf("id" to id)) }
        }
    }

    private fun «name».toRow(highlight: String): «S»Row =
        «S»Row(
            id = id.value,
            title = displayTitle(),
            subtitle = status.wireName.takeIf { status != «status».ACTIVE },
            isHighlighted = highlight.isNotBlank() && title.contains(highlight, ignoreCase = true),
        )«factory»

    private companion object {
        const val KEY_QUERY = "query"
        const val STOP_TIMEOUT_MILLIS = 5_000L
    }
}
''', pkg=pkg, ls=s.lower(), S=S, lS=snake(S), ctor_head=ctor_head, obs=e.observe_uc, ref=e.refresh_uc, upd=e.update_uc,
                    name=e.name, status=e.status, query_init=query_init, factory=factory,
                    imports=imports(extra_imps + [
                        "androidx.lifecycle.SavedStateHandle", "androidx.lifecycle.ViewModel", "androidx.lifecycle.viewModelScope",
                        "dagger.hilt.android.lifecycle.HiltViewModel", BASE_PKG + ".core.analytics.AnalyticsTracker",
                        "%s.model.%s" % (dp, e.name), "%s.model.%s" % (dp, e.status), "%s.usecase.%s" % (dp, e.observe_uc),
                        "%s.usecase.%s" % (dp, e.refresh_uc), "%s.usecase.%s" % (dp, e.update_uc),
                        "kotlinx.coroutines.ExperimentalCoroutinesApi",
                        "kotlinx.coroutines.channels.Channel", "kotlinx.coroutines.flow.Flow", "kotlinx.coroutines.flow.MutableStateFlow",
                        "kotlinx.coroutines.flow.SharingStarted", "kotlinx.coroutines.flow.StateFlow", "kotlinx.coroutines.flow.catch",
                        "kotlinx.coroutines.flow.combine", "kotlinx.coroutines.flow.first", "kotlinx.coroutines.flow.flatMapLatest",
                        "kotlinx.coroutines.flow.receiveAsFlow", "kotlinx.coroutines.flow.stateIn", "kotlinx.coroutines.launch"]))
        text = text.replace("@HiltViewModel", "@OptIn(ExperimentalCoroutinesApi::class)\n@HiltViewModel", 1)
        out.text("%s/ui/%s/%sViewModel.kt" % (m.src, s.lower(), S), with_defect(tidy(text), r, m, S + "ViewModel"), "main-kotlin")
        params = [("observeItems", e.observe_uc, "%s.usecase.%s" % (dp, e.observe_uc)),
                  ("refreshItems", e.refresh_uc, "%s.usecase.%s" % (dp, e.refresh_uc)),
                  ("updateItem", e.update_uc, "%s.usecase.%s" % (dp, e.update_uc)),
                  ("analytics", "AnalyticsTracker", BASE_PKG + ".core.analytics.AnalyticsTracker"),
                  ("savedStateHandle", "SavedStateHandle", "androidx.lifecycle.SavedStateHandle")]
        if assisted:
            m.assisted.append((pkg + ".ui." + s.lower(), S + "ViewModel", [("initialQuery", "String", "java.lang.String")] + params))
            m.classes.append((pkg + ".ui." + s.lower(), S + "ViewModel"))
        else:
            reg_inject(m, pkg + ".ui." + s.lower(), S + "ViewModel", params, kind="vm")
        m.vms.append((pkg + ".ui." + s.lower(), S + "ViewModel", assisted))
        # Screen
        vm_default = ("\n        hiltViewModel<%sViewModel, %sViewModel.Factory>(\n            creationCallback = { it.create(\"\") },\n        )" % (S, S)
                      if assisted else " hiltViewModel()")
        text = fill('''
package «pkg».ui.«ls»

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import «pkg».R
import «pkg».ui.components.«S»RowItem
import «core».designsystem.SynthTheme
import «core».ui.EmptyState
import «core».ui.ErrorState
import «core».ui.LoadingIndicator

@Composable
fun «S»Route(
    onOpenDetail: (String) -> Unit,
    modifier: Modifier = Modifier,
    viewModel: «S»ViewModel =«vm_default»,
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    val snackbarHostState = remember { SnackbarHostState() }
    val currentOnOpenDetail by rememberUpdatedState(onOpenDetail)
    LaunchedEffect(viewModel) {
        viewModel.eventFlow.collect { event ->
            when (event) {
                is «S»Event.OpenDetail -> currentOnOpenDetail(event.id)
                is «S»Event.ShowMessage -> snackbarHostState.showSnackbar(event.text)
            }
        }
    }
    «S»Screen(
        state = state,
        onAction = viewModel::onAction,
        snackbarHostState = snackbarHostState,
        modifier = modifier,
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun «S»Screen(
    state: «S»UiState,
    onAction: («S»Action) -> Unit,
    modifier: Modifier = Modifier,
    snackbarHostState: SnackbarHostState = remember { SnackbarHostState() },
) {
    Scaffold(
        modifier = modifier,
        topBar = { TopAppBar(title = { Text(text = stringResource(R.string.«key»_title)) }) },
        snackbarHost = { SnackbarHost(snackbarHostState) },
    ) { padding ->
        when (state) {
            «S»UiState.Loading -> LoadingIndicator(modifier = Modifier.padding(padding))

            is «S»UiState.Error ->
                ErrorState(
                    message = state.message,
                    onRetry = { onAction(«S»Action.Refresh) },
                    modifier = Modifier.padding(padding),
                    retryLabel = stringResource(R.string.«key»_retry),
                )

            is «S»UiState.Content ->
                if (state.isEmpty && state.query.isBlank()) {
                    EmptyState(message = stringResource(R.string.«key»_empty), modifier = Modifier.padding(padding))
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize().padding(padding),
                        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
                    ) {
                        item(key = "count") {
                            Text(text = pluralStringResource(R.plurals.«plural», state.rows.size, state.rows.size))
                        }
                        item(key = "search") {
                            OutlinedTextField(
                                value = state.query,
                                onValueChange = { onAction(«S»Action.QueryChanged(it)) },
                                placeholder = { Text(text = stringResource(R.string.«key»_search_hint)) },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                        items(items = state.rows, key = { it.id }) { row ->
                            «S»RowItem(
                                row = row,
                                onClick = { onAction(«S»Action.RowClicked(row.id)) },
                                onArchive = { onAction(«S»Action.RowArchived(row.id)) },
                            )
                        }
                    }
                }
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun «S»ScreenPreview() {
    SynthTheme {
        «S»Screen(
            state =
                «S»UiState.Content(
                    rows = List(3) { «S»Row(id = "$it", title = "Row $it", subtitle = null, isHighlighted = it == 1) },
                    query = "",
                    isRefreshing = false,
                ),
            onAction = {},
        )
    }
}
''', pkg=pkg, ls=s.lower(), S=S, key=key, vm_default=vm_default, core=BASE_PKG + ".core", plural=m.name + "_item_count")
        out.text("%s/ui/%s/%sScreen.kt" % (m.src, s.lower(), S), with_defect(tidy(text), r, m, S + "Screen"), "main-kotlin")
        # Row component
        text = fill('''
package «pkg».ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import «pkg».ui.«ls».«S»Row

@Composable
fun «S»RowItem(
    row: «S»Row,
    onClick: () -> Unit,
    onArchive: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var expanded by rememberSaveable(row.id) { mutableStateOf(false) }
    Card(
        modifier =
            modifier
                .fillMaxWidth()
                .padding(vertical = 4.dp)
                .clickable { expanded = !expanded },
    ) {
        Column(modifier = Modifier.padding(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = row.title,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = if (row.isHighlighted) FontWeight.Bold else FontWeight.Normal,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Spacer(modifier = Modifier.width(8.dp))
                TextButton(onClick = onClick) { Text(text = "Open") }
            }
            row.subtitle?.let { subtitle ->
                Text(text = subtitle, style = MaterialTheme.typography.bodySmall)
            }
            AnimatedVisibility(visible = expanded) {
                TextButton(onClick = onArchive) { Text(text = "Archive") }
            }
        }
    }
}
''', pkg=pkg, ls=s.lower(), S=S)
        out.text("%s/ui/components/%sRowItem.kt" % (m.src, S), with_defect(tidy(text), r, m, S + "RowItem"), "main-kotlin")
        # Formatter
        text = fill('''
package «pkg».ui.«ls»

import «dp».model.«name»
import «dp».model.«status»

internal object «S»Formatter {
    fun headline(items: List<«name»>): String {
        val active = items.count { it.status == «status».ACTIVE }
        val drafts = items.count { it.status == «status».DRAFT }
        return when {
            items.isEmpty() -> "Nothing yet"
            drafts == 0 -> "$active active"
            else -> "$active active, $drafts drafts"
        }
    }

    fun initials(item: «name»?): String =
        item
            ?.title
            ?.split(' ')
            ?.filter { it.isNotBlank() }
            ?.take(2)
            ?.joinToString(separator = "") { it.first().uppercase() }
            .orEmpty()

    fun groupByInitial(items: List<«name»>): Map<Char, List<«name»>> =
        items
            .filter { it.title.isNotEmpty() }
            .groupBy { it.title.first().uppercaseChar() }
            .toSortedMap()
}
''', pkg=pkg, ls=s.lower(), S=S, dp=d.pkg, name=e.name, status=e.status)
        out.text("%s/ui/%s/%sFormatter.kt" % (m.src, s.lower(), S), with_defect(tidy(text), r, m, S + "Formatter"), "main-kotlin")
        m.classes.append((pkg + ".ui." + s.lower(), S + "Formatter"))
        # Tests
        if not assisted:
            text = fill('''
package «pkg».ui.«ls»

import androidx.lifecycle.SavedStateHandle
import app.cash.turbine.test
import «core».analytics.AnalyticsTracker
import «core».testing.MainDispatcherRule
import «dp».model.«name»
import «dp».model.«id»
import «dp».model.«status»
import «dp».usecase.«obs»
import «dp».usecase.«ref»
import «dp».usecase.«upd»
import io.mockk.coEvery
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

class «S»ViewModelTest {
    @get:Rule
    val mainDispatcherRule = MainDispatcherRule()

    private val observeItems: «obs» = mockk()
    private val refreshItems: «ref» = mockk()
    private val updateItem: «upd» = mockk()
    private val analytics: AnalyticsTracker = mockk(relaxed = true)

    @Test
    fun `content lists the items`() =
        runTest {
            every { observeItems(any()) } returns flowOf(listOf(item("1"), item("2")))
            coEvery { refreshItems(any()) } returns Result.success(Unit)
            val viewModel = «S»ViewModel(observeItems, refreshItems, updateItem, analytics, SavedStateHandle())
            viewModel.uiState.test {
                val state = expectMostRecentItem()
                assertEquals(2, (state as «S»UiState.Content).rows.size)
            }
            verify { analytics.screen("«S»") }
        }

    @Test
    fun `a failed refresh shows a message`() =
        runTest {
            every { observeItems(any()) } returns flowOf(emptyList())
            coEvery { refreshItems(any()) } returns Result.failure(IllegalStateException("offline"))
            val viewModel = «S»ViewModel(observeItems, refreshItems, updateItem, analytics, SavedStateHandle())
            viewModel.eventFlow.test {
                assertEquals(«S»Event.ShowMessage("offline"), awaitItem())
            }
        }

    private fun item(id: String) =
        «name».EMPTY.copy(
            id = «id»(id),
            title = "Item $id",
            status = «status».ACTIVE,
        )
}
''', pkg=pkg, ls=s.lower(), S=S, core=BASE_PKG + ".core", dp=d.pkg, name=e.name, id=e.id, status=e.status,
                        obs=e.observe_uc, ref=e.refresh_uc, upd=e.update_uc)
            out.text("%s/ui/%s/%sViewModelTest.kt" % (m.test_src, s.lower(), S), tidy(text), "test-kotlin")
        if s in m.screens[:2]:
            text = fill('''
package «pkg».ui.«ls»

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

class «S»ScreenTest {
    @get:Rule
    val composeRule = createComposeRule()

    @Test
    fun rowsAreShownAndClickable() {
        val actions = mutableListOf<«S»Action>()
        composeRule.setContent {
            «S»Screen(
                state = «S»UiState.Content(listOf(«S»Row("1", "First", null, false)), query = "", isRefreshing = false),
                onAction = { actions += it },
            )
        }
        composeRule.onNodeWithText("First").assertIsDisplayed()
        composeRule.onNodeWithText("Open").performClick()
        assertEquals(«S»Action.RowClicked("1"), actions.single())
    }
}
''', pkg=pkg, ls=s.lower(), S=S)
            out.text("%s/ui/%s/%sScreenTest.kt" % (m.atest_src, s.lower(), S), tidy(text), "android-test-kotlin")

    # Navigation graph
    comp = []
    imps = ["androidx.navigation.NavController", "androidx.navigation.NavGraphBuilder", "androidx.navigation.compose.composable",
            "androidx.navigation.navigation", api_pkg + "." + base + "Destination"]
    for s in m.screens:
        S = base + s
        imps.append("%s.ui.%s.%sRoute" % (pkg, s.lower(), S))
        route = "%sDestination.%s.route" % (base, s) if s != "Detail" else "%sDestination.Detail.route" % base
        comp.append(fill('''        composable(«route») {
            «S»Route(onOpenDetail = { id -> navController.navigate(«base»Destination.Detail.create(id)) })
        }''', route=route, S=S, base=base))
    start = "%sDestination.%s.route" % (base, m.screens[0]) if m.screens[0] != "Detail" else "%sDestination.Detail.route" % base
    text = fill('''
package «pkg».navigation

«imports»

fun NavGraphBuilder.«lbase»Graph(navController: NavController) {
    navigation(startDestination = «start», route = «base»Destination.ROOT) {
«comp»
    }
}
''', pkg=pkg, imports=imports(imps), lbase=low(base), base=base, start=start, comp="\n".join(comp))
    out.text("%s/navigation/%sNavGraph.kt" % (m.src, base), tidy(text), "main-kotlin")
    m.graph_fn = (pkg + ".navigation", low(base) + "Graph")
    # Navigator impl + feature entry + module
    text = fill('''
package «pkg».navigation

import «api».«base»Destination
import «api».«base»Navigator
import javax.inject.Inject

class «base»NavigatorImpl @Inject constructor() : «base»Navigator {
    override fun open«base»(): String = «base»Destination.ROOT

    override fun open«base»Detail(id: String): String = «base»Destination.Detail.create(id)
}
''', pkg=pkg, api=api_pkg, base=base)
    out.text("%s/navigation/%sNavigatorImpl.kt" % (m.src, base), tidy(text), "main-kotlin")
    reg_inject(m, pkg + ".navigation", base + "NavigatorImpl", [])
    text = fill('''
package «pkg».navigation

import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import «api».«base»Destination
import «core».navigation.FeatureEntry
import javax.inject.Inject

class «base»FeatureEntry @Inject constructor() : FeatureEntry {
    override val route: String = «base»Destination.ROOT

    override fun NavGraphBuilder.register(navController: NavController) {
        «lbase»Graph(navController)
    }
}
''', pkg=pkg, api=api_pkg, base=base, lbase=low(base), core=BASE_PKG + ".core")
    out.text("%s/navigation/%sFeatureEntry.kt" % (m.src, base), tidy(text), "main-kotlin")
    reg_inject(m, pkg + ".navigation", base + "FeatureEntry", [])
    qual = base + "PageSize"
    text = fill('''
package «pkg».di

import «api».«base»Navigator
import «core».navigation.FeatureEntry
import «pkg».navigation.«base»FeatureEntry
import «pkg».navigation.«base»NavigatorImpl
import dagger.Binds
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.android.components.ViewModelComponent
import dagger.hilt.components.SingletonComponent
import dagger.multibindings.IntoMap
import dagger.multibindings.IntoSet
import dagger.multibindings.StringKey
import javax.inject.Qualifier

@Qualifier
@Retention(AnnotationRetention.BINARY)
annotation class «qual»

@Module
@InstallIn(SingletonComponent::class)
abstract class «base»NavigationModule {
    @Binds
    abstract fun bindNavigator(impl: «base»NavigatorImpl): «base»Navigator

    @Binds
    @IntoSet
    abstract fun bindFeatureEntry(impl: «base»FeatureEntry): FeatureEntry

    @Binds
    @IntoMap
    @StringKey("«name»")
    abstract fun bindDeepLinkEntry(impl: «base»FeatureEntry): FeatureEntry
}

@Module
@InstallIn(ViewModelComponent::class)
object «base»ViewModelModule {
    @Provides
    @«qual»
    fun providePageSize(): Int = PAGE_SIZE

    private const val PAGE_SIZE = 20
}
''', pkg=pkg, api=api_pkg, base=base, core=BASE_PKG + ".core", qual=qual, name=m.name)
    out.text("%s/di/%sModule.kt" % (m.src, base), tidy(text), "main-kotlin")
    m.dagger_modules.append((pkg + ".di", base + "NavigationModule", "SingletonComponent", [], False))
    m.dagger_modules.append((pkg + ".di", base + "ViewModelModule", "ViewModelComponent", ["PageSize"], False))
    m.classes.append((pkg + ".di", qual))

    # Android entry points
    if "activity" in m.extras:
        s0 = m.screens[0]
        text = fill('''
package «pkg»

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import «core».analytics.AnalyticsTracker
import «core».designsystem.SynthTheme
import «pkg».ui.«ls».«S»Route
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject

@AndroidEntryPoint
class «base»Activity : ComponentActivity() {
    @Inject
    lateinit var analytics: AnalyticsTracker

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        analytics.screen("«base»Activity")
        setContent {
            SynthTheme {
                «S»Route(onOpenDetail = { id -> analytics.track("open", mapOf("id" to id)) })
            }
        }
    }
}
''', pkg=pkg, core=BASE_PKG + ".core", base=base, ls=s0.lower(), S=base + s0)
        out.text("%s/%sActivity.kt" % (m.src, base), with_defect(tidy(text), r, m, base + "Activity"), "main-kotlin")
        m.entry_points.append((pkg, base + "Activity", "activity", [("analytics", "AnalyticsTracker", BASE_PKG + ".core.analytics.AnalyticsTracker")]))
        m.classes.append((pkg, base + "Activity"))
    if "fragment" in m.extras:
        layout = "fragment_%s" % m.name
        m.layouts.append(layout)
        strings.append(("%s_fragment_heading" % m.name, "%s overview" % base))
        text = fill('''
package «pkg»

import android.os.Bundle
import android.view.View
import android.widget.Button
import android.widget.TextView
import androidx.fragment.app.Fragment
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import «core».analytics.AnalyticsTracker
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject
import kotlinx.coroutines.launch

@AndroidEntryPoint
class «base»Fragment : Fragment(R.layout.«layout») {
    @Inject
    lateinit var analytics: AnalyticsTracker

    override fun onViewCreated(
        view: View,
        savedInstanceState: Bundle?,
    ) {
        super.onViewCreated(view, savedInstanceState)
        val heading = view.findViewById<TextView>(R.id.«name»_heading)
        view.findViewById<Button>(R.id.«name»_refresh).setOnClickListener {
            analytics.track("«name»_refresh")
            heading.text = getString(R.string.«name»_fragment_heading)
        }
        viewLifecycleOwner.lifecycleScope.launch {
            viewLifecycleOwner.repeatOnLifecycle(Lifecycle.State.STARTED) {
                analytics.screen("«base»Fragment")
            }
        }
    }

    companion object {
        fun newInstance(): «base»Fragment = «base»Fragment()
    }
}
''', pkg=pkg, core=BASE_PKG + ".core", base=base, layout=layout, name=m.name)
        out.text("%s/%sFragment.kt" % (m.src, base), with_defect(tidy(text), r, m, base + "Fragment"), "main-kotlin")
        m.entry_points.append((pkg, base + "Fragment", "fragment", [("analytics", "AnalyticsTracker", BASE_PKG + ".core.analytics.AnalyticsTracker")]))
        m.classes.append((pkg, base + "Fragment"))
    if "service" in m.extras:
        text = fill('''
package «pkg»

import android.app.Service
import android.content.Intent
import android.os.IBinder
import «core».analytics.AnalyticsTracker
import «core».common.DispatcherProvider
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

@AndroidEntryPoint
class «base»SyncService : Service() {
    @Inject
    lateinit var analytics: AnalyticsTracker

    @Inject
    lateinit var dispatchers: DispatcherProvider

    private val scope by lazy { CoroutineScope(SupervisorJob() + dispatchers.io) }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        scope.launch {
            analytics.track("«name»_sync_started", mapOf("action" to intent?.action))
            stopSelf(startId)
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }
}
''', pkg=pkg, core=BASE_PKG + ".core", base=base, name=m.name)
        out.text("%s/%sSyncService.kt" % (m.src, base), with_defect(tidy(text), r, m, base + "SyncService"), "main-kotlin")
        m.entry_points.append((pkg, base + "SyncService", "service", [("analytics", "AnalyticsTracker", BASE_PKG + ".core.analytics.AnalyticsTracker")]))
        m.classes.append((pkg, base + "SyncService"))
    if "receiver" in m.extras:
        text = fill('''
package «pkg»

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import «core».analytics.AnalyticsTracker
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject

@AndroidEntryPoint
class «base»Receiver : BroadcastReceiver() {
    @Inject
    lateinit var analytics: AnalyticsTracker

    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        when (intent.action) {
            ACTION_REFRESH -> analytics.track("«name»_refresh_broadcast")
            Intent.ACTION_LOCALE_CHANGED -> analytics.track("«name»_locale_changed")
            else -> Unit
        }
    }

    companion object {
        const val ACTION_REFRESH = "«pkg».action.REFRESH"
    }
}
''', pkg=pkg, core=BASE_PKG + ".core", base=base, name=m.name)
        out.text("%s/%sReceiver.kt" % (m.src, base), with_defect(tidy(text), r, m, base + "Receiver"), "main-kotlin")
        m.entry_points.append((pkg, base + "Receiver", "receiver", [("analytics", "AnalyticsTracker", BASE_PKG + ".core.analytics.AnalyticsTracker")]))
        m.classes.append((pkg, base + "Receiver"))
    if "worker" in m.extras:
        d, e = vm_deps(m, m.screens[0])
        text = fill('''
package «pkg».work

import android.content.Context
import androidx.hilt.work.HiltWorker
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import «dp».usecase.«ref»
import dagger.assisted.Assisted
import dagger.assisted.AssistedInject

@HiltWorker
class «base»RefreshWorker @AssistedInject constructor(
    @Assisted context: Context,
    @Assisted params: WorkerParameters,
    private val refresh: «ref»,
) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = refresh(force = true).fold(onSuccess = { Result.success() }, onFailure = { Result.retry() })
}
''', pkg=pkg, base=base, dp=d.pkg, ref=e.refresh_uc)
        out.text("%s/work/%sRefreshWorker.kt" % (m.src, base), tidy(text), "main-kotlin")
        m.workers.append((pkg + ".work", base + "RefreshWorker", [("refresh", e.refresh_uc, d.pkg + ".usecase." + e.refresh_uc)]))
        m.classes.append((pkg + ".work", base + "RefreshWorker"))
    # Navigation test
    text = fill('''
package «pkg».navigation

import «api».«base»Destination
import org.junit.Assert.assertEquals
import org.junit.Test

class «base»NavigatorImplTest {
    private val navigator = «base»NavigatorImpl()

    @Test
    fun detailRouteHasTheId() {
        assertEquals("«name»/detail/7", navigator.open«base»Detail("7"))
        assertEquals(«base»Destination.ROOT, navigator.open«base»())
    }
}
''', pkg=pkg, api=api_pkg, base=base, name=m.name)
    out.text("%s/navigation/%sNavigatorImplTest.kt" % (m.test_src, base), tidy(text), "test-kotlin")


# --------------------------------------------------------------------------------------------
# Kotlin: app
# --------------------------------------------------------------------------------------------

def gen_app(m, out, reg, mods):
    r = random.Random("src:" + m.rng_seed)
    pkg = m.pkg
    core = BASE_PKG + ".core"
    impls = [x for x in mods if x.kind == "feature-impl"]
    datas = [x for x in mods if x.kind == "data"]
    cores = [x for x in mods if x.kind == "core"]
    files = {}
    files["SynthApplication.kt"] = '''
package «pkg»

import android.app.Application
import androidx.hilt.work.HiltWorkerFactory
import androidx.work.Configuration
import «core».common.AppInitializer
import dagger.hilt.android.HiltAndroidApp
import javax.inject.Inject

@HiltAndroidApp
class SynthApplication :
    Application(),
    Configuration.Provider {
    @Inject
    lateinit var workerFactory: HiltWorkerFactory

    @Inject
    lateinit var initializers: Set<@JvmSuppressWildcards AppInitializer>

    override val workManagerConfiguration: Configuration
        get() = Configuration.Builder().setWorkerFactory(workerFactory).build()

    override fun onCreate() {
        super.onCreate()
        initializers.sortedByDescending { it.priority }.forEach { it.initialize() }
    }
}
'''
    files["MainActivity.kt"] = '''
package «pkg»

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import «core».designsystem.SynthTheme
import «core».navigation.FeatureEntry
import «pkg».navigation.SynthNavHost
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject

@AndroidEntryPoint
class MainActivity : ComponentActivity() {
    @Inject
    lateinit var featureEntries: Set<@JvmSuppressWildcards FeatureEntry>

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            SynthTheme {
                SynthNavHost(entries = featureEntries.sortedBy { it.route })
            }
        }
    }
}
'''
    graph_imports = ["androidx.compose.runtime.Composable", "androidx.compose.runtime.remember", "androidx.compose.ui.Modifier", "androidx.navigation.NavHostController",
                     "androidx.navigation.compose.NavHost", "androidx.navigation.compose.rememberNavController", core + ".navigation.FeatureEntry"]
    calls = []
    for f in impls:
        gp, fn = f.graph_fn
        graph_imports.append("%s.%s" % (gp, fn))
        calls.append("        %s(navController)" % fn)
    first = impls[0].name
    files["navigation/SynthNavHost.kt"] = fill('''
package «pkg».navigation

«imports»

@Composable
fun SynthNavHost(
    entries: List<FeatureEntry>,
    modifier: Modifier = Modifier,
    navController: NavHostController = rememberNavController(),
) {
    val builtIn =
        remember {
            setOf(
«builtin»
            )
        }
    NavHost(navController = navController, startDestination = "«first»", modifier = modifier) {
«calls»
        entries
            .filterNot { it.route in builtIn }
            .forEach { entry -> with(entry) { register(navController) } }
    }
}
''', pkg=pkg, builtin="\n".join('                "%s",' % f.name for f in impls), imports=imports(graph_imports), calls="\n".join(calls), first=first)
    files["di/AppModule.kt"] = '''
package «pkg».di

import «core».common.ApplicationScope
import «core».common.BaseUrl
import «core».common.DefaultDispatcherProvider
import «core».common.DispatcherProvider
import com.squareup.moshi.Moshi
import dagger.Binds
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.components.SingletonComponent
import javax.inject.Singleton
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import okhttp3.OkHttpClient
import retrofit2.Retrofit
import retrofit2.converter.moshi.MoshiConverterFactory

@Module
@InstallIn(SingletonComponent::class)
abstract class AppModule {
    @Binds
    abstract fun bindDispatchers(impl: DefaultDispatcherProvider): DispatcherProvider

    companion object {
        @Suppress("InjectDispatcher")
        @Provides
        @Singleton
        @ApplicationScope
        fun provideApplicationScope(): CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

        @Provides
        @BaseUrl
        fun provideBaseUrl(): String = "https://api.synth.dev/"

        @Provides
        @Singleton
        fun provideMoshi(): Moshi = Moshi.Builder().build()

        @Provides
        @Singleton
        fun provideOkHttp(): OkHttpClient = OkHttpClient.Builder().retryOnConnectionFailure(true).build()

        @Provides
        @Singleton
        fun provideRetrofit(
            client: OkHttpClient,
            moshi: Moshi,
            @BaseUrl baseUrl: String,
        ): Retrofit =
            Retrofit
                .Builder()
                .baseUrl(baseUrl)
                .client(client)
                .addConverterFactory(MoshiConverterFactory.create(moshi))
                .build()
    }
}
'''
    files["di/SessionComponent.kt"] = '''
package «pkg».di

import dagger.BindsInstance
import dagger.hilt.DefineComponent
import dagger.hilt.EntryPoint
import dagger.hilt.InstallIn
import dagger.hilt.components.SingletonComponent
import javax.inject.Inject
import javax.inject.Scope

@Scope
@Retention(AnnotationRetention.RUNTIME)
annotation class SessionScoped

data class SessionId(val value: String)

@SessionScoped
@DefineComponent(parent = SingletonComponent::class)
interface SessionComponent {
    @DefineComponent.Builder
    interface Builder {
        fun sessionId(
            @BindsInstance id: SessionId,
        ): Builder

        fun build(): SessionComponent
    }
}

@EntryPoint
@InstallIn(SessionComponent::class)
interface SessionEntryPoint {
    fun sessionId(): SessionId
}

@SessionScoped
class SessionCache @Inject constructor(
    private val sessionId: SessionId,
) {
    private val entries = mutableMapOf<String, String>()

    fun put(
        key: String,
        value: String,
    ) {
        entries["${sessionId.value}:$key"] = value
    }

    fun get(key: String): String? = entries["${sessionId.value}:$key"]
}
'''
    files["di/WidgetComponent.kt"] = '''
package «pkg».di

import android.content.Context
import «core».common.Clock
import «core».common.SystemClock
import dagger.Binds
import dagger.BindsInstance
import dagger.Component
import dagger.Module
import dagger.Subcomponent
import javax.inject.Inject
import javax.inject.Singleton

/** A plain Dagger graph for the home-screen widget process, outside Hilt. */
@Singleton
@Component(modules = [WidgetModule::class])
interface WidgetComponent {
    fun reportsComponent(): ReportsSubcomponent.Factory

    fun inject(provider: WidgetRenderer)

    @Component.Factory
    interface Factory {
        fun create(
            @BindsInstance context: Context,
        ): WidgetComponent
    }
}

@Module(subcomponents = [ReportsSubcomponent::class])
abstract class WidgetModule {
    @Binds
    abstract fun bindClock(impl: SystemClock): Clock
}

@Subcomponent
interface ReportsSubcomponent {
    fun renderer(): WidgetRenderer

    @Subcomponent.Factory
    interface Factory {
        fun create(): ReportsSubcomponent
    }
}

class WidgetRenderer @Inject constructor(
    private val clock: Clock,
) {
    fun stamp(): String = "rendered at ${clock.nowMillis()}"
}
'''
    files["receiver/BootReceiver.kt"] = '''
package «pkg».receiver

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import «core».common.AppInitializer
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject

@AndroidEntryPoint
class BootReceiver : BroadcastReceiver() {
    @Inject
    lateinit var initializers: Set<@JvmSuppressWildcards AppInitializer>

    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED) {
            initializers.forEach { it.initialize() }
        }
    }
}
'''
    files["service/SynthMessagingService.kt"] = '''
package «pkg».service

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.content.getSystemService
import «pkg».R
import dagger.hilt.android.AndroidEntryPoint

@AndroidEntryPoint
class SynthMessagingService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        val manager = getSystemService<NotificationManager>() ?: return
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_ID, getString(R.string.app_channel_messages), NotificationManager.IMPORTANCE_DEFAULT),
        )
    }

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        val notification =
            NotificationCompat
                .Builder(this, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(getString(R.string.app_name))
                .setContentText(intent?.getStringExtra(EXTRA_TEXT).orEmpty())
                .build()
        startForeground(NOTIFICATION_ID, notification)
        return START_NOT_STICKY
    }

    private companion object {
        const val CHANNEL_ID = "messages"
        const val EXTRA_TEXT = "text"
        const val NOTIFICATION_ID = 7
    }
}
'''
    files["licenses/LicensesReader.kt"] = '''
package «pkg».licenses

import android.content.Context
import «pkg».R
import dagger.hilt.android.qualifiers.ApplicationContext
import javax.inject.Inject

class LicensesReader @Inject constructor(
    @ApplicationContext private val context: Context,
) {
    fun read(): String = context.resources.openRawResource(R.raw.licenses).bufferedReader().use { it.readText() }
}
'''
    for fname, tpl in files.items():
        text = fill(tpl, pkg=pkg, core=core)
        out.text("%s/%s" % (m.src, fname), tidy(text), "main-kotlin")
        m.classes.append((pkg, os.path.basename(fname)[:-3]))
    m.entry_points.append((pkg, "MainActivity", "activity", [("featureEntries", "Set<FeatureEntry>", "java.util.Set")]))
    m.entry_points.append((pkg + ".receiver", "BootReceiver", "receiver", [("initializers", "Set<AppInitializer>", "java.util.Set")]))
    m.entry_points.append((pkg + ".service", "SynthMessagingService", "service", []))
    m.dagger_modules.append((pkg + ".di", "AppModule", "SingletonComponent", ["ApplicationScope", "BaseUrl", "Moshi", "OkHttp", "Retrofit"], True))
    reg_inject(m, pkg + ".licenses", "LicensesReader", [("context", "Context", "android.content.Context")])
    reg_inject(m, pkg + ".di", "SessionCache", [("sessionId", "SessionId", pkg + ".di.SessionId")], scope="SessionScoped")
    reg_inject(m, pkg + ".di", "WidgetRenderer", [("clock", "Clock", core + ".common.Clock")])
    # Per-feature deep link handlers and per-core startup initializers: the app module's bulk.
    for f in impls:
        base = camel(f.name)
        text = fill('''
package «pkg».deeplink

import android.net.Uri
import «api».«base»Navigator
import javax.inject.Inject

class «base»DeepLinkHandler @Inject constructor(
    private val navigator: «base»Navigator,
) {
    fun canHandle(uri: Uri): Boolean = uri.scheme == "synth" && uri.host == "«name»"

    fun route(uri: Uri): String =
        uri.lastPathSegment
            ?.takeIf { it != "«name»" && it.isNotBlank() }
            ?.let { navigator.open«base»Detail(it) }
            ?: navigator.open«base»()
}
''', pkg=pkg, api=BASE_PKG + ".feature.%s.api" % f.name.replace("-", ""), base=base, name=f.name)
        out.text("%s/deeplink/%sDeepLinkHandler.kt" % (m.src, base), with_defect(tidy(text), r, m, base + "DeepLinkHandler"), "main-kotlin")
        reg_inject(m, pkg + ".deeplink", base + "DeepLinkHandler",
                   [("navigator", base + "Navigator", BASE_PKG + ".feature.%s.api.%sNavigator" % (f.name.replace("-", ""), base))])
    for c in cores:
        base = camel(c.name)
        text = fill('''
package «pkg».startup

import android.util.Log
import «core».common.AppInitializer
import javax.inject.Inject

class «base»StartupInitializer @Inject constructor() : AppInitializer {
    override val priority: Int = «prio»

    override fun initialize() {
        Log.i(TAG, "«name» ready")
    }

    private companion object {
        const val TAG = "Startup«short»"
    }
}
''', pkg=pkg, core=core, base=base, name=c.name, prio=r.randint(0, 20), short=base[:12])
        out.text("%s/startup/%sStartupInitializer.kt" % (m.src, base), tidy(text), "main-kotlin")
        reg_inject(m, pkg + ".startup", base + "StartupInitializer", [])
    lines = []
    imps = ["dagger.Binds", "dagger.Module", "dagger.hilt.InstallIn", "dagger.hilt.components.SingletonComponent",
            "dagger.multibindings.IntoSet", core + ".common.AppInitializer"]
    for c in cores:
        base = camel(c.name)
        imps.append("%s.startup.%sStartupInitializer" % (pkg, base))
        lines += ["    @Binds", "    @IntoSet", "    abstract fun bind%s(impl: %sStartupInitializer): AppInitializer" % (base, base), ""]
    text = fill('''
package «pkg».di

«imports»

@Module
@InstallIn(SingletonComponent::class)
abstract class StartupModule {
«lines»
}
''', pkg=pkg, imports=imports(imps), lines="\n".join(lines).rstrip())
    out.text("%s/di/StartupModule.kt" % m.src, tidy(text), "main-kotlin")
    m.dagger_modules.append((pkg + ".di", "StartupModule", "SingletonComponent", [], False))
    m.strings += [("app_name", "Synth"), ("app_channel_messages", "Messages")]
    # A Hilt test with a test module replacing a binding.
    text = fill('''
package «pkg»

import «core».common.DispatcherProvider
import dagger.hilt.android.testing.HiltAndroidRule
import dagger.hilt.android.testing.HiltAndroidTest
import javax.inject.Inject
import org.junit.Assert.assertNotNull
import org.junit.Before
import org.junit.Rule
import org.junit.Test

@HiltAndroidTest
class AppGraphTest {
    @get:Rule
    val hiltRule = HiltAndroidRule(this)

    @Inject
    lateinit var dispatchers: DispatcherProvider

    @Before
    fun setUp() {
        hiltRule.inject()
    }

    @Test
    fun graphBuilds() {
        assertNotNull(dispatchers.io)
    }
}
''', pkg=pkg, core=core)
    out.text("%s/AppGraphTest.kt" % m.atest_src, tidy(text), "android-test-kotlin")


def gen_benchmark(m, out):
    pkg = m.pkg
    text = fill('''
package «pkg»

import androidx.benchmark.macro.StartupMode
import androidx.benchmark.macro.StartupTimingMetric
import androidx.benchmark.macro.junit4.MacrobenchmarkRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class StartupBenchmark {
    @get:Rule
    val benchmarkRule = MacrobenchmarkRule()

    @Test
    fun coldStartup() =
        benchmarkRule.measureRepeated(
            packageName = "«app»",
            metrics = listOf(StartupTimingMetric()),
            iterations = ITERATIONS,
            startupMode = StartupMode.COLD,
        ) {
            pressHome()
            startActivityAndWait()
        }

    private companion object {
        const val ITERATIONS = 5
    }
}
''', pkg=pkg, app=BASE_PKG + ".app")
    out.text("%s/StartupBenchmark.kt" % m.src, tidy(text), "main-kotlin")


# --------------------------------------------------------------------------------------------
# Resources and manifests
# --------------------------------------------------------------------------------------------

def xml_escape(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("'", "\\'")


def gen_res(m, out):
    if not m.android or m.kind == "benchmark":
        return
    r = random.Random("res:" + m.rng_seed)
    res = m.dir + "/src/main/res"
    strings = list(m.strings)
    plurals = []
    if m.kind == "feature-impl":
        plurals.append(("%s_item_count" % m.name, "%d item", "%d items"))
    if strings or plurals:
        body = ["    <string name=\"%s\">%s</string>" % (k, xml_escape(v)) for k, v in strings]
        for k, one, other in plurals:
            body += ["    <plurals name=\"%s\">" % k, "        <item quantity=\"one\">%s</item>" % one,
                     "        <item quantity=\"other\">%s</item>" % other, "    </plurals>"]
        out.text(res + "/values/strings.xml", '<?xml version="1.0" encoding="utf-8"?>\n<resources>\n%s\n</resources>\n' % "\n".join(body), "resources-xml")
        missing = m.kind == "feature-impl" and r.random() < 0.06
        for i, loc in enumerate(LOCALES):
            items = strings[:-1] if (missing and i == 0) else strings
            tb = ["    <string name=\"%s\">%s</string>" % (k, xml_escape("[%s] %s" % (loc, v))) for k, v in items]
            for k, one, other in plurals:
                if loc == "ja":
                    tb += ["    <plurals name=\"%s\">" % k, "        <item quantity=\"other\">%%d 件</item>", "    </plurals>"]
                elif loc in ("fr", "es", "pt-rBR"):
                    tb += ["    <plurals name=\"%s\">" % k, "        <item quantity=\"one\">[%s] %s</item>" % (loc, one),
                           "        <item quantity=\"many\">[%s] %s</item>" % (loc, other),
                           "        <item quantity=\"other\">[%s] %s</item>" % (loc, other), "    </plurals>"]
                else:
                    tb += ["    <plurals name=\"%s\">" % k, "        <item quantity=\"one\">[%s] %s</item>" % (loc, one),
                           "        <item quantity=\"other\">[%s] %s</item>" % (loc, other), "    </plurals>"]
            out.text(res + "/values-%s/strings.xml" % loc, '<?xml version="1.0" encoding="utf-8"?>\n<resources>\n%s\n</resources>\n' % "\n".join(tb).replace("%%d", "%d"), "resources-xml")
    if m.kind == "feature-impl" and m.layouts:
        out.text(res + "/values/dimens.xml", fill('''<?xml version="1.0" encoding="utf-8"?>
<resources>
    <dimen name="«n»_padding">16dp</dimen>
    <dimen name="«n»_row_height">56dp</dimen>
</resources>
''', n=m.name), "resources-xml")
        out.text(res + "/drawable/ic_%s.xml" % m.name, fill('''<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#FF000000"
        android:pathData="M«a»,«b»L«c»,«d»L«e»,«f»Z" />
</vector>
''', a=r.randint(1, 22), b=r.randint(1, 22), c=r.randint(1, 22), d=r.randint(1, 22), e=r.randint(1, 22), f=r.randint(1, 22)), "resources-xml")
        for layout in m.layouts:
            hard = r.random() < 0.3
            out.text(res + "/layout/%s.xml" % layout, fill('''<?xml version="1.0" encoding="utf-8"?>
<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"
    android:layout_width="match_parent"
    android:layout_height="match_parent"
    android:orientation="vertical"
    android:padding="@dimen/«n»_padding">

    <ImageView
        android:id="@+id/«n»_icon"
        android:layout_width="48dp"
        android:layout_height="48dp"
        «cd»
        android:src="@drawable/ic_«n»" />

    <TextView
        android:id="@+id/«n»_heading"
        android:layout_width="wrap_content"
        android:layout_height="@dimen/«n»_row_height"
        android:text="«text»" />

    <Button
        android:id="@+id/«n»_refresh"
        android:layout_width="wrap_content"
        android:layout_height="wrap_content"
        android:text="@string/«n»_title" />
</LinearLayout>
''', n=m.name, text=("Refresh now" if hard else "@string/%s_fragment_heading" % m.name),
                cd=("android:importantForAccessibility=\"no\"" if r.random() > 0.3 else "android:scaleType=\"center\"")), "resources-xml")
    if m.kind == "core" and m.name == "designsystem":
        out.text(res + "/values/colors.xml", '''<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="synth_primary">#FF3F51B5</color>
    <color name="synth_secondary">#FF009688</color>
    <color name="synth_background">#FFFFFFFF</color>
    <color name="synth_background_dark">#FF121212</color>
</resources>
''', "resources-xml")
        out.text(res + "/values/themes.xml", '''<?xml version="1.0" encoding="utf-8"?>
<resources>
    <style name="Theme.Synth" parent="android:Theme.Material.Light.NoActionBar">
        <item name="android:colorPrimary">@color/synth_primary</item>
        <item name="android:colorAccent">@color/synth_secondary</item>
        <item name="android:windowBackground">@color/synth_background</item>
        <item name="android:statusBarColor">@android:color/transparent</item>
    </style>
</resources>
''', "resources-xml")
        out.text(res + "/values-night/themes.xml", '''<?xml version="1.0" encoding="utf-8"?>
<resources>
    <style name="Theme.Synth" parent="android:Theme.Material.NoActionBar">
        <item name="android:colorPrimary">@color/synth_primary</item>
        <item name="android:colorAccent">@color/synth_secondary</item>
        <item name="android:windowBackground">@color/synth_background_dark</item>
        <item name="android:statusBarColor">@android:color/transparent</item>
    </style>
</resources>
''', "resources-xml")
    if m.kind == "app":
        out.text(res + "/drawable/ic_notification.xml", '''<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:tint="?android:attr/colorControlNormal"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="@android:color/white"
        android:pathData="M12,22c1.1,0 2,-0.9 2,-2h-4c0,1.1 0.9,2 2,2zM18,16v-5c0,-3.07 -1.64,-5.64 -4.5,-6.32V4c0,-0.83 -0.67,-1.5 -1.5,-1.5s-1.5,0.67 -1.5,1.5v0.68C7.63,5.36 6,7.92 6,11v5l-2,2v1h16v-1l-2,-2z" />
</vector>
''', "resources-xml")
        out.text(res + "/drawable/ic_launcher_foreground.xml", '''<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <path
        android:fillColor="#FFFFFF"
        android:pathData="M54,30L78,78L30,78Z" />
</vector>
''', "resources-xml")
        out.text(res + "/values/ic_launcher_background.xml", '''<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="ic_launcher_background">#FF3F51B5</color>
</resources>
''', "resources-xml")
        for name in ("ic_launcher", "ic_launcher_round"):
            out.text(res + "/mipmap-anydpi-v26/%s.xml" % name, '''<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background" />
    <foreground android:drawable="@drawable/ic_launcher_foreground" />
    <monochrome android:drawable="@drawable/ic_launcher_foreground" />
</adaptive-icon>
''', "resources-xml")
            for dens, px in (("mdpi", 48), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)):
                out.binary(res + "/mipmap-%s/%s.png" % (dens, name), png(px, px, (63, 81, 181) if name == "ic_launcher" else (0, 150, 136)), "resources-binary")
        out.text(res + "/xml/network_security_config.xml", '''<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
    <base-config cleartextTrafficPermitted="false" />
    <domain-config cleartextTrafficPermitted="true">
        <domain includeSubdomains="true">10.0.2.2</domain>
    </domain-config>
</network-security-config>
''', "resources-xml")
        out.text(res + "/xml/data_extraction_rules.xml", '''<?xml version="1.0" encoding="utf-8"?>
<data-extraction-rules>
    <cloud-backup>
        <exclude domain="sharedpref" path="." />
    </cloud-backup>
    <device-transfer>
        <include domain="database" path="." />
    </device-transfer>
</data-extraction-rules>
''', "resources-xml")
        out.text(res + "/xml/backup_rules.xml", '''<?xml version="1.0" encoding="utf-8"?>
<full-backup-content>
    <exclude domain="sharedpref" path="." />
</full-backup-content>
''', "resources-xml")
        out.text(res + "/xml/file_paths.xml", '''<?xml version="1.0" encoding="utf-8"?>
<paths>
    <cache-path name="shared" path="shared/" />
    <files-path name="exports" path="exports/" />
</paths>
''', "resources-xml")
        out.text(res + "/raw/licenses.json", json.dumps([{"name": n, "license": "Apache-2.0"} for n in
                                                       ("dagger", "room", "moshi", "okhttp", "retrofit", "compose")], indent=2) + "\n", "resources-xml")


def gen_manifest(m, out):
    if not m.android:
        return
    path = m.dir + "/src/main/AndroidManifest.xml"
    r = random.Random("manifest:" + m.rng_seed)
    if m.kind == "app":
        receivers = []
        text = '''<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:tools="http://schemas.android.com/tools">

    <uses-permission android:name="android.permission.INTERNET" />
    <uses-permission android:name="android.permission.ACCESS_NETWORK_STATE" />
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
    <uses-permission android:name="android.permission.RECEIVE_BOOT_COMPLETED" />
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_DATA_SYNC" />
    <uses-permission android:name="android.permission.CAMERA" />

    <uses-feature
        android:name="android.hardware.camera"
        android:required="false" />

    <application
        android:name=".SynthApplication"
        android:allowBackup="true"
        android:dataExtractionRules="@xml/data_extraction_rules"
        android:fullBackupContent="@xml/backup_rules"
        android:icon="@mipmap/ic_launcher"
        android:label="@string/app_name"
        android:networkSecurityConfig="@xml/network_security_config"
        android:roundIcon="@mipmap/ic_launcher_round"
        android:supportsRtl="true"
        android:theme="@style/Theme.Synth">

        <activity
            android:name=".MainActivity"
            android:exported="true"
            android:windowSoftInputMode="adjustResize">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
            <intent-filter android:autoVerify="true">
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.DEFAULT" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="https" />
                <data android:host="synth.dev" />
            </intent-filter>
        </activity>

        <receiver
            android:name=".receiver.BootReceiver"
            android:exported="false">
            <intent-filter>
                <action android:name="android.intent.action.BOOT_COMPLETED" />
            </intent-filter>
        </receiver>

        <service
            android:name=".service.SynthMessagingService"
            android:exported="false"
            android:foregroundServiceType="dataSync" />

        <provider
            android:name="androidx.core.content.FileProvider"
            android:authorities="${applicationId}.files"
            android:exported="false"
            android:grantUriPermissions="true">
            <meta-data
                android:name="android.support.FILE_PROVIDER_PATHS"
                android:resource="@xml/file_paths" />
        </provider>

        <provider
            android:name="androidx.startup.InitializationProvider"
            android:authorities="${applicationId}.androidx-startup"
            android:exported="false"
            tools:node="merge">
            <meta-data
                android:name="androidx.work.WorkManagerInitializer"
                android:value="androidx.startup"
                tools:node="remove" />
        </provider>
    </application>

</manifest>
'''
        out.text(path, text, "manifests")
        return
    comps = []
    for pkg, name, kind, _ in m.entry_points:
        rel = "." + name if pkg == m.pkg else pkg[len(m.pkg):] + "." + name
        if kind == "activity":
            comps.append('''        <activity
            android:name="%s"
            android:exported="false"
            android:theme="@style/Theme.Synth" />''' % rel)
        elif kind == "service":
            exported = r.random() < 0.3
            if exported:
                comps.append('''        <service
            android:name="%s"
            android:exported="true">
            <intent-filter>
                <action android:name="%s.action.SYNC" />
            </intent-filter>
        </service>''' % (rel, m.pkg))
            else:
                comps.append('''        <service
            android:name="%s"
            android:exported="false" />''' % rel)
        elif kind == "receiver":
            comps.append('''        <receiver
            android:name="%s"
            android:exported="false">
            <intent-filter>
                <action android:name="%s.action.REFRESH" />
                <action android:name="android.intent.action.LOCALE_CHANGED" />
            </intent-filter>
        </receiver>''' % (rel, m.pkg))
    if comps:
        text = '''<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">

    <application>
%s
    </application>

</manifest>
''' % "\n\n".join(comps)
    else:
        text = '''<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" />
'''
    out.text(path, text, "manifests")


# --------------------------------------------------------------------------------------------
# Generated code under build/: what KSP, kapt, Hilt, Room and Moshi write
# --------------------------------------------------------------------------------------------

DAGGER_HEADER = '''@ScopeMetadata«scope»
@QualifierMetadata
@DaggerGenerated
@Generated(
    value = "dagger.internal.codegen.ComponentProcessor",
    comments = "https://dagger.dev"
)
@SuppressWarnings({
    "unchecked",
    "rawtypes",
    "KotlinInternal",
    "KotlinInternalInJava",
    "cast",
    "deprecation",
    "nullness:initialization.field.uninitialized"
})'''


def java_type(simple):
    if simple.startswith("Set<"):
        return "Set<%s>" % simple[4:-1]
    return {"Int": "Integer", "String": "String"}.get(simple, simple)


def dagger_factory(inj):
    pkg, name, params = inj["pkg"], inj["name"], inj["params"]
    imps = {"dagger.internal.DaggerGenerated", "dagger.internal.Factory", "dagger.internal.Provider", "dagger.internal.QualifierMetadata",
            "dagger.internal.ScopeMetadata", "javax.annotation.processing.Generated"}
    for _, t, fq in params:
        if "." in fq and not fq.startswith("java.lang.") and fq.rsplit(".", 1)[0] != pkg and not t.startswith("Set<"):
            imps.add(fq)
        if t.startswith("Set<"):
            imps.add("java.util.Set")
    fields = "\n\n".join("  private final Provider<%s> %sProvider;" % (java_type(t), n) for n, t, _ in params)
    ctor_params = ", ".join("Provider<%s> %sProvider" % (java_type(t), n) for n, t, _ in params)
    assigns = "\n".join("    this.%sProvider = %sProvider;" % (n, n) for n, _, _ in params)
    gets = ", ".join("%sProvider.get()" % n for n, _, _ in params)
    args = ", ".join("%sProvider" % n for n, _, _ in params)
    ni_params = ", ".join("%s %s" % (java_type(t), n) for n, t, _ in params)
    ni_args = ", ".join(n for n, _, _ in params)
    scope = '("javax.inject.Singleton")' if inj.get("scope") == "Singleton" else ""
    if not params:
        body = fill('''
  @Override
  public «name» get() {
    return newInstance();
  }

  public static «name»_Factory create() {
    return InstanceHolder.INSTANCE;
  }

  public static «name» newInstance() {
    return new «name»();
  }

  private static final class InstanceHolder {
    static final «name»_Factory INSTANCE = new «name»_Factory();
  }''', name=name)
        fields_block = ""
    else:
        body = fill('''
  private «name»_Factory(«ctor_params») {
«assigns»
  }

  @Override
  public «name» get() {
    return newInstance(«gets»);
  }

  public static «name»_Factory create(«ctor_params») {
    return new «name»_Factory(«args»);
  }

  public static «name» newInstance(«ni_params») {
    return new «name»(«ni_args»);
  }''', name=name, ctor_params=ctor_params, assigns=assigns, gets=gets, args=args, ni_params=ni_params, ni_args=ni_args)
        fields_block = fields + "\n"
    return fill('''package «pkg»;

«imports»

«header»
public final class «name»_Factory implements Factory<«name»> {
«fields»«body»
}
''', pkg=pkg, imports="\n".join("import %s;" % i for i in sorted(imps)), header=fill(DAGGER_HEADER, scope=scope),
                name=name, fields=fields_block, body=body)


def aggregated_deps(pkg, name, component, kind="modules", test=None):
    flat = "_" + (pkg + "." + name).replace(".", "_")
    return flat, fill('''package hilt_aggregated_deps;

import dagger.hilt.processor.internal.aggregateddeps.AggregatedDeps;
import javax.annotation.processing.Generated;

/**
 * This class should only be referenced by generated code! This class aggregates information across multiple compilations.
 */
@AggregatedDeps(
    components = "«component»",
    «kind» = "«fq»"
)
@Generated("dagger.hilt.processor.internal.aggregateddeps.AggregatedDepsGenerator")
public class «flat» {
}
''', component=component, kind=kind, fq=pkg + "." + name, flat=flat)


COMPONENTS = {"SingletonComponent": "dagger.hilt.components.SingletonComponent",
              "ViewModelComponent": "dagger.hilt.android.components.ViewModelComponent",
              "ActivityComponent": "dagger.hilt.android.components.ActivityComponent",
              "FragmentComponent": "dagger.hilt.android.components.FragmentComponent",
              "ServiceComponent": "dagger.hilt.android.components.ServiceComponent"}


def hilt_vm_files(pkg, name):
    files = {}
    files[name + "_HiltModules"] = fill('''package «pkg»;

import dagger.Binds;
import dagger.Module;
import dagger.Provides;
import dagger.hilt.InstallIn;
import dagger.hilt.android.components.ActivityRetainedComponent;
import dagger.hilt.android.components.ViewModelComponent;
import dagger.hilt.android.internal.lifecycle.HiltViewModelMap;
import dagger.hilt.codegen.OriginatingElement;
import dagger.multibindings.IntoMap;
import dagger.multibindings.LazyClassKey;
import java.lang.Boolean;
import javax.annotation.processing.Generated;

@Generated("dagger.hilt.android.processor.internal.viewmodel.ViewModelProcessor")
@OriginatingElement(
    topLevelClass = «name».class
)
public final class «name»_HiltModules {
  private «name»_HiltModules() {
  }

  @Module
  @InstallIn(ViewModelComponent.class)
  public abstract static class BindsModule {
    private BindsModule() {
    }

    @Binds
    @IntoMap
    @LazyClassKey(«name».class)
    @HiltViewModelMap
    public abstract ViewModel binds(«name» vm);
  }

  @Module
  @InstallIn(ActivityRetainedComponent.class)
  public static final class KeyModule {
    private KeyModule() {
    }

    @Provides
    @IntoMap
    @LazyClassKey(«name».class)
    @HiltViewModelMap.KeySet
    public static boolean provide() {
      return true;
    }
  }
}
''', pkg=pkg, name=name).replace("import java.lang.Boolean;\n", "import androidx.lifecycle.ViewModel;\n")
    files[name + "_HiltModules_KeyModule_Provide_LazyMapKey"] = fill('''package «pkg»;

import dagger.internal.DaggerGenerated;
import dagger.internal.IdentifierNameString;
import dagger.internal.KeepFieldType;
import javax.annotation.processing.Generated;

@IdentifierNameString
@DaggerGenerated
@Generated(
    value = "dagger.internal.codegen.ComponentProcessor",
    comments = "https://dagger.dev"
)
@SuppressWarnings({
    "unchecked",
    "rawtypes",
    "KotlinInternal",
    "KotlinInternalInJava",
    "cast",
    "deprecation",
    "nullness:initialization.field.uninitialized"
})
public final class «name»_HiltModules_KeyModule_Provide_LazyMapKey {
  /*
   * This class should only be referenced by generated code! This class keeps the lazy key alive.
   */
  public static String lazyClassKeyName = "«fq»";

  @KeepFieldType
  static «name» keepFieldType;
}
''', pkg=pkg, name=name, fq=pkg + "." + name)
    files[name + "_HiltModules_BindsModule_Binds_LazyMapKey"] = files[name + "_HiltModules_KeyModule_Provide_LazyMapKey"].replace(
        "_KeyModule_Provide_LazyMapKey", "_BindsModule_Binds_LazyMapKey")
    files[name + "_HiltModules_KeyModule_ProvideFactory"] = fill('''package «pkg»;

import dagger.internal.DaggerGenerated;
import dagger.internal.Factory;
import dagger.internal.QualifierMetadata;
import dagger.internal.ScopeMetadata;
import javax.annotation.processing.Generated;

«header»
public final class «name»_HiltModules_KeyModule_ProvideFactory implements Factory<Boolean> {
  @Override
  public Boolean get() {
    return provide();
  }

  public static «name»_HiltModules_KeyModule_ProvideFactory create() {
    return InstanceHolder.INSTANCE;
  }

  public static boolean provide() {
    return «name»_HiltModules.KeyModule.provide();
  }

  private static final class InstanceHolder {
    static final «name»_HiltModules_KeyModule_ProvideFactory INSTANCE = new «name»_HiltModules_KeyModule_ProvideFactory();
  }
}
''', pkg=pkg, name=name, header=fill(DAGGER_HEADER, scope=""))
    return files


ENTRY_BASES = {"activity": ("ComponentActivity", "androidx.activity.ComponentActivity", "ActivityComponentManager", "ActivityComponent", "ActivityGenerator"),
               "fragment": ("Fragment", "androidx.fragment.app.Fragment", "FragmentComponentManager", "FragmentComponent", "FragmentGenerator"),
               "service": ("Service", "android.app.Service", "ServiceComponentManager", "ServiceComponent", "ServiceGenerator"),
               "receiver": ("BroadcastReceiver", "android.content.BroadcastReceiver", None, "SingletonComponent", "BroadcastReceiverGenerator")}


def hilt_entry_files(pkg, name, kind, fields):
    base, base_fq, manager, component, generator = ENTRY_BASES[kind]
    files = {}
    files["Hilt_" + name] = fill('''package «pkg»;

import android.content.Context;
import dagger.hilt.android.internal.managers.«manager»;
import dagger.hilt.internal.GeneratedComponentManagerHolder;
import dagger.hilt.internal.UnsafeCasts;
import «base_fq»;
import java.lang.Object;
import java.lang.Override;
import javax.annotation.processing.Generated;

/**
 * A generated base class to be extended by the @dagger.hilt.android.AndroidEntryPoint annotated class. If using the Gradle plugin, this is swapped as the base class via bytecode transformation.
 */
@Generated("dagger.hilt.android.processor.internal.androidentrypoint.«generator»")
public abstract class Hilt_«name» extends «base» implements GeneratedComponentManagerHolder {
  private volatile «manager» componentManager;

  private final Object componentManagerLock = new Object();

  private boolean injected = false;

  Hilt_«name»() {
    super();
  }

  @Override
  public final «manager» componentManager() {
    if (componentManager == null) {
      synchronized (componentManagerLock) {
        if (componentManager == null) {
          componentManager = createComponentManager();
        }
      }
    }
    return componentManager;
  }

  protected «manager» createComponentManager() {
    return new «manager»(this);
  }

  @Override
  public final Object generatedComponent() {
    return this.componentManager().generatedComponent();
  }

  protected void inject() {
    if (!injected) {
      injected = true;
      ((«name»_GeneratedInjector) this.generatedComponent()).inject«name»(UnsafeCasts.<«name»>unsafeCast(this));
    }
  }
}
''', pkg=pkg, name=name, base=base, base_fq=base_fq, manager=manager or "BroadcastReceiverComponentManager", generator=generator)
    files[name + "_GeneratedInjector"] = fill('''package «pkg»;

import dagger.hilt.InstallIn;
import dagger.hilt.android.components.«component»;
import dagger.hilt.codegen.OriginatingElement;
import dagger.hilt.internal.GeneratedEntryPoint;
import javax.annotation.processing.Generated;

@OriginatingElement(
    topLevelClass = «name».class
)
@GeneratedEntryPoint
@InstallIn(«component».class)
@Generated("dagger.hilt.android.processor.internal.androidentrypoint.InjectorEntryPointGenerator")
public interface «name»_GeneratedInjector {
  void inject«name»(«name» «lname»);
}
''', pkg=pkg, name=name, lname=low(name), component=component)
    if fields:
        injects = "\n\n".join(fill('''  @InjectedFieldSignature("«fq».«f»")
  public static void inject«F»(«name» instance, «t» «f») {
    instance.«f» = «f»;
  }''', fq=pkg + "." + name, f=f, F=cap(f), name=name, t=java_type(t)) for f, t, _ in fields)
        provs = "\n\n".join("  private final Provider<%s> %sProvider;" % (java_type(t), f) for f, t, _ in fields)
        files[name + "_MembersInjector"] = fill('''package «pkg»;

import dagger.MembersInjector;
import dagger.internal.DaggerGenerated;
import dagger.internal.InjectedFieldSignature;
import dagger.internal.Provider;
import dagger.internal.QualifierMetadata;
import javax.annotation.processing.Generated;

@QualifierMetadata
@DaggerGenerated
@Generated(
    value = "dagger.internal.codegen.ComponentProcessor",
    comments = "https://dagger.dev"
)
public final class «name»_MembersInjector implements MembersInjector<«name»> {
«provs»

  @Override
  public void injectMembers(«name» instance) {
«calls»
  }

«injects»
}
''', pkg=pkg, name=name, provs=provs, injects=injects,
            calls="\n".join("    inject%s(instance, %sProvider.get());" % (cap(f), f) for f, _, _ in fields))
    return files


def module_factories(pkg, mod, provides, companion):
    files = {}
    for p in provides:
        cls = "%s_%sProvide%sFactory" % (mod, "Companion_" if companion else "", p)
        files[cls] = fill('''package «pkg»;

import dagger.internal.DaggerGenerated;
import dagger.internal.Factory;
import dagger.internal.Preconditions;
import dagger.internal.QualifierMetadata;
import dagger.internal.ScopeMetadata;
import javax.annotation.processing.Generated;

«header»
public final class «cls» implements Factory<Object> {
  @Override
  public Object get() {
    return provide«p»();
  }

  public static «cls» create() {
    return InstanceHolder.INSTANCE;
  }

  public static Object provide«p»() {
    return Preconditions.checkNotNullFromProvides(«mod».«comp»provide«p»());
  }

  private static final class InstanceHolder {
    static final «cls» INSTANCE = new «cls»();
  }
}
''', pkg=pkg, cls=cls, p=p, mod=mod, comp="Companion." if companion else "", header=fill(DAGGER_HEADER, scope=""))
    return files


def room_dao_impl(pkg, dao, ent, e):
    cols = [("id", "String")] + [("status", "String")] + e.fields
    col_names = ",".join("`%s`" % snake(n) for n, _ in cols)
    qs = ",".join("?" for _ in cols)
    binds = []
    for i, (n, t) in enumerate(cols, 1):
        if t == "String":
            binds.append("        statement.bindText(%d, entity.%s)" % (i, n))
        elif t == "String?":
            binds += ["        val _tmp%s: String? = entity.%s" % (cap(n), n), "        if (_tmp%s == null) {" % cap(n),
                      "          statement.bindNull(%d)" % i, "        } else {", "          statement.bindText(%d, _tmp%s)" % (i, cap(n)), "        }"]
        elif t in ("Long", "Int"):
            binds.append("        statement.bindLong(%d, entity.%s%s)" % (i, n, ".toLong()" if t == "Int" else ""))
        elif t == "Double":
            binds.append("        statement.bindDouble(%d, entity.%s)" % (i, n))
        else:
            binds += ["        val _tmp_%d: Int = if (entity.%s) 1 else 0" % (i, n), "        statement.bindLong(%d, _tmp_%d.toLong())" % (i, i)]
    reads = []
    idx = []
    for n, t in cols:
        idx.append("        val _columnIndexOf%s: Int = getColumnIndexOrThrow(_stmt, \"%s\")" % (cap(n), snake(n)))
        get = {"String": "_stmt.getText(_columnIndexOf%s)", "Long": "_stmt.getLong(_columnIndexOf%s)",
               "Int": "_stmt.getLong(_columnIndexOf%s).toInt()", "Double": "_stmt.getDouble(_columnIndexOf%s)",
               "Boolean": "_stmt.getLong(_columnIndexOf%s).toInt() != 0"}
        if t == "String?":
            reads += ["          val _tmp%s: String?" % cap(n), "          if (_stmt.isNull(_columnIndexOf%s)) {" % cap(n),
                      "            _tmp%s = null" % cap(n), "          } else {", "            _tmp%s = _stmt.getText(_columnIndexOf%s)" % (cap(n), cap(n)), "          }"]
        else:
            reads.append("          val _tmp%s: %s = %s" % (cap(n), t, get[t] % cap(n)))
    build = "          _item = %s(%s)" % (ent, ",".join("_tmp%s" % cap(n) for n, _ in cols))
    return fill('''package «pkg»

import androidx.room.EntityInsertAdapter
import androidx.room.EntityUpsertAdapter
import androidx.room.RoomDatabase
import androidx.room.coroutines.createFlow
import androidx.room.util.getColumnIndexOrThrow
import androidx.room.util.performSuspending
import androidx.sqlite.SQLiteStatement
import javax.`annotation`.processing.Generated
import kotlin.Boolean
import kotlin.Double
import kotlin.Int
import kotlin.Long
import kotlin.String
import kotlin.Suppress
import kotlin.Unit
import kotlin.collections.List
import kotlin.collections.MutableList
import kotlin.collections.mutableListOf
import kotlin.reflect.KClass
import kotlinx.coroutines.flow.Flow

@Generated(value = ["androidx.room.RoomProcessor"])
@Suppress(names = ["UNCHECKED_CAST", "DEPRECATION", "REDUNDANT_PROJECTION", "REMOVAL"])
public class «dao»_Impl(
  __db: RoomDatabase,
) : «dao» {
  private val __db: RoomDatabase

  private val __upsertAdapterOf«ent»: EntityUpsertAdapter<«ent»>
  init {
    this.__db = __db
    this.__upsertAdapterOf«ent» = EntityUpsertAdapter<«ent»>(object : EntityInsertAdapter<«ent»>() {
      protected override fun createQuery(): String = "INSERT INTO `«table»` («cols») VALUES («qs»)"

      protected override fun bind(statement: SQLiteStatement, entity: «ent») {
«binds»
      }
    }, object : androidx.room.EntityDeleteOrUpdateAdapter<«ent»>() {
      protected override fun createQuery(): String = "UPDATE `«table»` SET «sets» WHERE `id` = ?"

      protected override fun bind(statement: SQLiteStatement, entity: «ent») {
«binds»
        statement.bindText(«n1», entity.id)
      }
    })
  }

  public override suspend fun upsert(item: «ent»): Unit = performSuspending(__db, false, true) { _connection ->
    __upsertAdapterOf«ent».upsert(_connection, item)
  }

  public override suspend fun upsertAll(items: List<«ent»>): Unit = performSuspending(__db, false, true) { _connection ->
    __upsertAdapterOf«ent».upsert(_connection, items)
  }

  public override fun observeAll(): Flow<List<«ent»>> {
    val _sql: String = "SELECT * FROM «table» ORDER BY updated_at DESC"
    return createFlow(__db, false, arrayOf("«table»")) { _connection ->
      val _stmt: SQLiteStatement = _connection.prepare(_sql)
      try {
«idx»
        val _result: MutableList<«ent»> = mutableListOf()
        while (_stmt.step()) {
          val _item: «ent»
«reads»
«build»
          _result.add(_item)
        }
        _result
      } finally {
        _stmt.close()
      }
    }
  }

  public override fun observe(id: String): Flow<«ent»?> {
    val _sql: String = "SELECT * FROM «table» WHERE id = ? LIMIT 1"
    return createFlow(__db, false, arrayOf("«table»")) { _connection ->
      val _stmt: SQLiteStatement = _connection.prepare(_sql)
      try {
        var _argIndex: Int = 1
        _stmt.bindText(_argIndex, id)
«idx»
        val _result: «ent»?
        if (_stmt.step()) {
          val _item: «ent»
«reads»
«build»
          _result = _item
        } else {
          _result = null
        }
        _result
      } finally {
        _stmt.close()
      }
    }
  }

  public override suspend fun count(): Int {
    val _sql: String = "SELECT COUNT(*) FROM «table»"
    return performSuspending(__db, true, false) { _connection ->
      val _stmt: SQLiteStatement = _connection.prepare(_sql)
      try {
        val _result: Int
        if (_stmt.step()) {
          _result = _stmt.getLong(0).toInt()
        } else {
          _result = 0
        }
        _result
      } finally {
        _stmt.close()
      }
    }
  }

  public override suspend fun delete(id: String) {
    val _sql: String = "DELETE FROM «table» WHERE id = ?"
    return performSuspending(__db, false, true) { _connection ->
      val _stmt: SQLiteStatement = _connection.prepare(_sql)
      try {
        var _argIndex: Int = 1
        _stmt.bindText(_argIndex, id)
        _stmt.step()
      } finally {
        _stmt.close()
      }
    }
  }

  public companion object {
    public fun getRequiredConverters(): List<KClass<*>> = emptyList()
  }
}
''', pkg=pkg, dao=dao, ent=ent, table=e.table, cols=col_names, qs=qs, binds="\n".join(binds), idx="\n".join(idx),
                reads="\n".join(reads), build=build, n1=len(cols) + 1,
                sets=",".join("`%s` = ?" % snake(n) for n, _ in cols))


def room_db_impl(pkg, db, entities):
    creates = "\n".join('        connection.execSQL("CREATE TABLE IF NOT EXISTS `%s` (`id` TEXT NOT NULL, `status` TEXT NOT NULL, %s, PRIMARY KEY(`id`))")'
                        % (e.table, ", ".join("`%s` %s%s" % (snake(n), SQL_TYPES[t], "" if t.endswith("?") else " NOT NULL") for n, t in e.fields))
                        for e in entities)
    drops = "\n".join('        connection.execSQL("DROP TABLE IF EXISTS `%s`")' % e.table for e in entities)
    daos = "\n\n".join(fill('''  private val _«var»Dao: Lazy<«name»Dao> = lazy {
    «name»Dao_Impl(this)
  }''', var=e.var, name=e.name) for e in entities)
    overrides = "\n\n".join("  public override fun %sDao(): %sDao = _%sDao.value" % (e.var, e.name, e.var) for e in entities)
    tables = ", ".join('"%s"' % e.table for e in entities)
    return fill('''package «pkg»

import androidx.room.InvalidationTracker
import androidx.room.RoomOpenDelegate
import androidx.room.migration.AutoMigrationSpec
import androidx.room.migration.Migration
import androidx.room.util.TableInfo
import androidx.room.util.dropFtsSyncTriggers
import androidx.sqlite.SQLiteConnection
import androidx.sqlite.execSQL
import javax.`annotation`.processing.Generated
import kotlin.Lazy
import kotlin.String
import kotlin.Suppress
import kotlin.collections.List
import kotlin.collections.Map
import kotlin.collections.MutableList
import kotlin.collections.MutableMap
import kotlin.collections.Set
import kotlin.reflect.KClass

@Generated(value = ["androidx.room.RoomProcessor"])
@Suppress(names = ["UNCHECKED_CAST", "DEPRECATION", "REDUNDANT_PROJECTION", "REMOVAL"])
public class «db»_Impl : «db»() {
«daos»

  protected override fun createOpenDelegate(): RoomOpenDelegate {
    val _openDelegate: RoomOpenDelegate = object : RoomOpenDelegate(1, "«hash»", "«hash2»") {
      public override fun createAllTables(connection: SQLiteConnection) {
«creates»
        connection.execSQL("CREATE TABLE IF NOT EXISTS room_master_table (id INTEGER PRIMARY KEY,identity_hash TEXT)")
        connection.execSQL("INSERT OR REPLACE INTO room_master_table (id,identity_hash) VALUES(42, '«hash»')")
      }

      public override fun dropAllTables(connection: SQLiteConnection) {
«drops»
      }

      public override fun onCreate(connection: SQLiteConnection) {
      }

      public override fun onOpen(connection: SQLiteConnection) {
        internalInitInvalidationTracker(connection)
      }

      public override fun onPreMigrate(connection: SQLiteConnection) {
        dropFtsSyncTriggers(connection)
      }

      public override fun onPostMigrate(connection: SQLiteConnection) {
      }

      public override fun onValidateSchema(connection: SQLiteConnection): RoomOpenDelegate.ValidationResult = RoomOpenDelegate.ValidationResult(true, null)
    }
    return _openDelegate
  }

  protected override fun createInvalidationTracker(): InvalidationTracker {
    val _shadowTablesMap: MutableMap<String, String> = mutableMapOf()
    val _viewTables: MutableMap<String, Set<String>> = mutableMapOf()
    return InvalidationTracker(this, _shadowTablesMap, _viewTables, «tables»)
  }

  public override fun clearAllTables() {
    super.performClear(false, «tables»)
  }

  protected override fun getRequiredTypeConverterClasses(): Map<KClass<*>, List<KClass<*>>> = mutableMapOf()

  public override fun getRequiredAutoMigrationSpecClasses(): Set<KClass<out AutoMigrationSpec>> = mutableSetOf()

  public override fun createAutoMigrations(autoMigrationSpecs: Map<KClass<out AutoMigrationSpec>, AutoMigrationSpec>): List<Migration> = mutableListOf()

«overrides»
}
''', pkg=pkg, db=db, daos=daos, overrides=overrides, creates=creates, drops=drops, tables=tables,
                hash="%032x" % (abs(hash_str(db)) % (1 << 128)), hash2="%032x" % (abs(hash_str(db + "2")) % (1 << 128)))


def hash_str(s):
    h = 1469598103934665603
    for c in s.encode():
        h = ((h ^ c) * 1099511628211) & ((1 << 128) - 1)
    return h


def moshi_adapter(pkg, dto, e):
    fields = [("id", "String"), ("status", "String?")] + [(n, t) for n, t in e.fields]
    names = ", ".join('"%s"' % snake(n) for n, _ in fields)
    types = sorted(set(t for _, t in fields))
    adapters = []
    for t in types:
        base = t.rstrip("?")
        nn = "nullable" if t.endswith("?") else ""
        aname = (nn + base) if nn else low(base)
        adapters.append("  private val %sAdapter: JsonAdapter<%s> = moshi.adapter(%s::class.java, emptySet(), \"%s\")"
                        % (aname, t, base if base != "Int" else "Int", next(n for n, tt in fields if tt == t)))
    def aname(t):
        base = t.rstrip("?")
        return ("nullable" + base) if t.endswith("?") else low(base)
    reads = []
    for i, (n, t) in enumerate(fields):
        if t.endswith("?"):
            reads.append("        %d -> %s = %sAdapter.fromJson(reader)" % (i, n, aname(t)))
        else:
            reads.append('        %d -> %s = %sAdapter.fromJson(reader) ?: throw Util.unexpectedNull("%s", "%s", reader)' % (i, n, aname(t), n, snake(n)))
    decls = "\n".join("    var %s: %s = null" % (n, t if t.endswith("?") else t + "?") for n, t in fields)
    ctor = ",\n".join('        %s = %s%s' % (n, n, "" if t.endswith("?") else ' ?: throw Util.missingProperty("%s", "%s", reader)' % (n, snake(n)))
                      for n, t in fields)
    writes = "\n".join('    writer.name("%s")\n    %sAdapter.toJson(writer, value_.%s)' % (snake(n), aname(t), n) for n, t in fields)
    return fill('''// Code generated by moshi-kotlin-codegen. Do not edit.
@file:Suppress("DEPRECATION", "unused", "UNUSED_PARAMETER", "ClassName", "REDUNDANT_PROJECTION",
    "RedundantExplicitType", "LocalVariableName", "RedundantVisibilityModifier",
    "PLATFORM_CLASS_MAPPED_TO_KOTLIN", "IMPLICIT_NOTHING_TYPE_ARGUMENT_IN_RETURN_POSITION")

package «pkg»

import com.squareup.moshi.JsonAdapter
import com.squareup.moshi.JsonReader
import com.squareup.moshi.JsonWriter
import com.squareup.moshi.Moshi
import com.squareup.moshi.`internal`.Util
import java.lang.NullPointerException
import kotlin.String
import kotlin.Suppress
import kotlin.Unit
import kotlin.collections.emptySet
import kotlin.text.buildString

public class «dto»JsonAdapter(
  moshi: Moshi,
) : JsonAdapter<«dto»>() {
  private val options: JsonReader.Options = JsonReader.Options.of(«names»)

«adapters»

  public override fun toString(): String = buildString(«len») {
      append("GeneratedJsonAdapter(").append("«dto»").append(')') }

  public override fun fromJson(reader: JsonReader): «dto» {
«decls»
    reader.beginObject()
    while (reader.hasNext()) {
      when (reader.selectName(options)) {
«reads»
        -1 -> {
          // Unknown name, skip it.
          reader.skipName()
          reader.skipValue()
        }
      }
    }
    reader.endObject()
    return «dto»(
«ctor»
    )
  }

  public override fun toJson(writer: JsonWriter, value_: «dto»?) {
    if (value_ == null) {
      throw NullPointerException("value_ was null! Wrap in .nullSafe() to write nullable values.")
    }
    writer.beginObject()
«writes»
    writer.endObject()
  }
}
''', pkg=pkg, dto=dto, names=names, adapters="\n\n".join(adapters), len=len(dto) + 23, decls=decls, reads="\n".join(reads),
                ctor=ctor, writes=writes)


def kapt_stub(pkg, name):
    return fill('''package «pkg»;

@kotlin.Metadata(mv = {2, 2, 0}, k = 1, xi = 48, d1 = {"\\u0000\\u0012\\n\\u0002\\u0018\\u0002\\n\\u0002\\u0010\\u0000\\n\\u0002\\b\\u0003\\b\\u0007\\u0018\\u00002\\u00020\\u0001B\\u0007\\u00a2\\u0006\\u0004\\b\\u0002\\u0010\\u0003"}, d2 = {"L«path»;", "", "<init>", "()V", "«mod»_debug"})
public final class «name» {

    public «name»() {
        super();
    }
}
''', pkg=pkg, name=name, path=(pkg + "." + name).replace(".", "/"), mod=pkg.rsplit(".", 1)[-1])


VARIANTS = ("debug", "release")


def gen_build_dir(m, out, mods):
    """What `assembleDebug assembleRelease` leaves in m/build: each variant's generated sources,
    kapt stubs and intermediates (annotation processors run once per variant)."""
    for variant in VARIANTS:
        gen_variant_dir(m, out, mods, variant)


def gen_variant_dir(m, out, mods, variant):
    r = random.Random("build:%s:%s" % (variant, m.rng_seed))
    b = m.dir + "/build"
    kapt = "kapt" in m.codegen
    ksp = "ksp" in m.codegen
    hilt_on_kapt = kapt  # a kapt module runs Dagger/Hilt on kapt
    if hilt_on_kapt:
        java_root, java_cat = b + "/generated/source/kapt/" + variant, "generated:kapt-java"
    else:
        java_root, java_cat = b + "/generated/ksp/%s/java" % variant, "generated:ksp-java"
    # Room/Moshi: on ksp when the module has ksp, else on kapt (Room on kapt writes Java; we
    # write Kotlin for Moshi under kaptKotlin, the Room Java shapes are close enough to the KSP ones).
    if ksp:
        kt_root, kt_cat = b + "/generated/ksp/%s/kotlin" % variant, "generated:ksp-kotlin"
    else:
        kt_root, kt_cat = b + "/generated/source/kaptKotlin/" + variant, "generated:kapt-kotlin"

    def jpath(pkg, cls):
        return "%s/%s/%s.java" % (java_root, pkg.replace(".", "/"), cls)

    if m.hilt or m.kind == "app":
        for inj in m.inject:
            out.text(jpath(inj["pkg"], inj["name"] + "_Factory"), dagger_factory(inj), java_cat)
        for pkg, name, assisted in m.vms:
            for cls, text in hilt_vm_files(pkg, name).items():
                out.text(jpath(pkg, cls), text, java_cat)
            for kind, mod in (("modules", name + "_HiltModules.BindsModule"), ("modules", name + "_HiltModules.KeyModule")):
                flat, text = aggregated_deps(pkg, mod, COMPONENTS["ViewModelComponent" if "Binds" in mod else "SingletonComponent"])
                out.text(jpath("hilt_aggregated_deps", flat), text, java_cat)
        for pkg, name, params in m.assisted:
            out.text(jpath(pkg, name + "_Factory"), dagger_factory({"pkg": pkg, "name": name, "params": params}), java_cat)
            out.text(jpath(pkg, name + "_Factory_Impl"), fill('''package «pkg»;

import dagger.internal.DaggerGenerated;
import dagger.internal.InstanceFactory;
import dagger.internal.Provider;
import javax.annotation.processing.Generated;

@DaggerGenerated
@Generated(
    value = "dagger.internal.codegen.ComponentProcessor",
    comments = "https://dagger.dev"
)
public final class «name»_Factory_Impl implements «name».Factory {
  private final «name»_Factory delegateFactory;

  «name»_Factory_Impl(«name»_Factory delegateFactory) {
    this.delegateFactory = delegateFactory;
  }

  @Override
  public «name» create(String initialQuery) {
    return delegateFactory.get(initialQuery);
  }

  public static Provider<«name».Factory> createFactoryProvider(«name»_Factory delegateFactory) {
    return InstanceFactory.create(new «name»_Factory_Impl(delegateFactory));
  }
}
''', pkg=pkg, name=name), java_cat)
            for cls, text in hilt_vm_files(pkg, name).items():
                out.text(jpath(pkg, cls), text, java_cat)
        for pkg, name, kind, fields in m.entry_points:
            for cls, text in hilt_entry_files(pkg, name, kind, fields).items():
                out.text(jpath(pkg, cls), text, java_cat)
            flat, text = aggregated_deps(pkg, name + "_GeneratedInjector", COMPONENTS.get(ENTRY_BASES[kind][3], "dagger.hilt.components.SingletonComponent"), kind="entryPoints")
            out.text(jpath("hilt_aggregated_deps", flat), text, java_cat)
        for pkg, mod, comp, provides, companion in m.dagger_modules:
            for cls, text in module_factories(pkg, mod, provides, companion).items():
                out.text(jpath(pkg, cls), text, java_cat)
            flat, text = aggregated_deps(pkg, mod, COMPONENTS[comp])
            out.text(jpath("hilt_aggregated_deps", flat), text, java_cat)
        for pkg, name, params in m.workers:
            out.text(jpath(pkg, name + "_Factory"), dagger_factory({"pkg": pkg, "name": name, "params": params}), java_cat)
            out.text(jpath(pkg, name + "_AssistedFactory"), fill('''package «pkg»;

import androidx.hilt.work.WorkerAssistedFactory;
import dagger.assisted.AssistedFactory;
import javax.annotation.processing.Generated;

@Generated("androidx.hilt.AndroidXHiltProcessor")
@AssistedFactory
public interface «name»_AssistedFactory extends WorkerAssistedFactory<«name»> {
}
''', pkg=pkg, name=name), java_cat)
            out.text(jpath(pkg, name + "_HiltModule"), fill('''package «pkg»;

import androidx.hilt.work.WorkerAssistedFactory;
import androidx.work.ListenableWorker;
import dagger.Binds;
import dagger.Module;
import dagger.hilt.InstallIn;
import dagger.hilt.codegen.OriginatingElement;
import dagger.hilt.components.SingletonComponent;
import dagger.multibindings.IntoMap;
import dagger.multibindings.StringKey;
import javax.annotation.processing.Generated;

@Generated("androidx.hilt.AndroidXHiltProcessor")
@Module
@InstallIn(SingletonComponent.class)
@OriginatingElement(
    topLevelClass = «name».class
)
public interface «name»_HiltModule {
  @Binds
  @IntoMap
  @StringKey("«fq»")
  WorkerAssistedFactory<? extends ListenableWorker> bind(«name»_AssistedFactory factory);
}
''', pkg=pkg, name=name, fq=pkg + "." + name), java_cat)
            out.text(jpath(pkg, name + "_AssistedFactory_Impl"), fill('''package «pkg»;

import android.content.Context;
import androidx.work.WorkerParameters;
import dagger.internal.DaggerGenerated;
import dagger.internal.InstanceFactory;
import dagger.internal.Provider;
import javax.annotation.processing.Generated;

@DaggerGenerated
@Generated(
    value = "dagger.internal.codegen.ComponentProcessor",
    comments = "https://dagger.dev"
)
public final class «name»_AssistedFactory_Impl implements «name»_AssistedFactory {
  private final «name»_Factory delegateFactory;

  «name»_AssistedFactory_Impl(«name»_Factory delegateFactory) {
    this.delegateFactory = delegateFactory;
  }

  @Override
  public «name» create(Context context, WorkerParameters params) {
    return delegateFactory.get(context, params);
  }

  public static Provider<«name»_AssistedFactory> createFactoryProvider(«name»_Factory delegateFactory) {
    return InstanceFactory.create(new «name»_AssistedFactory_Impl(delegateFactory));
  }
}
''', pkg=pkg, name=name), java_cat)
    elif m.kind in ("domain", "core-jvm"):
        # A JVM module with javax.inject only still runs Dagger's processor in many apps (for the
        # factories of its @Inject classes); on ksp.
        for inj in m.inject:
            if variant == "debug":  # a JVM module has one source set, `main`
                out.text("%s/generated/ksp/main/java/%s/%s_Factory.java" % (b, inj["pkg"].replace(".", "/"), inj["name"]), dagger_factory(inj), "generated:ksp-java")
    for pkg, dao, ent, e in m.daos:
        out.text("%s/%s/%s_Impl.kt" % (kt_root, pkg.replace(".", "/"), dao), room_dao_impl(pkg, dao, ent, e), kt_cat)
    for pkg, db, ents in m.dbs:
        out.text("%s/%s/%s_Impl.kt" % (kt_root, pkg.replace(".", "/"), db), room_db_impl(pkg, db, ents), kt_cat)
    for pkg, dto, e in m.dtos:
        out.text("%s/%s/%sJsonAdapter.kt" % (kt_root, pkg.replace(".", "/"), dto), moshi_adapter(pkg, dto, e), kt_cat)
    # kapt stubs: one Java stub per Kotlin class, and the error type.
    if kapt:
        for pkg, name in m.classes:
            out.text("%s/tmp/kapt3/stubs/%s/%s/%s.java" % (b, variant, pkg.replace(".", "/"), name), kapt_stub(pkg, name), "generated:kapt-stubs")
        out.text("%s/tmp/kapt3/stubs/%s/error/NonExistentClass.java" % (b, variant), "package error;\n\npublic final class NonExistentClass {\n}\n", "generated:kapt-stubs")
        out.binary("%s/tmp/kapt3/incApCache/%s/apt-cache.bin" % (b, variant), bytes(r.getrandbits(8) for _ in range(512)), "build-intermediates")
    if ksp:
        out.binary("%s/kspCaches/%s/symbolLookups/file-to-id.tab" % (b, variant), bytes(r.getrandbits(8) for _ in range(256)), "build-intermediates")
    if m.android:
        out.text("%s/generated/res/resValues/%s/values/gradleResValues.xml" % (b, variant),
                 '<?xml version="1.0" encoding="utf-8"?>\n<resources>\n\n    <!-- Automatically generated file. DO NOT MODIFY -->\n\n</resources>\n', "generated:other")
        rtxt = "\n".join("int string %s 0x7f%06x" % (k, 0x100000 + i) for i, (k, _) in enumerate(m.strings))
        out.text("%s/intermediates/runtime_symbol_list/%s/process%sResources/R.txt" % (b, variant, cap(variant)), rtxt + "\n", "build-intermediates")
        manifest = os.path.join(out.root, m.dir, "src/main/AndroidManifest.xml")
        if os.path.exists(manifest):
            with open(manifest, encoding="utf-8") as f:
                txt = f.read()
            out.text("%s/intermediates/merged_manifest/%s/process%sMainManifest/AndroidManifest.xml" % (b, variant, cap(variant)),
                     txt.replace("<manifest ", '<manifest package="%s" ' % m.pkg, 1), "build-intermediates")
    if m.kind == "app" or (m.kind == "core" and m.name in ("network", "config")):
        out.text("%s/generated/source/buildConfig/%s/%s/BuildConfig.java" % (b, variant, m.pkg.replace(".", "/")), fill('''/**
 * Automatically generated file. DO NOT MODIFY
 */
package «pkg»;

public final class BuildConfig {
  public static final boolean DEBUG = «debug»;
  public static final String «extra»;
  public static final String BUILD_TYPE = "«variant»";
  public static final int VERSION_CODE = 4021;
  public static final String VERSION_NAME = "4.2.1";
  // Field from default config.
  public static final String API_BASE_URL = "https://api.synth.dev/";
}
''', pkg=m.pkg, variant=variant, debug='Boolean.parseBoolean("true")' if variant == "debug" else "false", extra=('APPLICATION_ID = "%s"' % m.pkg) if m.kind == "app" else ('LIBRARY_PACKAGE_NAME = "%s"' % m.pkg)), "generated:other")
    # Compiled classes: what kotlinc and javac left.
    for pkg, name in m.classes:
        out.binary("%s/tmp/kotlin-classes/%s/%s/%s.class" % (b, variant, pkg.replace(".", "/"), name), class_bytes(name, r, 600 + r.randint(0, 1400)), "build-intermediates")
    if m.kind == "app":
        gen_hilt_components(m, out, mods, java_cat, variant)


def gen_hilt_components(app, out, mods, cat, variant):
    """The app's Hilt component sources: the aggregated component interfaces and the Dagger
    implementation of the whole graph, which in a large Hilt app runs to tens of thousands of lines."""
    pkg = app.pkg
    root = app.dir + "/build/generated/hilt/component_sources/%s/" % variant + pkg.replace(".", "/")
    all_mods = sorted({"%s.%s" % (p, n) for m in mods for p, n, _, _, _ in m.dagger_modules})
    vm_mods = sorted({"%s.%s_HiltModules.BindsModule" % (p, n) for m in mods for p, n, _ in m.vms})
    eps = [(p, n, k) for m in mods for p, n, k, _ in m.entry_points]
    comps = fill('''package «pkg»;

import dagger.Binds;
import dagger.Component;
import dagger.Module;
import dagger.Subcomponent;
import dagger.hilt.android.components.ActivityComponent;
import dagger.hilt.android.components.ActivityRetainedComponent;
import dagger.hilt.android.components.FragmentComponent;
import dagger.hilt.android.components.ServiceComponent;
import dagger.hilt.android.components.ViewComponent;
import dagger.hilt.android.components.ViewModelComponent;
import dagger.hilt.android.components.ViewWithFragmentComponent;
import dagger.hilt.android.internal.builders.ActivityComponentBuilder;
import dagger.hilt.android.internal.builders.ActivityRetainedComponentBuilder;
import dagger.hilt.android.internal.builders.FragmentComponentBuilder;
import dagger.hilt.android.internal.builders.ServiceComponentBuilder;
import dagger.hilt.android.internal.builders.ViewModelComponentBuilder;
import dagger.hilt.android.internal.lifecycle.DefaultViewModelFactories;
import dagger.hilt.android.internal.lifecycle.HiltViewModelFactory;
import dagger.hilt.android.internal.lifecycle.HiltWrapper_DefaultViewModelFactories_ActivityModule;
import dagger.hilt.android.internal.lifecycle.HiltWrapper_HiltViewModelFactory_ActivityCreatorEntryPoint;
import dagger.hilt.android.internal.lifecycle.HiltWrapper_HiltViewModelFactory_ViewModelModule;
import dagger.hilt.android.internal.managers.ActivityComponentManager;
import dagger.hilt.android.internal.managers.FragmentComponentManager;
import dagger.hilt.android.internal.managers.HiltWrapper_ActivityRetainedComponentManager_ActivityRetainedComponentBuilderEntryPoint;
import dagger.hilt.android.internal.managers.HiltWrapper_ActivityRetainedComponentManager_ActivityRetainedLifecycleEntryPoint;
import dagger.hilt.android.internal.managers.HiltWrapper_ActivityRetainedComponentManager_LifecycleModule;
import dagger.hilt.android.internal.managers.HiltWrapper_SavedStateHandleModule;
import dagger.hilt.android.internal.managers.ServiceComponentManager;
import dagger.hilt.android.internal.modules.ApplicationContextModule;
import dagger.hilt.android.scopes.ActivityRetainedScoped;
import dagger.hilt.android.scopes.ActivityScoped;
import dagger.hilt.android.scopes.FragmentScoped;
import dagger.hilt.android.scopes.ServiceScoped;
import dagger.hilt.android.scopes.ViewModelScoped;
import dagger.hilt.components.SingletonComponent;
import dagger.hilt.internal.GeneratedComponent;
import dagger.hilt.migration.DisableInstallInCheck;
import javax.annotation.processing.Generated;
import javax.inject.Singleton;

@Generated("dagger.hilt.processor.internal.root.RootProcessor")
public final class SynthApplication_HiltComponents {
  private SynthApplication_HiltComponents() {
  }

  @Module(
      subcomponents = ServiceC.class
  )
  @DisableInstallInCheck
  @Generated("dagger.hilt.processor.internal.root.RootProcessor")
  abstract interface ServiceCBuilderModule {
    @Binds
    ServiceComponentBuilder bind(ServiceC.Builder builder);
  }

  @Component(
      modules = {
          ApplicationContextModule.class,
          HiltWrapper_FragmentGetContextFix_FragmentGetContextFixModule.class,
«singleton_modules»
          ActivityRetainedCBuilderModule.class,
          ServiceCBuilderModule.class
      }
  )
  @Singleton
  public abstract static class SingletonC implements FragmentGetContextFix.FragmentGetContextFixEntryPoint,
      HiltWrapper_ActivityRetainedComponentManager_ActivityRetainedComponentBuilderEntryPoint,
      ServiceComponentManager.ServiceComponentBuilderEntryPoint,
      SingletonComponent,
      GeneratedComponent,
      SynthApplication_GeneratedInjector {
  }

  @Subcomponent(
      modules = {
          HiltWrapper_HiltViewModelFactory_ViewModelModule.class,
«vm_modules»
          HiltWrapper_SavedStateHandleModule.class
      }
  )
  @ViewModelScoped
  public abstract static class ViewModelC implements ViewModelComponent,
      HiltViewModelFactory.ViewModelFactoriesEntryPoint,
      GeneratedComponent {
    @Subcomponent.Builder
    abstract interface Builder extends ViewModelComponentBuilder {
    }
  }

  @Subcomponent
  @ActivityScoped
  public abstract static class ActivityC implements «activity_injectors»
      ActivityComponent,
      DefaultViewModelFactories.ActivityEntryPoint,
      HiltWrapper_HiltViewModelFactory_ActivityCreatorEntryPoint,
      FragmentComponentManager.FragmentComponentBuilderEntryPoint,
      GeneratedComponent {
    @Subcomponent.Builder
    abstract interface Builder extends ActivityComponentBuilder {
    }
  }

  @Subcomponent
  @FragmentScoped
  public abstract static class FragmentC implements «fragment_injectors»
      FragmentComponent,
      DefaultViewModelFactories.FragmentEntryPoint,
      GeneratedComponent {
    @Subcomponent.Builder
    abstract interface Builder extends FragmentComponentBuilder {
    }
  }

  @Subcomponent
  @ServiceScoped
  public abstract static class ServiceC implements «service_injectors»
      ServiceComponent,
      GeneratedComponent {
    @Subcomponent.Builder
    abstract interface Builder extends ServiceComponentBuilder {
    }
  }
}
''', pkg=pkg,
                 singleton_modules="\n".join("          %s.class," % x for x in all_mods),
                 vm_modules="\n".join("          %s.class," % x for x in vm_mods),
                 activity_injectors="".join("%s.%s_GeneratedInjector,\n      " % (p, n) for p, n, k in eps if k == "activity"),
                 fragment_injectors="".join("%s.%s_GeneratedInjector,\n      " % (p, n) for p, n, k in eps if k == "fragment"),
                 service_injectors="".join("%s.%s_GeneratedInjector,\n      " % (p, n) for p, n, k in eps if k == "service"))
    out.text(root + "/SynthApplication_HiltComponents.java", comps, "generated:hilt-components")
    # DaggerSynthApplication_HiltComponents_SingletonC: one provider per binding, a SwitchingProvider
    # case for each, and the members injection of every entry point.
    injs = [inj for m in mods for inj in m.inject]
    vms = [(p, n) for m in mods for p, n, a in m.vms if not a]
    lines = []
    for i, inj in enumerate(injs):
        fq = inj["pkg"] + "." + inj["name"]
        lines.append("    private Provider<%s> %sProvider;" % (fq, low(inj["name"]) + str(i)))
    cases = []
    for i, inj in enumerate(injs):
        fq = inj["pkg"] + "." + inj["name"]
        args = ", ".join("singletonCImpl.%sProvider.get()" % low(t.split("<")[-1].rstrip(">")) for _, t, _ in inj["params"])
        cases.append("          case %d: // %s\n          return (T) new %s(%s);\n" % (i, fq, fq, args))
    vm_lines = []
    for j, (p, n) in enumerate(vms):
        vm_lines.append("      private Provider<%s.%s> %sProvider;" % (p, n, low(n)))
    eps_injects = []
    for p, n, k in eps:
        eps_injects.append(fill('''    @Override
    public void inject«n»(«fq» «ln») {
      inject«n»2(«ln»);
    }

    @CanIgnoreReturnValue
    private «fq» inject«n»2(«fq» instance) {
      «fq»_MembersInjector.injectAnalytics(instance, singletonCImpl.analyticsTrackerProvider.get());
      return instance;
    }''', n=n, ln=low(n), fq=p + "." + n))
    text = fill('''package «pkg»;

import android.app.Activity;
import android.app.Service;
import android.view.View;
import androidx.fragment.app.Fragment;
import androidx.lifecycle.SavedStateHandle;
import androidx.lifecycle.ViewModel;
import com.google.errorprone.annotations.CanIgnoreReturnValue;
import dagger.hilt.android.ActivityRetainedLifecycle;
import dagger.hilt.android.ViewModelLifecycle;
import dagger.hilt.android.internal.builders.ActivityComponentBuilder;
import dagger.hilt.android.internal.builders.ActivityRetainedComponentBuilder;
import dagger.hilt.android.internal.builders.FragmentComponentBuilder;
import dagger.hilt.android.internal.builders.ServiceComponentBuilder;
import dagger.hilt.android.internal.builders.ViewComponentBuilder;
import dagger.hilt.android.internal.builders.ViewModelComponentBuilder;
import dagger.hilt.android.internal.builders.ViewWithFragmentComponentBuilder;
import dagger.hilt.android.internal.lifecycle.DefaultViewModelFactories;
import dagger.hilt.android.internal.lifecycle.DefaultViewModelFactories_InternalFactoryFactory_Factory;
import dagger.hilt.android.internal.managers.ActivityRetainedComponentManager_LifecycleModule_ProvideActivityRetainedLifecycleFactory;
import dagger.hilt.android.internal.managers.SavedStateHandleHolder;
import dagger.hilt.android.internal.modules.ApplicationContextModule;
import dagger.hilt.android.internal.modules.ApplicationContextModule_ProvideContextFactory;
import dagger.internal.DaggerGenerated;
import dagger.internal.DoubleCheck;
import dagger.internal.LazyClassKeyMap;
import dagger.internal.Preconditions;
import dagger.internal.Provider;
import dagger.internal.SetBuilder;
import java.util.Map;
import java.util.Set;
import javax.annotation.processing.Generated;

@DaggerGenerated
@Generated(
    value = "dagger.internal.codegen.ComponentProcessor",
    comments = "https://dagger.dev"
)
@SuppressWarnings({
    "unchecked",
    "rawtypes",
    "KotlinInternal",
    "KotlinInternalInJava",
    "cast",
    "deprecation",
    "nullness:initialization.field.uninitialized"
})
public final class DaggerSynthApplication_HiltComponents_SingletonC {
  private DaggerSynthApplication_HiltComponents_SingletonC() {
  }

  public static Builder builder() {
    return new Builder();
  }

  public static final class Builder {
    private ApplicationContextModule applicationContextModule;

    private Builder() {
    }

    public Builder applicationContextModule(ApplicationContextModule applicationContextModule) {
      this.applicationContextModule = Preconditions.checkNotNull(applicationContextModule);
      return this;
    }

    public SynthApplication_HiltComponents.SingletonC build() {
      Preconditions.checkBuilderRequirement(applicationContextModule, ApplicationContextModule.class);
      return new SingletonCImpl(applicationContextModule);
    }
  }

  private static final class ViewModelCImpl extends SynthApplication_HiltComponents.ViewModelC {
    private final SavedStateHandle savedStateHandle;

    private final SingletonCImpl singletonCImpl;

«vm_lines»

    private ViewModelCImpl(SingletonCImpl singletonCImpl, SavedStateHandle savedStateHandleParam,
        ViewModelLifecycle viewModelLifecycleParam) {
      this.singletonCImpl = singletonCImpl;
      this.savedStateHandle = savedStateHandleParam;
      initialize(savedStateHandleParam, viewModelLifecycleParam);
    }

    @SuppressWarnings("unchecked")
    private void initialize(final SavedStateHandle savedStateHandleParam,
        final ViewModelLifecycle viewModelLifecycleParam) {
«vm_inits»
    }

    @Override
    public Map<Class<?>, javax.inject.Provider<ViewModel>> getHiltViewModelMap() {
      return LazyClassKeyMap.<javax.inject.Provider<ViewModel>>of(ImmutableMap.<String, javax.inject.Provider<ViewModel>>builderWithExpectedSize(«nvm»)«vm_puts».build());
    }
  }

  private static final class ActivityCImpl extends SynthApplication_HiltComponents.ActivityC {
    private final SingletonCImpl singletonCImpl;

    private ActivityCImpl(SingletonCImpl singletonCImpl, Activity activityParam) {
      this.singletonCImpl = singletonCImpl;
    }

«ep_injects»
  }

  private static final class SingletonCImpl extends SynthApplication_HiltComponents.SingletonC {
    private final ApplicationContextModule applicationContextModule;

    private final SingletonCImpl singletonCImpl = this;

«lines»

    private SingletonCImpl(ApplicationContextModule applicationContextModuleParam) {
      this.applicationContextModule = applicationContextModuleParam;
      initialize(applicationContextModuleParam);
    }

    @SuppressWarnings("unchecked")
    private void initialize(final ApplicationContextModule applicationContextModuleParam) {
«inits»
    }

    private static final class SwitchingProvider<T> implements Provider<T> {
      private final SingletonCImpl singletonCImpl;

      private final int id;

      SwitchingProvider(SingletonCImpl singletonCImpl, int id) {
        this.singletonCImpl = singletonCImpl;
        this.id = id;
      }

      @SuppressWarnings("unchecked")
      @Override
      public T get() {
        switch (id) {
«cases»
          default: throw new AssertionError(id);
        }
      }
    }
  }
}
''', pkg=pkg, vm_lines="\n\n".join(vm_lines),
                vm_inits="\n".join("      this.%sProvider = new SwitchingProvider<>(singletonCImpl, this, %d);" % (low(n), j) for j, (p, n) in enumerate(vms)),
                nvm=len(vms), vm_puts="".join('.put("%s.%s", %sProvider)' % (p, n, low(n)) for p, n in vms),
                ep_injects="\n\n".join(eps_injects), lines="\n\n".join(lines),
                inits="\n".join("      this.%sProvider = DoubleCheck.provider(new SwitchingProvider<%s.%s>(singletonCImpl, %d));"
                                % (low(inj["name"]) + str(i), inj["pkg"], inj["name"], i) for i, inj in enumerate(injs)),
                cases="".join(cases))
    out.text(root + "/DaggerSynthApplication_HiltComponents_SingletonC.java", text, "generated:hilt-components")
    out.text(app.dir + "/build/generated/hilt/component_trees/" + variant + "/dagger/hilt/internal/componenttreedeps/_dev_synth_app_SynthApplication.java",
             fill('''package dagger.hilt.internal.componenttreedeps;

import dagger.hilt.internal.componenttreedeps.ComponentTreeDeps;
import javax.annotation.processing.Generated;

@ComponentTreeDeps(
    rootDeps = «pkg».SynthApplication.class,
    aggregatedDeps = {
«deps»
    }
)
@Generated("dagger.hilt.processor.internal.root.ComponentTreeDepsGenerator")
public final class _dev_synth_app_SynthApplication {
}
''', pkg=pkg, deps=",\n".join("        hilt_aggregated_deps._%s.class" % x.replace(".", "_") for x in all_mods)), "generated:hilt-components")
    out.text(app.dir + "/build/generated/ksp/%s/java/%s/Hilt_SynthApplication.java" % (variant, pkg.replace(".", "/")), fill('''package «pkg»;

import android.app.Application;
import dagger.hilt.android.internal.managers.ApplicationComponentManager;
import dagger.hilt.android.internal.managers.ComponentSupplier;
import dagger.hilt.android.internal.modules.ApplicationContextModule;
import dagger.hilt.internal.GeneratedComponentManagerHolder;
import dagger.hilt.internal.UnsafeCasts;
import java.lang.Object;
import java.lang.Override;
import javax.annotation.processing.Generated;

/**
 * A generated base class to be extended by the @dagger.hilt.android.HiltAndroidApp annotated class. If using the Gradle plugin, this is swapped as the base class via bytecode transformation.
 */
@Generated("dagger.hilt.android.processor.internal.androidentrypoint.ApplicationGenerator")
public abstract class Hilt_SynthApplication extends Application implements GeneratedComponentManagerHolder {
  private boolean injected = false;

  private final ApplicationComponentManager componentManager = new ApplicationComponentManager(new ComponentSupplier() {
    @Override
    public Object get() {
      return DaggerSynthApplication_HiltComponents_SingletonC.builder()
          .applicationContextModule(new ApplicationContextModule(Hilt_SynthApplication.this))
          .build();
    }
  });

  @Override
  public final ApplicationComponentManager componentManager() {
    return componentManager;
  }

  @Override
  public final Object generatedComponent() {
    return this.componentManager().generatedComponent();
  }

  @Override
  public void onCreate() {
    hiltInternalInject();
    super.onCreate();
  }

  protected void hiltInternalInject() {
    if (!injected) {
      injected = true;
      ((SynthApplication_GeneratedInjector) generatedComponent()).injectSynthApplication(UnsafeCasts.<SynthApplication>unsafeCast(this));
    }
  }
}
''', pkg=pkg), cat)
    out.binary(app.dir + "/build/outputs/apk/%s/app-%s.apk" % (variant, variant), b"PK\x03\x04" + bytes(random.Random("apk").getrandbits(8) for _ in range(64 * 1024)), "build-intermediates")


# --------------------------------------------------------------------------------------------
# Gradle build files, catalog, build-logic, configuration
# --------------------------------------------------------------------------------------------

CATALOG = '''[versions]
agp = "«agp»"
kotlin = "«kotlin»"
ksp = "«ksp»"
hilt = "«hilt»"
androidx-hilt = "1.3.0"
room = "«room»"
moshi = "«moshi»"
compose-bom = "«bom»"
coroutines = "«coroutines»"
lifecycle = "2.9.4"
navigation = "2.9.5"
activity = "1.11.0"
core-ktx = "1.17.0"
work = "2.10.5"
okhttp = "4.12.0"
retrofit = "3.0.0"
junit = "4.13.2"
mockk = "1.14.6"
turbine = "1.2.1"
androidx-test = "1.7.0"
androidx-test-ext = "1.3.0"
benchmark = "1.4.1"
detekt = "2.0.0-alpha.1"
compose-rules = "0.6.10"

[libraries]
androidx-core-ktx = { module = "androidx.core:core-ktx", version.ref = "core-ktx" }
androidx-activity-compose = { module = "androidx.activity:activity-compose", version.ref = "activity" }
androidx-fragment-ktx = { module = "androidx.fragment:fragment-ktx", version = "1.8.9" }
androidx-lifecycle-runtime-compose = { module = "androidx.lifecycle:lifecycle-runtime-compose", version.ref = "lifecycle" }
androidx-lifecycle-viewmodel-compose = { module = "androidx.lifecycle:lifecycle-viewmodel-compose", version.ref = "lifecycle" }
androidx-navigation-compose = { module = "androidx.navigation:navigation-compose", version.ref = "navigation" }
androidx-work-runtime = { module = "androidx.work:work-runtime-ktx", version.ref = "work" }
androidx-hilt-work = { module = "androidx.hilt:hilt-work", version.ref = "androidx-hilt" }
androidx-hilt-compiler = { module = "androidx.hilt:hilt-compiler", version.ref = "androidx-hilt" }
androidx-hilt-navigation-compose = { module = "androidx.hilt:hilt-navigation-compose", version.ref = "androidx-hilt" }
compose-bom = { module = "androidx.compose:compose-bom", version.ref = "compose-bom" }
compose-ui = { module = "androidx.compose.ui:ui" }
compose-ui-tooling = { module = "androidx.compose.ui:ui-tooling" }
compose-ui-tooling-preview = { module = "androidx.compose.ui:ui-tooling-preview" }
compose-ui-test-junit4 = { module = "androidx.compose.ui:ui-test-junit4" }
compose-material3 = { module = "androidx.compose.material3:material3" }
compose-foundation = { module = "androidx.compose.foundation:foundation" }
hilt-android = { module = "com.google.dagger:hilt-android", version.ref = "hilt" }
hilt-compiler = { module = "com.google.dagger:hilt-compiler", version.ref = "hilt" }
hilt-android-testing = { module = "com.google.dagger:hilt-android-testing", version.ref = "hilt" }
dagger = { module = "com.google.dagger:dagger", version.ref = "hilt" }
dagger-compiler = { module = "com.google.dagger:dagger-compiler", version.ref = "hilt" }
javax-inject = { module = "javax.inject:javax.inject", version = "1" }
room-runtime = { module = "androidx.room:room-runtime", version.ref = "room" }
room-ktx = { module = "androidx.room:room-ktx", version.ref = "room" }
room-compiler = { module = "androidx.room:room-compiler", version.ref = "room" }
moshi = { module = "com.squareup.moshi:moshi", version.ref = "moshi" }
moshi-codegen = { module = "com.squareup.moshi:moshi-kotlin-codegen", version.ref = "moshi" }
okhttp = { module = "com.squareup.okhttp3:okhttp", version.ref = "okhttp" }
retrofit = { module = "com.squareup.retrofit2:retrofit", version.ref = "retrofit" }
retrofit-moshi = { module = "com.squareup.retrofit2:converter-moshi", version.ref = "retrofit" }
kotlinx-coroutines-core = { module = "org.jetbrains.kotlinx:kotlinx-coroutines-core", version.ref = "coroutines" }
kotlinx-coroutines-android = { module = "org.jetbrains.kotlinx:kotlinx-coroutines-android", version.ref = "coroutines" }
kotlinx-coroutines-test = { module = "org.jetbrains.kotlinx:kotlinx-coroutines-test", version.ref = "coroutines" }
junit = { module = "junit:junit", version.ref = "junit" }
mockk = { module = "io.mockk:mockk", version.ref = "mockk" }
turbine = { module = "app.cash.turbine:turbine", version.ref = "turbine" }
androidx-test-core = { module = "androidx.test:core", version.ref = "androidx-test" }
androidx-test-ext-junit = { module = "androidx.test.ext:junit", version.ref = "androidx-test-ext" }
androidx-benchmark-macro = { module = "androidx.benchmark:benchmark-macro-junit4", version.ref = "benchmark" }
android-gradlePlugin = { module = "com.android.tools.build:gradle", version.ref = "agp" }
kotlin-gradlePlugin = { module = "org.jetbrains.kotlin:kotlin-gradle-plugin", version.ref = "kotlin" }
ksp-gradlePlugin = { module = "com.google.devtools.ksp:com.google.devtools.ksp.gradle.plugin", version.ref = "ksp" }
compose-gradlePlugin = { module = "org.jetbrains.kotlin:compose-compiler-gradle-plugin", version.ref = "kotlin" }
detekt-compose-rules = { module = "io.nlopez.compose.rules:detekt", version.ref = "compose-rules" }

[plugins]
android-application = { id = "com.android.application", version.ref = "agp" }
android-library = { id = "com.android.library", version.ref = "agp" }
android-test = { id = "com.android.test", version.ref = "agp" }
kotlin-android = { id = "org.jetbrains.kotlin.android", version.ref = "kotlin" }
kotlin-jvm = { id = "org.jetbrains.kotlin.jvm", version.ref = "kotlin" }
kotlin-kapt = { id = "org.jetbrains.kotlin.kapt", version.ref = "kotlin" }
kotlin-compose = { id = "org.jetbrains.kotlin.plugin.compose", version.ref = "kotlin" }
ksp = { id = "com.google.devtools.ksp", version.ref = "ksp" }
hilt = { id = "com.google.dagger.hilt.android", version.ref = "hilt" }
room = { id = "androidx.room", version.ref = "room" }
detekt = { id = "dev.detekt", version.ref = "detekt" }
synth-android-application = { id = "synth.android.application" }
synth-android-library = { id = "synth.android.library" }
synth-android-feature = { id = "synth.android.feature" }
synth-android-compose = { id = "synth.android.compose" }
synth-android-room = { id = "synth.android.room" }
synth-hilt = { id = "synth.hilt" }
synth-jvm-library = { id = "synth.jvm.library" }
'''


def project_ref(m, d):
    """How m's build script names its dependency d: typesafe accessor or project(":…")."""
    return d.accessor if m.style != "literal" else 'project("%s")' % d.gpath


def gen_build_script(m, out):
    s = m.style
    lines = []
    plugins = []
    kapt = "kapt" in m.codegen
    ksp = "ksp" in m.codegen
    if m.kind == "domain" or m.kind == "core-jvm":
        plugins = ["alias(libs.plugins.synth.jvm.library)"] if s == "convention" else (
            ["alias(libs.plugins.kotlin.jvm)"] if s == "catalog" else ['id("org.jetbrains.kotlin.jvm")'])
        if m.inject:
            plugins.append("alias(libs.plugins.ksp)" if s != "literal" else 'id("com.google.devtools.ksp")')
    elif m.kind == "app":
        plugins = ["alias(libs.plugins.synth.android.application)", "alias(libs.plugins.synth.android.compose)", "alias(libs.plugins.synth.hilt)"]
    elif m.kind == "benchmark":
        plugins = ["alias(libs.plugins.android.test)", "alias(libs.plugins.kotlin.android)"]
    elif m.kind == "feature-impl":
        if s == "convention":
            plugins = ["alias(libs.plugins.synth.android.feature)"]
        elif s == "catalog":
            plugins = ["alias(libs.plugins.android.library)", "alias(libs.plugins.kotlin.android)", "alias(libs.plugins.kotlin.compose)", "alias(libs.plugins.hilt)"]
        else:
            plugins = ['id("com.android.library")', 'id("org.jetbrains.kotlin.android")', 'id("org.jetbrains.kotlin.plugin.compose")', 'id("com.google.dagger.hilt.android")']
        if kapt:
            plugins.append("alias(libs.plugins.kotlin.kapt)" if s != "literal" else 'kotlin("kapt")')
        if ksp and s != "convention":
            plugins.append("alias(libs.plugins.ksp)" if s != "literal" else 'id("com.google.devtools.ksp")')
    elif m.kind == "data":
        if s == "convention":
            plugins = ["alias(libs.plugins.synth.android.library)", "alias(libs.plugins.synth.android.room)", "alias(libs.plugins.synth.hilt)"]
        elif s == "catalog":
            plugins = ["alias(libs.plugins.android.library)", "alias(libs.plugins.kotlin.android)", "alias(libs.plugins.hilt)", "alias(libs.plugins.room)"]
        else:
            plugins = ['id("com.android.library")', 'id("org.jetbrains.kotlin.android")', 'id("com.google.dagger.hilt.android")', 'id("androidx.room")']
        if kapt:
            plugins.append("alias(libs.plugins.kotlin.kapt)" if s != "literal" else 'kotlin("kapt")')
        elif s != "convention":
            plugins.append("alias(libs.plugins.ksp)" if s != "literal" else 'id("com.google.devtools.ksp")')
    else:
        plugins = ["alias(libs.plugins.synth.android.library)"] if s == "convention" else (
            ["alias(libs.plugins.android.library)", "alias(libs.plugins.kotlin.android)"] if s == "catalog" else ['id("com.android.library")', 'id("org.jetbrains.kotlin.android")'])
        if m.compose:
            plugins.append("alias(libs.plugins.synth.android.compose)")
        if m.hilt:
            plugins.append("alias(libs.plugins.synth.hilt)")
    lines.append("plugins {")
    lines += ["    " + p for p in plugins]
    lines.append("}")
    lines.append("")
    if m.android:
        lines.append("android {")
        lines.append('    namespace = "%s"' % m.pkg)
        if m.kind == "app":
            lines += ["", "    defaultConfig {", '        applicationId = "%s"' % m.pkg, "        versionCode = 4021", '        versionName = "4.2.1"',
                      '        testInstrumentationRunner = "dagger.hilt.android.testing.HiltTestRunner"',
                      '        buildConfigField("String", "API_BASE_URL", "\\"https://api.synth.dev/\\"")',
                      "        vectorDrawables.useSupportLibrary = true", "    }", "",
                      "    buildFeatures {", "        buildConfig = true", "    }", "",
                      "    buildTypes {", "        release {", "            isMinifyEnabled = true", "            isShrinkResources = true",
                      '            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")', "        }", "    }"]
        elif m.kind == "benchmark":
            lines += ["    compileSdk = %d" % COMPILE_SDK, '    targetProjectPath = ":app"', "", "    defaultConfig {", "        minSdk = 28",
                      "        targetSdk = %d" % TARGET_SDK, '        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"', "    }"]
        elif s != "convention" or m.min_sdk != 24:
            if s != "convention":
                lines.append("    compileSdk = %d" % COMPILE_SDK)
            lines += ["", "    defaultConfig {", "        minSdk = %d" % m.min_sdk, "    }"]
        if "gen-src" in m.extras:
            lines += ["", '    sourceSets["main"].kotlin.srcDir("src/main/gen")']
        if m.kind == "data" and s != "convention":
            lines += ["", "    testOptions {", "        unitTests.isReturnDefaultValues = true", "    }"]
        lines.append("}")
        lines.append("")
    if m.kind == "data" and s != "convention":
        lines += ["room {", '    schemaDirectory("$projectDir/schemas")', "}", ""]
    if kapt:
        lines += ["kapt {", "    correctErrorTypes = true", "}", ""]
    deps = []
    for d, how in m.deps:
        deps.append("    %s(%s)" % (how, project_ref(m, d)))
    lib = lambda alias, coord: ("libs." + alias) if s != "literal" else '"%s"' % coord
    if m.kind in ("domain", "core-jvm"):
        deps += ["    implementation(%s)" % lib("javax.inject", "javax.inject:javax.inject:1"),
                 "    implementation(%s)" % lib("kotlinx.coroutines.core", "org.jetbrains.kotlinx:kotlinx-coroutines-core:%s" % COROUTINES)]
        if m.inject:
            deps.append("    ksp(%s)" % lib("dagger.compiler", "com.google.dagger:dagger-compiler:%s" % HILT))
    if m.kind == "data":
        deps += ["    implementation(%s)" % lib("moshi", "com.squareup.moshi:moshi:%s" % MOSHI),
                 "    implementation(%s)" % lib("retrofit", "com.squareup.retrofit2:retrofit:3.0.0"),
                 "    implementation(%s)" % lib("androidx.work.runtime", "androidx.work:work-runtime-ktx:2.10.5"),
                 "    implementation(%s)" % lib("androidx.hilt.work", "androidx.hilt:hilt-work:1.3.0")]
        proc = "kapt" if kapt else "ksp"
        deps += ["    %s(%s)" % (proc, lib("moshi.codegen", "com.squareup.moshi:moshi-kotlin-codegen:%s" % MOSHI)),
                 "    %s(%s)" % (proc, lib("androidx.hilt.compiler", "androidx.hilt:hilt-compiler:1.3.0"))]
        if s != "convention" or kapt:
            deps += ["    implementation(%s)" % lib("room.runtime", "androidx.room:room-runtime:%s" % ROOM),
                     "    implementation(%s)" % lib("room.ktx", "androidx.room:room-ktx:%s" % ROOM),
                     "    %s(%s)" % (proc, lib("room.compiler", "androidx.room:room-compiler:%s" % ROOM))]
        if s != "convention" or kapt:
            deps += ["    implementation(%s)" % lib("hilt.android", "com.google.dagger:hilt-android:%s" % HILT),
                     "    %s(%s)" % (proc, lib("hilt.compiler", "com.google.dagger:hilt-compiler:%s" % HILT))]
    if m.kind == "feature-impl":
        deps += ["    implementation(%s)" % lib("androidx.hilt.navigation.compose", "androidx.hilt:hilt-navigation-compose:1.3.0"),
                 "    implementation(%s)" % lib("androidx.lifecycle.runtime.compose", "androidx.lifecycle:lifecycle-runtime-compose:2.9.4"),
                 "    implementation(%s)" % lib("androidx.navigation.compose", "androidx.navigation:navigation-compose:2.9.5")]
        if "fragment" in m.extras:
            deps.append("    implementation(%s)" % lib("androidx.fragment.ktx", "androidx.fragment:fragment-ktx:1.8.9"))
        if "worker" in m.extras:
            deps += ["    implementation(%s)" % lib("androidx.hilt.work", "androidx.hilt:hilt-work:1.3.0"),
                     "    %s(%s)" % ("kapt" if kapt else "ksp", lib("androidx.hilt.compiler", "androidx.hilt:hilt-compiler:1.3.0"))]
        if kapt or s != "convention":
            deps += ["    implementation(%s)" % lib("hilt.android", "com.google.dagger:hilt-android:%s" % HILT),
                     "    %s(%s)" % ("kapt" if kapt else "ksp", lib("hilt.compiler", "com.google.dagger:hilt-compiler:%s" % HILT))]
    if m.kind == "app":
        deps += ["    implementation(libs.androidx.activity.compose)", "    implementation(libs.androidx.navigation.compose)",
                 "    implementation(libs.androidx.hilt.work)", "    implementation(libs.okhttp)", "    implementation(libs.retrofit)",
                 "    implementation(libs.retrofit.moshi)", "    ksp(libs.androidx.hilt.compiler)",
                 "    androidTestImplementation(libs.hilt.android.testing)", "    kspAndroidTest(libs.hilt.compiler)"]
    if m.kind == "benchmark":
        deps += ["    implementation(libs.androidx.benchmark.macro)", "    implementation(libs.androidx.test.ext.junit)"]
    for d in m.test_deps:
        deps.append("    testImplementation(%s)" % project_ref(m, d))
    if m.kind not in ("benchmark",):
        deps += ["    testImplementation(%s)" % lib("junit", "junit:junit:4.13.2"),
                 "    testImplementation(%s)" % lib("kotlinx.coroutines.test", "org.jetbrains.kotlinx:kotlinx-coroutines-test:%s" % COROUTINES)]
        if m.kind in ("feature-impl", "data", "domain"):
            deps += ["    testImplementation(%s)" % lib("mockk", "io.mockk:mockk:1.14.6"),
                     "    testImplementation(%s)" % lib("turbine", "app.cash.turbine:turbine:1.2.1")]
        if m.kind in ("feature-impl", "data"):
            deps += ["    androidTestImplementation(%s)" % lib("androidx.test.ext.junit", "androidx.test.ext:junit:1.3.0")]
        if m.kind == "feature-impl":
            deps += ["    androidTestImplementation(platform(%s))" % lib("compose.bom", "androidx.compose:compose-bom:%s" % COMPOSE_BOM),
                     "    androidTestImplementation(%s)" % lib("compose.ui.test.junit4", "androidx.compose.ui:ui-test-junit4")]
    lines.append("dependencies {")
    lines += deps
    lines.append("}")
    out.text(m.dir + "/build.gradle.kts", "\n".join(lines) + "\n", "gradle-scripts")
    if m.kind == "app":
        out.text(m.dir + "/proguard-rules.pro", "-keepattributes SourceFile,LineNumberTable\n-keep class dev.synth.** { *; }\n", "config")


def gen_root(mods, out, seed):
    includes = "\n".join('include("%s")' % m.gpath for m in sorted(mods, key=lambda x: x.gpath))
    out.text("settings.gradle.kts", fill('''pluginManagement {
    includeBuild("build-logic")
    repositories {
        google {
            content {
                includeGroupByRegex("com\\\\.android.*")
                includeGroupByRegex("com\\\\.google.*")
                includeGroupByRegex("androidx.*")
            }
        }
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

plugins {
    id("org.gradle.toolchains.foojay-resolver-convention") version "1.0.0"
}

enableFeaturePreview("TYPESAFE_PROJECT_ACCESSORS")

rootProject.name = "synth"

«includes»
''', includes=includes), "gradle-scripts")
    out.text("build.gradle.kts", '''plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.android.test) apply false
    alias(libs.plugins.kotlin.android) apply false
    alias(libs.plugins.kotlin.jvm) apply false
    alias(libs.plugins.kotlin.kapt) apply false
    alias(libs.plugins.kotlin.compose) apply false
    alias(libs.plugins.ksp) apply false
    alias(libs.plugins.hilt) apply false
    alias(libs.plugins.room) apply false
    alias(libs.plugins.detekt)
}

detekt {
    config.setFrom(files("$rootDir/config/detekt/detekt.yml"))
    buildUponDefaultConfig = true
    source.setFrom(files(rootDir))
}

tasks.withType<dev.detekt.gradle.Detekt>().configureEach {
    exclude("**/build/**", "**/generated/**", "**/gen/**")
}

dependencies {
    detektPlugins(libs.detekt.compose.rules)
}
''', "gradle-scripts")
    out.text("gradle.properties", '''org.gradle.jvmargs=-Xmx6g -Dfile.encoding=UTF-8 -XX:+UseParallelGC
org.gradle.parallel=true
org.gradle.caching=true
org.gradle.configuration-cache=true
android.useAndroidX=true
android.nonTransitiveRClass=true
kotlin.code.style=official
ksp.useKSP2=true
''', "config")
    out.text("gradle/libs.versions.toml", fill(CATALOG, agp=AGP, kotlin=KOTLIN, ksp=KSP, hilt=HILT, room=ROOM, moshi=MOSHI,
                                                bom=COMPOSE_BOM, coroutines=COROUTINES), "config")
    out.text("gradle/wrapper/gradle-wrapper.properties", '''distributionBase=GRADLE_USER_HOME
distributionPath=wrapper/dists
distributionUrl=https\\://services.gradle.org/distributions/gradle-9.1.0-bin.zip
networkTimeout=10000
validateDistributionUrl=true
zipStoreBase=GRADLE_USER_HOME
zipStorePath=wrapper/dists
''', "config")
    out.text("gradlew", "#!/bin/sh\n# Not a real wrapper: this synthetic project is never built.\necho 'synthetic project: no Gradle here' >&2\nexit 1\n", "config")
    os.chmod(os.path.join(out.root, "gradlew"), 0o755)
    out.text(".gitignore", "build/\n.synth/\n.gradle/\n.kotlin/\nlocal.properties\n.idea/\n*.iml\n", "config")
    out.text(".editorconfig", '''root = true

[*]
charset = utf-8
end_of_line = lf
insert_final_newline = true
indent_style = space
indent_size = 4
trim_trailing_whitespace = true

[*.{kt,kts}]
ktlint_code_style = android_studio
max_line_length = 160
ij_kotlin_allow_trailing_comma = true
ij_kotlin_allow_trailing_comma_on_call_site = true
ktlint_function_naming_ignore_when_annotated_with = Composable
ktlint_standard_function-signature = disabled
ktlint_standard_multiline-expression-wrapping = disabled
ktlint_standard_chain-method-continuation = disabled
ktlint_standard_class-signature = disabled

[**/{generated,gen}/**]
ktlint = disabled
ktlint_standard = disabled

[*.{xml,json,toml,yml}]
indent_size = 4
''', "config")
    out.text("config/detekt/detekt.yml", '''build:
  maxIssues: 0

config:
  validation: true
  warningsAsErrors: false

complexity:
  LongParameterList:
    allowedFunctionParameters: 7
    allowedConstructorParameters: 8
    ignoreDefaultParameters: true
    ignoreAnnotated: ['Composable', 'Inject', 'AssistedInject']
  LongMethod:
    allowedLines: 80
  TooManyFunctions:
    allowedFunctionsPerFile: 20
    allowedFunctionsPerClass: 15
    allowedFunctionsPerInterface: 15
    allowedFunctionsPerObject: 12
    ignorePrivate: true
  CyclomaticComplexMethod:
    allowedComplexity: 15
    ignoreSimpleWhenEntries: true

naming:
  FunctionNaming:
    ignoreAnnotated: ['Composable', 'Test']
  TopLevelPropertyNaming:
    constantPattern: '[A-Z][_A-Za-z0-9]*'
    privatePropertyPattern: '_?[A-Za-z][_A-Za-z0-9]*'
  MatchingDeclarationName:
    active: false
  ObjectPropertyNaming:
    privatePropertyPattern: '_?[A-Za-z][_A-Za-z0-9]*'
    constantPattern: '[A-Za-z][_A-Za-z0-9]*'

style:
  MagicNumber:
    ignorePropertyDeclaration: true
    ignoreCompanionObjectPropertyDeclaration: true
    ignoreNamedArgument: true
    ignoreAnnotated: ['Composable', 'Preview']
    excludes: ['**/test/**', '**/androidTest/**', '**/*.kts']
  MaxLineLength:
    maxLineLength: 160
    excludeCommentStatements: true
  UnusedPrivateProperty:
    active: true
  ReturnCount:
    max: 3
    excludeGuardClauses: true
  ForbiddenComment:
    active: true
  AbstractClassCanBeInterface:
    ignoreAnnotated: ['Module']
  FunctionOnlyReturningConstant:
    ignoreAnnotated: ['Provides']
  UnusedPrivateFunction:
    ignoreAnnotated: ['Preview']
  WildcardImport:
    active: true

exceptions:
  TooGenericExceptionCaught:
    active: true
  SwallowedException:
    active: true

Compose:
  CompositionLocalAllowlist:
    allowedCompositionLocals: ['LocalSpacing']
  ComposableNaming:
    active: true
  ModifierMissing:
    active: true
  ModifierReused:
    active: true
  ModifierWithoutDefault:
    active: true
  MutableParams:
    active: true
  RememberMissing:
    active: true
  ViewModelForwarding:
    active: true
  ViewModelInjection:
    active: true
''', "config")
    out.text("lint.xml", '''<?xml version="1.0" encoding="UTF-8"?>
<lint>
    <issue id="InvalidPackage" severity="ignore" />
    <issue id="GradleDependency" severity="ignore" />
    <issue id="NewerVersionAvailable" severity="ignore" />
    <issue id="AndroidGradlePluginVersion" severity="ignore" />
    <issue id="MissingTranslation" severity="error" />
    <issue id="HardcodedText" severity="warning" />
    <issue id="ObsoleteSdkInt" severity="warning" />
    <issue id="KaptUsageInsteadOfKsp" severity="warning" />
    <issue id="UnusedResources">
        <ignore path="**/values-*/strings.xml" />
    </issue>
</lint>
''', "config")
    out.text("greenlight.toml", '''# greenlight for the synthetic benchmark project (bench/synth/gen.py).
[detekt]
config = "config/detekt/detekt.yml"
build-upon-default-config = true
compose-rules-version = "0.6.10"
include = ["**/src/**"]
exclude = ["**/build/**", "**/generated/**", "**/gen/**"]

[lint]
config = "lint.xml"
''', "config")
    # A .gradle and .kotlin directory, as a local build leaves (hidden, never walked).
    out.binary(".gradle/9.1.0/fileHashes/fileHashes.bin", bytes(random.Random("gradle").getrandbits(8) for _ in range(4096)), "build-intermediates")
    out.binary(".kotlin/sessions/kotlin-compiler-1.salive", b"", "build-intermediates")


def gen_build_logic(out):
    out.text("build-logic/settings.gradle.kts", '''dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
    versionCatalogs {
        create("libs") {
            from(files("../gradle/libs.versions.toml"))
        }
    }
}

rootProject.name = "build-logic"
include(":convention")
''', "gradle-scripts")
    out.text("build-logic/convention/build.gradle.kts", '''plugins {
    `kotlin-dsl`
}

group = "dev.synth.buildlogic"

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(17)
    }
}

dependencies {
    compileOnly(libs.android.gradlePlugin)
    compileOnly(libs.kotlin.gradlePlugin)
    compileOnly(libs.ksp.gradlePlugin)
    compileOnly(libs.compose.gradlePlugin)
}

gradlePlugin {
    plugins {
        register("androidApplication") {
            id = "synth.android.application"
            implementationClass = "AndroidApplicationConventionPlugin"
        }
        register("androidLibrary") {
            id = "synth.android.library"
            implementationClass = "AndroidLibraryConventionPlugin"
        }
        register("androidFeature") {
            id = "synth.android.feature"
            implementationClass = "AndroidFeatureConventionPlugin"
        }
        register("androidCompose") {
            id = "synth.android.compose"
            implementationClass = "AndroidComposeConventionPlugin"
        }
        register("androidRoom") {
            id = "synth.android.room"
            implementationClass = "AndroidRoomConventionPlugin"
        }
        register("hilt") {
            id = "synth.hilt"
            implementationClass = "HiltConventionPlugin"
        }
        register("jvmLibrary") {
            id = "synth.jvm.library"
            implementationClass = "JvmLibraryConventionPlugin"
        }
    }
}
''', "gradle-scripts")
    src = "build-logic/convention/src/main/kotlin"
    files = {
        "dev/synth/buildlogic/KotlinAndroid.kt": '''
package dev.synth.buildlogic

import com.android.build.api.dsl.CommonExtension
import org.gradle.api.JavaVersion
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure
import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.dsl.KotlinAndroidProjectExtension

internal fun Project.configureKotlinAndroid(commonExtension: CommonExtension<*, *, *, *, *, *>) {
    commonExtension.apply {
        compileSdk = COMPILE_SDK
        defaultConfig {
            minSdk = MIN_SDK
        }
        compileOptions {
            sourceCompatibility = JavaVersion.VERSION_17
            targetCompatibility = JavaVersion.VERSION_17
        }
    }
    extensions.configure<KotlinAndroidProjectExtension> {
        compilerOptions {
            jvmTarget.set(JvmTarget.JVM_17)
            freeCompilerArgs.addAll("-opt-in=kotlin.RequiresOptIn", "-Xjvm-default=all")
        }
    }
}

const val COMPILE_SDK = 35
const val TARGET_SDK = 35
const val MIN_SDK = 24
''',
        "dev/synth/buildlogic/ProjectExtensions.kt": '''
package dev.synth.buildlogic

import org.gradle.api.Project
import org.gradle.api.artifacts.VersionCatalog
import org.gradle.api.artifacts.VersionCatalogsExtension
import org.gradle.kotlin.dsl.getByType

val Project.libs: VersionCatalog
    get() = extensions.getByType<VersionCatalogsExtension>().named("libs")

fun VersionCatalog.lib(alias: String) = findLibrary(alias).get()
''',
        "AndroidApplicationConventionPlugin.kt": '''
import com.android.build.api.dsl.ApplicationExtension
import dev.synth.buildlogic.TARGET_SDK
import dev.synth.buildlogic.configureKotlinAndroid
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure

class AndroidApplicationConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        with(target) {
            pluginManager.apply("com.android.application")
            pluginManager.apply("org.jetbrains.kotlin.android")
            extensions.configure<ApplicationExtension> {
                configureKotlinAndroid(this)
                defaultConfig.targetSdk = TARGET_SDK
            }
        }
    }
}
''',
        "AndroidLibraryConventionPlugin.kt": '''
import com.android.build.gradle.LibraryExtension
import dev.synth.buildlogic.configureKotlinAndroid
import dev.synth.buildlogic.lib
import dev.synth.buildlogic.libs
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.dependencies

class AndroidLibraryConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        with(target) {
            pluginManager.apply("com.android.library")
            pluginManager.apply("org.jetbrains.kotlin.android")
            extensions.configure<LibraryExtension> {
                configureKotlinAndroid(this)
                testOptions.unitTests.isReturnDefaultValues = true
            }
            dependencies {
                add("implementation", libs.lib("kotlinx-coroutines-android"))
                add("testImplementation", libs.lib("junit"))
            }
        }
    }
}
''',
        "AndroidFeatureConventionPlugin.kt": '''
import dev.synth.buildlogic.lib
import dev.synth.buildlogic.libs
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.dependencies

class AndroidFeatureConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        with(target) {
            pluginManager.apply("synth.android.library")
            pluginManager.apply("synth.android.compose")
            pluginManager.apply("synth.hilt")
            dependencies {
                add("implementation", libs.lib("androidx-hilt-navigation-compose"))
                add("implementation", libs.lib("androidx-lifecycle-viewmodel-compose"))
                add("testImplementation", libs.lib("turbine"))
                add("testImplementation", libs.lib("mockk"))
            }
        }
    }
}
''',
        "AndroidComposeConventionPlugin.kt": '''
import com.android.build.api.dsl.CommonExtension
import dev.synth.buildlogic.lib
import dev.synth.buildlogic.libs
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.dependencies
import org.gradle.kotlin.dsl.getByType

class AndroidComposeConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        with(target) {
            pluginManager.apply("org.jetbrains.kotlin.plugin.compose")
            extensions.getByType(CommonExtension::class.java).buildFeatures.compose = true
            dependencies {
                val bom = libs.lib("compose-bom")
                add("implementation", platform(bom))
                add("implementation", libs.lib("compose-material3"))
                add("implementation", libs.lib("compose-ui-tooling-preview"))
                add("debugImplementation", libs.lib("compose-ui-tooling"))
            }
        }
    }
}
''',
        "AndroidRoomConventionPlugin.kt": '''
import androidx.room.gradle.RoomExtension
import dev.synth.buildlogic.lib
import dev.synth.buildlogic.libs
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.dependencies

class AndroidRoomConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        with(target) {
            pluginManager.apply("androidx.room")
            pluginManager.apply("com.google.devtools.ksp")
            extensions.configure<RoomExtension> {
                schemaDirectory("$projectDir/schemas")
            }
            dependencies {
                add("implementation", libs.lib("room-runtime"))
                add("implementation", libs.lib("room-ktx"))
                add("ksp", libs.lib("room-compiler"))
            }
        }
    }
}
''',
        "HiltConventionPlugin.kt": '''
import dev.synth.buildlogic.lib
import dev.synth.buildlogic.libs
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.dependencies

class HiltConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        with(target) {
            pluginManager.apply("com.google.devtools.ksp")
            pluginManager.apply("com.google.dagger.hilt.android")
            dependencies {
                add("implementation", libs.lib("hilt-android"))
                add("ksp", libs.lib("hilt-compiler"))
            }
        }
    }
}
''',
        "JvmLibraryConventionPlugin.kt": '''
import dev.synth.buildlogic.lib
import dev.synth.buildlogic.libs
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.kotlin.dsl.dependencies

class JvmLibraryConventionPlugin : Plugin<Project> {
    override fun apply(target: Project) {
        with(target) {
            pluginManager.apply("org.jetbrains.kotlin.jvm")
            dependencies {
                add("implementation", libs.lib("kotlinx-coroutines-core"))
                add("testImplementation", libs.lib("junit"))
            }
        }
    }
}
''',
    }
    for rel, text in files.items():
        out.text("%s/%s" % (src, rel), tidy(text), "build-logic-kotlin")


# --------------------------------------------------------------------------------------------
# .greenlight/model
# --------------------------------------------------------------------------------------------

# Pin the application workload independently of changes to the lint fixture classpath.
# Each entry names a file supplied by tools/ci/{lint-,}classpath.sh.
APP_LIBRARIES = [
    ("org.jetbrains.kotlin", "kotlin-stdlib", "2.4.21", "jar"),
    ("org.jetbrains.kotlinx", "kotlinx-coroutines-core-jvm", "1.9.0", "jar"),
    ("androidx.annotation", "annotation-jvm", "1.9.1", "jar"),
    ("androidx.annotation", "annotation-experimental", "1.5.1", "aar"),
    ("com.google.errorprone", "error_prone_annotations", "2.36.0", "jar"),
    ("org.jetbrains", "annotations", "26.0.1", "jar"),
    ("org.jspecify", "jspecify", "1.0.0", "jar"),
    ("com.google.guava", "listenablefuture", "1.0", "jar"),
    ("androidx.collection", "collection-jvm", "1.6.0", "jar"),
    ("androidx.arch.core", "core-common", "2.2.0", "jar"),
    ("androidx.core", "core", "1.19.1", "aar"),
    ("androidx.savedstate", "savedstate-android", "1.4.0", "aar"),
    ("androidx.navigationevent", "navigationevent-android", "1.0.0", "aar"),
    ("androidx.startup", "startup-runtime", "1.2.0", "aar"),
    ("androidx.lifecycle", "lifecycle-common-jvm", "2.11.0", "jar"),
    ("androidx.lifecycle", "lifecycle-livedata-core", "2.11.0", "aar"),
    ("androidx.lifecycle", "lifecycle-runtime-android", "2.11.0", "aar"),
    ("androidx.lifecycle", "lifecycle-viewmodel-android", "2.11.0", "aar"),
    ("androidx.lifecycle", "lifecycle-viewmodel-savedstate-android", "2.11.0", "aar"),
    ("androidx.lifecycle", "lifecycle-runtime-compose-android", "2.11.0", "aar"),
    ("androidx.lifecycle", "lifecycle-viewmodel-compose-android", "2.11.0", "aar"),
    ("androidx.activity", "activity", "1.13.0", "aar"),
    ("androidx.activity", "activity-compose", "1.13.0", "aar"),
    ("androidx.fragment", "fragment", "1.9.1", "aar"),
    ("androidx.appcompat", "appcompat", "1.7.1", "aar"),
    ("androidx.navigation", "navigation-common-android", "2.9.6", "aar"),
    ("androidx.navigation", "navigation-runtime-android", "2.9.6", "aar"),
    ("androidx.work", "work-runtime", "2.12.0", "aar"),
    ("androidx.recyclerview", "recyclerview", "1.4.0", "aar"),
    ("androidx.compose.runtime", "runtime-android", "1.13.0", "aar"),
    ("androidx.compose.runtime", "runtime-annotation-android", "1.13.0", "aar"),
    ("androidx.compose.runtime", "runtime-saveable-android", "1.13.0", "aar"),
    ("androidx.compose.runtime", "runtime-retain-android", "1.13.0", "aar"),
    ("androidx.compose.ui", "ui-unit-android", "1.13.0", "aar"),
    ("androidx.compose.ui", "ui-geometry-android", "1.13.0", "aar"),
    ("androidx.compose.ui", "ui-graphics-android", "1.13.0", "aar"),
    ("androidx.compose.ui", "ui-text-android", "1.13.0", "aar"),
    ("androidx.compose.ui", "ui-android", "1.13.0", "aar"),
    ("androidx.compose.animation", "animation-core-android", "1.13.0", "aar"),
    ("androidx.compose.animation", "animation-android", "1.13.0", "aar"),
    ("androidx.compose.foundation", "foundation-layout-android", "1.13.0", "aar"),
    ("androidx.compose.foundation", "foundation-android", "1.13.0", "aar"),
    ("androidx.compose.material", "material-android", "1.12.1", "aar"),
    ("androidx.compose.material3", "material3-android", "1.5.0", "aar"),
]


def find_jdk():
    jh = os.environ.get("JAVA_HOME")
    if not jh:
        try:
            p = subprocess.run(["java", "-XshowSettings:properties", "-version"], capture_output=True, text=True, timeout=30)
            m = re.search(r"^\s*java\.home = (.*)$", p.stderr, re.M)
            jh = m.group(1).strip() if m else None
        except (OSError, subprocess.SubprocessError):
            jh = None
    if not jh:
        return None, None
    jmod = os.path.join(jh, "jmods", "java.base.jmod")
    if not os.path.exists(jmod):
        return None, None
    rel = None
    try:
        with open(os.path.join(jh, "release"), encoding="utf-8") as f:
            m = re.search(r'^JAVA_VERSION="([^"]*)"', f.read(), re.M)
            rel = m.group(1) if m else None
    except OSError:
        pass
    return jmod, rel


def extract_manifests(libs_dir, artifacts, out_root):
    """AAR manifests, extracted beside the project (under .synth/, which greenlight never walks)."""
    found = []
    for coord, path in artifacts:
        if not path.endswith(".aar"):
            continue
        try:
            with zipfile.ZipFile(path) as z:
                data = z.read("AndroidManifest.xml")
        except (OSError, KeyError, zipfile.BadZipFile):
            continue
        dest = os.path.join(out_root, ".synth", "aar-manifests", os.path.basename(path)[:-4], "AndroidManifest.xml")
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        with open(dest, "wb") as f:
            f.write(data)
        found.append((coord, dest))
    return found


def transitive_api(m):
    """m's project dependencies and, through `api` edges, theirs: its compile classpath's projects."""
    out = []
    for d in [d for d, _ in m.deps]:
        if d not in out:
            out.append(d)
    i = 0
    while i < len(out):
        for dd, how in out[i].deps:
            if how == "api" and dd not in out:
                out.append(dd)
        i += 1
    return out


def ranges(ids):
    ids = sorted(ids)
    out, i = [], 0
    while i < len(ids):
        j = i
        while j + 1 < len(ids) and ids[j + 1] == ids[j] + 1:
            j += 1
        out.append(str(ids[i]) if i == j else "%d-%d" % (ids[i], ids[j]))
        i = j + 1
    return " ".join(out)


def gen_model(mods, out, libs_dir, android_home):
    lines = ["greenlight-model\t2",
             "# Written by bench/synth/gen.py for the synthetic benchmark; the key is set by bench/synth/run.py.",
             "key\t00000000000000000000000000000000"]
    notes = []
    jmod, jrel = find_jdk()
    if jmod:
        lines.append("jdk\t" + jmod)
        if jrel:
            lines.append("jdk-release\t" + jrel)
    else:
        notes.append("no JDK with jmods/java.base.jmod (set JAVA_HOME): java.* types are unknown to the typed pass")
    artifacts = []
    missing = []
    for group, art, ver, ext in APP_LIBRARIES:
        path = os.path.join(libs_dir, "%s-%s.%s" % (art, ver, ext)) if libs_dir else None
        if path and os.path.exists(path):
            artifacts.append(("%s:%s:%s" % (group, art, ver), os.path.abspath(path)))
        else:
            missing.append("%s:%s:%s" % (group, art, ver))
    if missing:
        notes.append("library jars not found in --libs (%s): %s" % (libs_dir, ", ".join(missing)))
    for coord, path in artifacts:
        lines.append("artifact\t%s\t%s" % (coord, path))
    manifests = extract_manifests(libs_dir, artifacts, out.root) if libs_dir else []
    for coord, path in manifests:
        # Under the project: `$ROOT/...`, so the model does not change with where it is generated.
        lines.append("lib-manifest\t%s\t$ROOT/%s" % (coord, os.path.relpath(path, out.root)))
    android_jar = None
    if android_home:
        p = os.path.join(android_home, "platforms", "android-%d" % COMPILE_SDK, "android.jar")
        if os.path.exists(p):
            android_jar = p
    if not android_jar:
        notes.append("no platforms/android-%d/android.jar under --android-home: android.* types are unknown" % COMPILE_SDK)
    idx = {c: i for i, (c, _) in enumerate(artifacts)}
    jvm_ids = [i for c, i in idx.items() if c.split(":")[1] in ("kotlin-stdlib", "kotlinx-coroutines-core-jvm", "annotations", "jspecify")]
    compose_ids = list(idx.values())
    android_ids = [i for c, i in idx.items() if not c.startswith("androidx.compose.") and "-compose" not in c.split(":")[1]]
    all_manifest_ids = list(range(len(manifests)))
    for m in mods:
        lines.append("module\t%s\t%s" % (m.gpath, m.dir))
        if m.android:
            lines.append("kind\t%s" % {"app": "app", "benchmark": "test"}.get(m.kind, "lib"))
            lines.append("agp\t%s" % AGP)
            lines.append("sdk\t%d\t%d\t%d" % (28 if m.kind == "benchmark" else m.min_sdk, TARGET_SDK, COMPILE_SDK))
            if android_jar:
                lines.append("boot\t" + android_jar)
        if m.deps:
            lines.append("project-deps\t" + " ".join(d.gpath for d, _ in m.deps))
        if m.test_deps:
            lines.append("test-project-deps\t" + " ".join(d.gpath for d in m.test_deps))
        ids = (compose_ids if m.compose else android_ids) if m.android else jvm_ids
        cp_proj = " ".join(d.gpath for d in transitive_api(m))
        confs = (["debugCompileClasspath", "debugUnitTestCompileClasspath", "releaseCompileClasspath"] if m.android
                 else ["compileClasspath", "testCompileClasspath"])
        for conf in confs:
            if ids:
                lines.append("classpath\t%s\t%s" % (conf, ranges(ids)))
            lines.append("classpath-projects\t%s\t%s" % (conf, cp_proj))
        if m.android:
            lines.append("namespace\t" + m.pkg)
        codegen = list(m.codegen)
        if m.kind in ("domain", "core-jvm") and m.inject:
            codegen = ["ksp"]
        lines.append("codegen\t" + " ".join(codegen))
        if m.android:
            if all_manifest_ids:
                lines.append("manifest-set\tdebugRuntimeClasspath\t" + ranges(all_manifest_ids))
                lines.append("manifest-set\treleaseRuntimeClasspath\t" + ranges(all_manifest_ids))
            lines.append("lint-jar-set\t")
            lines.append("lint-file\tlintConfig\tlint.xml")
            lines.append("vector-support\ttrue")
            lines.append("desugar\tfalse")
            if m.kind == "app":
                lines.append("build-config-field\tdefaultConfig\tString\tAPI_BASE_URL\t\"https://api.synth.dev/\"")
            d = m.dir
            for st in ("debug", "main", "release"):
                lines += ["src-dir\t%s\tjava\t%s/src/%s/java" % (st, d, st), "src-dir\t%s\tkotlin\t%s/src/%s/java" % (st, d, st),
                          "src-dir\t%s\tkotlin\t%s/src/%s/kotlin" % (st, d, st)]
                if st == "main":
                    if "gen-src" in m.extras:
                        lines.append("src-dir\tmain\tkotlin\t%s/src/main/gen" % d)
                    lines += ["src-dir\tmain\tres\t%s/src/main/res" % d, "src-dir\tmain\tmanifest\t%s/src/main/AndroidManifest.xml" % d]
            lines += ["src-dir\ttest\tkotlin\t%s/src/test/kotlin" % d, "src-dir\tandroidTest\tkotlin\t%s/src/androidTest/kotlin" % d]
        else:
            for st in ("main", "test"):
                lines += ["jvm-src-dir\t%s\tjava\t%s/src/%s/java" % (st, m.dir, st), "jvm-src-dir\t%s\tkotlin\t%s/src/%s/kotlin" % (st, m.dir, st)]
        for task in ("detekt",):
            lines += ["detekt-config\t%s\tconfig/detekt/detekt.yml" % task, "detekt-include\t%s\t**/*.kt" % task,
                      "detekt-include\t%s\t**/*.kts" % task, "detekt-exclude\t%s\tbuild/" % task,
                      "detekt-exclude\t%s\t**/generated/**" % task, "detekt-exclude\t%s\t**/gen/**" % task,
                      "detekt-flag\t%s\tbuildUponDefaultConfig\ttrue" % task, "detekt-flag\t%s\tallRules\tfalse" % task,
                      "detekt-flag\t%s\tenabled\ttrue" % task]
        lines.append("declared-dep\tdetektPlugins\tmodule\tio.nlopez.compose.rules:detekt:0.6.10")
    out.text(".greenlight/model", "\n".join(lines) + "\n", "config")
    out.text(".greenlight/.gitignore", "*\n", "config")
    return notes, len(artifacts), len(manifests), bool(android_jar), bool(jmod)


# --------------------------------------------------------------------------------------------
# Main
# --------------------------------------------------------------------------------------------

def git(root, *args):
    # No automatic gc or maintenance: a detached gc would still be deleting objects when a later
    # --force run removes the directory.
    subprocess.run(["git", "-C", root, "-c", "gc.auto=0", "-c", "maintenance.auto=false"] + list(args), check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                   env=dict(os.environ, GIT_AUTHOR_NAME="synth", GIT_AUTHOR_EMAIL="synth@example.invalid",
                            GIT_COMMITTER_NAME="synth", GIT_COMMITTER_EMAIL="synth@example.invalid",
                            GIT_AUTHOR_DATE="2026-01-01T00:00:00Z", GIT_COMMITTER_DATE="2026-01-01T00:00:00Z"))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--out", required=True, help="directory to write the project into")
    ap.add_argument("--modules", type=int, default=400, help="number of Gradle modules (default 400, at least 12)")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--android-home", default=os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT"),
                    help="Android SDK with platforms/android-%d/android.jar (default: $ANDROID_HOME)" % COMPILE_SDK)
    ap.add_argument("--libs", default=os.environ.get("GREENLIGHT_CI_JARS") or os.path.join(REPO, "target", "ci-libs"),
                    help="where tools/ci/classpath.sh and lint-classpath.sh put the jars (default: target/ci-libs)")
    ap.add_argument("--strict", action="store_true", help="require the complete classpath and git setup")
    ap.add_argument("--no-git", action="store_true", help="do not make the project a git repository (the `changed` scenario needs one)")
    ap.add_argument("--no-build-dirs", action="store_true", help="skip the build/ output (faster; the bench should keep it)")
    ap.add_argument("--force", action="store_true", help="replace --out if it exists")
    a = ap.parse_args()

    t0 = time.time()
    root = os.path.abspath(a.out)
    if os.path.exists(root):
        if not a.force:
            raise SystemExit("%s exists (use --force to replace it)" % root)
        for _ in range(3):
            shutil.rmtree(root, ignore_errors=True)
            if not os.path.exists(root):
                break
            time.sleep(1)
    os.makedirs(root)
    out = Out(root)
    mods = plan(a.modules, a.seed)
    # Feature api modules know their impl's screens (for their destinations).
    impls = {m.name: m for m in mods if m.kind == "feature-impl"}
    for m in mods:
        if m.kind == "feature-api" and m.name in impls:
            m.impl_screens = impls[m.name].screens
    gen_root(mods, out, a.seed)
    gen_build_logic(out)
    order = {"core-jvm": 0, "core": 1, "domain": 2, "data": 3, "feature-api": 4, "feature-testing": 5, "feature-impl": 6, "app": 7, "benchmark": 8}
    for m in sorted(mods, key=lambda x: (order[x.kind], x.gpath)):
        if m.kind in ("core", "core-jvm"):
            gen_core(m, out, None)
        elif m.kind == "domain":
            gen_domain(m, out, None)
        elif m.kind == "data":
            gen_data(m, out, None)
        elif m.kind == "feature-api":
            gen_feature_api(m, out, None)
        elif m.kind == "feature-testing":
            gen_feature_testing(m, out, None)
        elif m.kind == "feature-impl":
            gen_feature_impl(m, out, None)
        elif m.kind == "app":
            gen_app(m, out, None, mods)
        elif m.kind == "benchmark":
            gen_benchmark(m, out)
        gen_res(m, out)
        gen_manifest(m, out)
        gen_build_script(m, out)
    t_src = time.time()
    if not a.no_build_dirs:
        for m in mods:
            gen_build_dir(m, out, mods)
    t_build = time.time()
    notes, n_art, n_man, has_android, has_jdk = gen_model(mods, out, a.libs, a.android_home)

    # The narrow scenario's files: ten hand-written sources across module kinds.
    picks = []
    for kind in ("feature-impl", "data", "domain", "core", "app", "feature-api"):
        ms = [m for m in mods if m.kind == kind]
        if not ms:
            continue
        r = random.Random("narrow:%d:%s" % (a.seed, kind))
        for m in r.sample(ms, min(2, len(ms))):
            base = os.path.join(root, m.src)
            cands = sorted(os.path.relpath(os.path.join(dp, f), root) for dp, _, fs in os.walk(base) for f in fs if f.endswith(".kt"))
            if cands:
                picks.append(r.choice(cands))
    picks = picks[:10]
    os.makedirs(os.path.join(root, ".synth"), exist_ok=True)
    with open(os.path.join(root, ".synth", "narrow-files.txt"), "w") as f:
        f.write("\n".join(picks) + "\n")

    git_ok = False
    if not a.no_git and shutil.which("git"):
        try:
            git(root, "init", "-q", "-b", "main")
            git(root, "add", "-A")
            git(root, "commit", "-q", "-m", "synthetic project")
            # The `changed` scenario: the same ten files, edited in the working tree.
            for p in picks:
                with open(os.path.join(root, p), "a", encoding="utf-8") as f:
                    f.write("\n// edited for the changed-since scenario\n")
            git_ok = True
        except (OSError, subprocess.CalledProcessError) as e:
            notes.append("git setup failed: %s" % e)
    if a.strict and not git_ok:
        notes.append("strict generation requires a git repository")
    t_end = time.time()

    hand = {k: v for k, v in out.files.items() if not k.startswith("generated:") and k != "build-intermediates"}
    gen = {k: v for k, v in out.files.items() if k.startswith("generated:")}
    kinds = Counter(m.kind for m in mods)
    summary = {
        "modules": len(mods), "seed": a.seed, "module_kinds": dict(sorted(kinds.items())),
        "kapt_modules": sum(1 for m in mods if "kapt" in m.codegen), "ksp_modules": sum(1 for m in mods if "ksp" in m.codegen),
        "files": dict(sorted(out.files.items())), "lines": dict(sorted(out.lines.items())), "bytes": dict(sorted(out.bytes.items())),
        "hand_written_files": sum(hand.values()), "generated_source_files": sum(gen.values()),
        "generated_source_lines": sum(v for k, v in out.lines.items() if k.startswith("generated:")),
        "hand_written_kotlin_lines": sum(out.lines[k] for k in ("main-kotlin", "test-kotlin", "android-test-kotlin")),
        "build_intermediate_files": out.files.get("build-intermediates", 0),
        "model": {"artifacts": n_art, "aar_manifests": n_man, "android_jar": has_android, "java_base": has_jdk},
        "notes": notes, "git": git_ok, "narrow_files": picks,
        "seconds": {"sources": round(t_src - t0, 2), "build_dirs": round(t_build - t_src, 2), "total": round(t_end - t0, 2)},
    }
    with open(os.path.join(root, ".synth", "summary.json"), "w") as f:
        json.dump(summary, f, indent=2, sort_keys=True)
        f.write("\n")
    print("gen.py: %d modules into %s in %.1fs" % (len(mods), root, t_end - t0), file=sys.stderr)
    print("gen.py: hand-written: %d main Kotlin, %d test, %d androidTest, %d in-src generated, %d resource/manifest files"
          % (out.files["main-kotlin"], out.files["test-kotlin"], out.files["android-test-kotlin"], out.files["src-generated-kotlin"],
             out.files["resources-xml"] + out.files["resources-binary"] + out.files["manifests"]), file=sys.stderr)
    print("gen.py: generated under build/: %d source files (%d lines), %d intermediates"
          % (summary["generated_source_files"], summary["generated_source_lines"], summary["build_intermediate_files"]), file=sys.stderr)
    for n in notes:
        print("gen.py: note: " + n, file=sys.stderr)
    if a.strict and notes:
        sys.exit(2)
    print(json.dumps(summary["seconds"]))


if __name__ == "__main__":
    main()
