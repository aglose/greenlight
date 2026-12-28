#!/bin/sh
# Rebuild the library fixtures with JDK 17 and the reports with lint 9.6.0-alpha02.
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cat > "$tmp/Cases.java" <<'EOF'
package cases;
class Allowed { Object test() { return javax.swing.JFrame.class; } }
class Later { Object test() { return javax.swing.JButton.class; } }
class Fields {
 Object test(int i) {
  switch (i) {
   case 1: return java.awt.Color.BLUE;
   case 10000: return java.beans.Introspector.class;
   default: return java.awt.geom.Point2D.Double.class;
  }
 }
}
@interface Annotation { Class<?> value() default javax.naming.Context.class; }
class Processor extends javax.annotation.processing.AbstractProcessor {
 public boolean process(java.util.Set<? extends javax.lang.model.element.TypeElement> a, javax.annotation.processing.RoundEnvironment r) {
  System.out.println(javax.naming.Context.class);
  return false;
 }
}
EOF
cat > "$tmp/Probe.java" <<'EOF'
package demo;
abstract class Probe {
 abstract java.applet.Applet result();
 void call(javax.swing.JFrame frame) { frame.pack(); }
 Object field() { return java.awt.Color.RED; }
 Object literal(int i) { switch (i) {case 0: case 1: case 2: return null; default: return javax.naming.Context.class;} }
 void ignored(java.beans.BeanInfo b, javax.lang.model.element.Element e) { e.getKind(); System.out.println("java.sql.Foo"); }
 java.rmi.Remote[] array() { return null; }
 javax.management.ObjectName name;
 javax.custom.Library provided() { return null; }
 static class Nested { Object test() {return java.lang.management.ManagementFactory.class;} }
}
class Other { Object duplicate() {return java.awt.Frame.class;} }
EOF
cat > "$tmp/Library.java" <<'EOF'
package javax.custom; public class Library {}
EOF
javac --release 8 -g:none -d "$tmp" "$tmp"/*.java
jar cf references/libs/example.jar -C "$tmp" demo/Probe.class -C "$tmp" 'demo/Probe$Nested.class' -C "$tmp" demo/Other.class
jar cf references/libs/provided.jar -C "$tmp" javax
jar cf exceptions/libs/junit-example.jar -C "$tmp" cases/Allowed.class
jar cf exceptions/libs/ordinary.jar -C "$tmp" cases/Later.class -C "$tmp" cases/Fields.class -C "$tmp" cases/Annotation.class -C "$tmp" cases/Processor.class
for project in references exceptions; do
    (cd "$project" && "${LINT:-lint}" --check InvalidPackage --xml expected.xml .)
done
