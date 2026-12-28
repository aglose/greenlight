// Regenerate with java -cp "$LINT_CLASSPATH" tools/lint/ExportSdkIndex.java > src/rules/lint/sdk_index.tsv.gz
// Uses lint-checks 32.6.0-alpha08's bundled snapshot. No network or project sources.
import com.android.tools.lint.checks.GooglePlaySdkIndex;
import com.android.tools.lint.checks.Index;
import java.io.ByteArrayInputStream;
import java.util.*;
import java.util.zip.GZIPInputStream;

class ExportSdkIndex extends GooglePlaySdkIndex {
    protected ReadUrlDataResult readUrlData(String url, int timeout, long modified) { throw new AssertionError(url); }
    public void error(Throwable t, String message) { throw new IllegalStateException(message, t); }

    // Each row groups all versions with identical advisory text for one artifact.
    final Map<String, Set<String>> rows = new TreeMap<>();
    void add(String ga, String version, String kind, String message) {
        String text = message.replace(ga + " version " + version + " ", "{} ")
                .replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t").replace("\r", "\\r");
        rows.computeIfAbsent(ga + "\t" + kind + "\t" + text, k -> new TreeSet<>()).add(version);
    }

    void export() throws Exception {
        var stream = GooglePlaySdkIndex.class.getResourceAsStream("/sdk-index-offline-snapshot.proto.gz");
        byte[] data = new GZIPInputStream(stream).readAllBytes();
        initialize(new ByteArrayInputStream(data));
        for (var sdk : Index.parseFrom(data).getSdksList()) {
            for (var library : sdk.getLibrariesList()) {
                var id = library.getLibraryId().getMavenId();
                String g = id.getGroupId(), a = id.getArtifactId(), ga = g + ":" + a;
                String latest = getLatestVersion(g,a);
                if (latest != null) add(ga, latest, "latest", "");
                if (isLibraryDeprecated(g, a, "", null)) add(ga, "*", "deprecated", generateDeprecatedMessage(g, a));
                for (var entry : library.getVersionsList()) {
                    String v = entry.getVersionString();
                    boolean block = hasLibraryBlockingIssues(g, a, v);
                    if (block) add(ga, v, "blocking", "");
                    if (isLibraryNonCompliant(g, a, v, null))
                        add(ga, v, "policy", block ? generateBlockingPolicyMessage(g,a,v) : generatePolicyMessage(g,a,v));
                    if (block && hasLibraryCriticalIssues(g,a,v,null))
                        add(ga, v, "critical", generateBlockingCriticalMessage(g,a,v));
                    if (hasLibraryVulnerabilityIssues(g,a,v,null))
                        for (var msg : generateVulnerabilityMessages(g,a,v)) add(ga, v, "vulnerability", msg.getDescription());
                    if (isLibraryOutdated(g,a,v,null))
                        add(ga, v, "outdated", block ? generateBlockingOutdatedMessage(g,a,v) : generateOutdatedMessage(g,a,v));
                }
            }
        }
        // Lint uses the small group indexes for offline version checks.
        // Keep only stable AndroidX releases. Preview selection has different rules.
        var source = com.android.ide.common.repository.GoogleMavenRepository.class.getProtectionDomain().getCodeSource();
        var factory = javax.xml.parsers.DocumentBuilderFactory.newInstance();
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        var parser = factory.newDocumentBuilder();
        try (var jar = new java.util.zip.ZipFile(new java.io.File(source.getLocation().toURI()))) {
            for (var file : Collections.list(jar.entries())) {
                if (!file.getName().startsWith("versions-offline/androidx/") || !file.getName().endsWith("/group-index.xml")) continue;
                var group = parser.parse(jar.getInputStream(file)).getDocumentElement();
                for (var child = group.getFirstChild(); child != null; child = child.getNextSibling()) {
                    if (!(child instanceof org.w3c.dom.Element artifact)) continue;
                    for (String version : artifact.getAttribute("versions").split(",")) {
                        if (version.matches("[0-9]+([.][0-9]+)*"))
                            add(group.getTagName() + ":" + artifact.getTagName(), version, "maven", "");
                    }
                }
            }
        }
        try (var out = new java.util.zip.GZIPOutputStream(System.out)) {
            for (var row : rows.entrySet()) {
                String line = row.getKey() + "\t" + String.join(",", row.getValue()) + "\n";
                out.write(line.getBytes(java.nio.charset.StandardCharsets.UTF_8));
            }
        }
    }

    public static void main(String[] args) throws Exception { new ExportSdkIndex().export(); }
}
