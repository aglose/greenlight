import java.util.Map;
import org.gradle.api.Plugin;
import org.gradle.api.Project;

public class TestsPlugin implements Plugin<Project> {
    @Override
    public void apply(Project project) {
        project.getConfigurations().configureEach(c -> c.exclude(Map.of("module", "fragment-testing-manifest")));
    }
}
