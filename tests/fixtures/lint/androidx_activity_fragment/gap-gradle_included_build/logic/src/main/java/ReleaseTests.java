import org.gradle.api.Plugin;
import org.gradle.api.Project;

public class ReleaseTests implements Plugin<Project> {
    public void apply(Project target) {
        target.getExtensions().configure(com.android.build.api.dsl.LibraryExtension.class, e -> e.setTestBuildType("release"));
    }
}
