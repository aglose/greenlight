package example.pkg;

import android.annotation.SuppressLint;

public class Keywords {
    public int val;
    protected String when;
    public int in, is, ok;
    int packagePrivateVal;
    private int fun;

    public void fun() {}
    public void as() {}
    public void in() {}
    public void is() {}
    public void object() {}
    public void typealias() {}
    public void typeof() {}
    public void val() {}
    public void var() {}
    protected void when() {}

    // Non-API methods: must not report
    void packagePrivateFun() {}
    private void privateObject() {}
    void in(int x) {}

    // Soft / modifier keywords: must not report
    public void open() {}
    public void data() {}
    public void sealed() {}
    public void suspend() {}
    public void inline() {}
    public void operator() {}
    public void value() {}
    public void by() {}
    public int openField;

    // Anonymous class: must not report
    public Object anon = new Object() {
        public void fun() {}
        public int val;
    };

    // Suppress annotations: must not report
    @SuppressLint("NoHardKeywords")
    public void when(int ignored) {}

    @SuppressLint("NoHardKeywords")
    public int as;

    @SuppressWarnings("NoHardKeywords")
    public void var(int ignored) {}

    //noinspection AndroidLintNoHardKeywords
    public void object(int ignored) {}

    public static class NestedPublic {
        public void fun() {}
        public int var;
    }

    static class NestedPackage {
        public void fun() {}
    }
}

class PackagePrivateClass {
    public void fun() {}
    public int val;

    public static class PublicInsidePackagePrivate {
        public void when() {}
    }
}
