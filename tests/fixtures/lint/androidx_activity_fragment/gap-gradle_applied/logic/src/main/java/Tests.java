import org.gradle.api.Plugin;
import org.gradle.api.Project;
import org.gradle.api.artifacts.VersionCatalogsExtension;

public class Tests implements Plugin<Project> {
    @Override
    public void apply(Project target) {
        var libs = target.getExtensions().getByType(VersionCatalogsExtension.class).named("libs");
        target.getPluginManager().apply(libs.findPlugin("speed").get().get().getPluginId());
    }
}
