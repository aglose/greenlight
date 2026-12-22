import com.android.tools.lint.Main;
import com.android.tools.lint.checks.GradleDetector;
import com.android.tools.lint.checks.ManifestDetector;
import java.util.Calendar;

/**
 * Android lint's command line on another day: what its target SDK checks
 * (`ExpiredTargetSdkVersion`, `ExpiringTargetSdkVersion`) take for today is LINT_TODAY
 * (`2023-06-01`). lint keeps that date in a field its own tests set.
 *
 * To record a fixture with it, name a script as `LINT` for oracle.sh that runs, with lint's jars:
 *
 *   java -cp "$LINT_HOME/lib/*" tools/lint/LintOn.java "$@"
 *
 * and give the case a greenlight.toml with the same date (`[lint] today = "2023-06-01"`).
 */
public class LintOn {
    public static void main(String[] args) {
        String[] date = System.getenv("LINT_TODAY").split("-");
        Calendar today = Calendar.getInstance();
        today.set(Integer.parseInt(date[0]), Integer.parseInt(date[1]) - 1, Integer.parseInt(date[2]));
        ManifestDetector.Companion.setCalendar(today);
        GradleDetector.Companion.setCalendar(today);
        Main.main(args);
    }
}
