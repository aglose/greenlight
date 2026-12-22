#!/bin/bash
# The Kotlin compiler's tree for Kotlin files, in `greenlight dump`'s format, with greenlight's documented
# differences applied (see PsiDump.java): the evidence the parser corpus is checked against.
#   tools/psidump/run.sh FILE...                 print the trees
#   tools/psidump/run.sh --corpus                (re)write tests/parser/*.tree
#   tools/psidump/run.sh -out DIR -list LIST     write DIR/<path>.psi for each file in LIST
# The compiler is the one inside detekt's command-line jar, run by a JDK 21. DETEKT_JAR and JAVA
# override the jar (tools/rulesrc/fetch.sh) and the java command ($JAVA_HOME/bin/java).
set -eu
cd "$(dirname "$0")/../.."
JAVA=${JAVA:-${JAVA_HOME:?set JAVA_HOME to a JDK 21, or JAVA to its java command}/bin/java}
JAR=${DETEKT_JAR:-$(tools/rulesrc/fetch.sh 2.0.0-alpha.7)}
CLASSES=target/psidump
mkdir -p "$CLASSES"
if [ tools/psidump/PsiDump.java -nt "$CLASSES/PsiDump.class" ]; then
  "$(dirname "$JAVA")/javac" -cp "$JAR" -d "$CLASSES" tools/psidump/PsiDump.java
fi
if [ "${1:-}" = --corpus ]; then
  for f in tests/parser/*.kt tests/parser/*.kts; do
    "$JAVA" -cp "$JAR:$CLASSES" PsiDump "$f" > "$f.tree"
  done
else
  "$JAVA" -cp "$JAR:$CLASSES" PsiDump "$@"
fi
