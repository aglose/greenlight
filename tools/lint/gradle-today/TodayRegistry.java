import com.android.tools.lint.checks.GradleDetector;
import com.android.tools.lint.checks.ManifestDetector;
import com.android.tools.lint.client.api.IssueRegistry;
import com.android.tools.lint.detector.api.ApiKt;
import com.android.tools.lint.detector.api.Issue;
import java.util.Calendar;
import java.util.List;

/**
 * A lint registry without issues that sets, when lint loads it, the date lint's target SDK checks
 * take for today to LINT_TODAY (`2023-06-01`), as LintOn.java does for the command line.
 */
public class TodayRegistry extends IssueRegistry {
    public TodayRegistry() {
        String[] date = System.getenv("LINT_TODAY").split("-");
        Calendar today = Calendar.getInstance();
        today.set(Integer.parseInt(date[0]), Integer.parseInt(date[1]) - 1, Integer.parseInt(date[2]));
        ManifestDetector.Companion.setCalendar(today);
        GradleDetector.Companion.setCalendar(today);
    }

    @Override
    public List<Issue> getIssues() {
        return List.of();
    }

    @Override
    public int getApi() {
        return ApiKt.CURRENT_API;
    }
}
