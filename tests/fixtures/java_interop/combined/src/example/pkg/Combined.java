package example.pkg;

import android.annotation.SuppressLint;
import android.content.Context;
import android.view.View;
import example.pkg.other.ExternalSam;

public class Combined extends View {
    public Combined(Context context) {
        super(context);
    }

    // Cross-package imported SAM interface before varargs
    public void runWithVarargs(ExternalSam cb, int... ids) {}

    // Compiled superclass getter (View.getId() returns int): getter is PsiCompiledElement -> must NOT report!
    public void setId(String customId) {}

    // hasFoo() + setFoo() + setOtherFoo():
    // setFoo triggers badGetter=hasFoo; setOtherFoo has badSetter="setFoo" which exists -> must NOT double-report on setOtherFoo!
    public boolean hasFoo() { return false; }
    public void setFoo(boolean v) {}
    public void setOtherFoo(boolean v) {}

    // Suppress on setter vs getter
    int getSuppressOnSetter() { return 0; }
    @SuppressLint("KotlinPropertyAccess")
    public void setSuppressOnSetter(int v) {}

    // Hard keyword method
    public void when() {}
}
