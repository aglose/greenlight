package example.pkg;

import android.annotation.SuppressLint;
import android.view.View;
import java.util.Comparator;
import java.util.concurrent.Callable;
import java.util.concurrent.Executor;
import java.util.function.Consumer;

public class Lambdas {
    public interface MySam {
        void onEvent(int code);
    }

    public interface SamWithDefaultAndStatic {
        void runIt();
        default void helper() {}
        static void util() {}
    }

    public interface SamWithObjectMethod {
        void apply(String s);
        boolean equals(Object o);
        int hashCode();
        String toString();
    }

    public interface NotSamTwoMethods {
        void a();
        void b();
    }

    public interface MarkerInterface {}

    public interface SubSamEmpty extends MySam {}

    public interface SubSamExtra extends MySam {
        void extra();
    }

    public static abstract class AbstractSamLike {
        public abstract void run();
    }

    // Should report: Runnable not last
    public void runFirst(Runnable r, int delay) {}

    // Should report: middle SAM param (index 2)
    public void middleSam(int a, MySam cb, String b) {}

    // Should report: rightmost non-last SAM (index 2, "c")
    public void twoSamsBeforeInt(Runnable r, Callable<String> c, int x) {}

    // Should NOT report: last param is SAM
    public void samLast(Runnable r1, int x, Runnable r2) {}

    // Should NOT report: single param
    public void singleParam(Runnable r) {}

    // Should NOT report: Executor exempted
    public void executorFirst(Executor e, int x) {}

    // Should report: Runnable before Executor before int (Executor skipped, Runnable reported)
    public void runnableAndExecutor(Runnable r, Executor e, int x) {}

    // Should report: custom SAM variants
    public void customDefault(SamWithDefaultAndStatic cb, int x) {}
    public void customWithObject(SamWithObjectMethod cb, int x) {}

    // Should report: JDK & Android SAMs
    public void comparatorFirst(Comparator<String> cmp, String s) {}
    public void consumerFirst(Consumer<String> c, int x) {}
    public void clickListenerFirst(View.OnClickListener l, int id) {}

    // Should NOT report: non-SAM interfaces / abstract class / arrays / varargs
    public void notSamTwo(NotSamTwoMethods cb, int x) {}
    public void markerFirst(MarkerInterface m, int x) {}
    public void subEmpty(SubSamEmpty cb, int x) {}
    public void subExtra(SubSamExtra cb, int x) {}
    public void abstractClassFirst(AbstractSamLike a, int x) {}
    public void arrayFirst(Runnable[] rs, int x) {}
    public void varargsLast(int x, Runnable... rs) {}

    // Constructor with SAM not last
    public Lambdas(Runnable r, int x) {}

    // Protected in public class: should report
    protected void protectedSam(Runnable r, final int count) {}

    // Non-API: should NOT report
    void packageSam(Runnable r, int x) {}
    private void privateSam(Runnable r, int x) {}

    // Annotated last parameter: check location
    public void annotatedLast(Runnable r, @Deprecated final String label) {}

    // Suppressed
    @SuppressLint("LambdaLast")
    public void suppressedSam(Runnable r, int x) {}

    public static class Nested {
        public void nestedSam(Runnable r, int x) {}
    }
}
