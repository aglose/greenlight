#!/bin/sh
# The real Android lint over a fixture of a JVM (non-Android) module: the oracle for a lint check
# with `platforms = JDK_SET` (the checks of lint checks, such as UElementAsPsi), which lint runs
# only on a module that is not an Android one. Its command line on a directory always makes an
# Android project, so this writes a project descriptor (`--project`) with one JVM library module
# instead: `src/main/kotlin/**/*.kt` as sources, `src/test/kotlin/**/*.kt` as test sources, and
# the jars on the classpath. Writes the fixture's expected.xml; a `build.gradle.kts` in the
# fixture (which greenlight reads to learn the module applies `com.android.lint`) does not stop it.
#
# usage: oracle-jdk.sh DIR ISSUES [CLASSPATH.txt] [lint options...]
#
#   DIR            the fixture
#   ISSUES         the issues to check, comma-separated (lint's --check)
#   CLASSPATH.txt  the jars the fixture's code compiles against besides kotlin-stdlib, one per
#                  line (optional; "-" for none when options follow). UElementAsPsi needs
#                  uast-32.6.0-alpha02.jar and intellij-core-32.6.0-alpha02.jar.
#   lint options   passed on
#
# From the environment:
#   LINT           the lint command, of the version docs/PORTING-LINT.md names
#   ANDROID_HOME   the Android SDK
#   JAVA_HOME      a JDK
#   KOTLIN_STDLIB  kotlin-stdlib's jar
set -e
: "${LINT:?set LINT to the lint command}"
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
: "${JAVA_HOME:?set JAVA_HOME to a JDK}"
: "${KOTLIN_STDLIB:?set KOTLIN_STDLIB to the jar of kotlin-stdlib}"
[ $# -ge 2 ] || { echo "usage: oracle-jdk.sh DIR ISSUES [CLASSPATH.txt] [lint options...]" >&2; exit 2; }
dir=$(cd "$1" && pwd)
issues=$2
shift 2
jars=$KOTLIN_STDLIB
if [ $# -ge 1 ]; then
    if [ "$1" != "-" ]; then
        for lib in $(grep -v '^[[:space:]]*$' "$1"); do
            jars="$jars
$lib"
        done
    fi
    shift
fi
export JAVA_HOME
cd "$dir"
rm -f expected.xml
xml_escape() { sed -e 's/&/\&amp;/g' -e 's/"/\&quot;/g' -e 's/</\&lt;/g'; }
{
    echo "<project>"
    echo "<sdk dir=\"$(printf %s "$ANDROID_HOME" | xml_escape)\"/>"
    echo "<module name=\"m\" android=\"false\" library=\"true\">"
    [ -d src/main/kotlin ] && find src/main/kotlin -name '*.kt' | sort | while read -r f; do
        echo "<src file=\"$(printf %s "$f" | xml_escape)\"/>"
    done
    [ -d src/test/kotlin ] && find src/test/kotlin -name '*.kt' | sort | while read -r f; do
        echo "<src file=\"$(printf %s "$f" | xml_escape)\" test=\"true\"/>"
    done
    printf '%s\n' "$jars" | while read -r j; do
        [ -n "$j" ] && echo "<classpath jar=\"$(printf %s "$j" | xml_escape)\"/>"
    done
    echo "</module>"
    echo "</project>"
} > oracle-project.xml
# lint's exit status says whether it found errors, not whether it ran: the report does.
"$LINT" --quiet --project oracle-project.xml --check "$issues" --xml expected.xml "$@" > expected.log 2>&1 || true
rm -f oracle-project.xml
[ -f expected.xml ] || { echo "lint wrote no report: see $dir/expected.log" >&2; exit 1; }
rm -f expected.log
echo "$(grep -c '<issue$' expected.xml || true) findings in $dir/expected.xml"
