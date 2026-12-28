package example.pkg;

import android.annotation.SuppressLint;
import java.util.List;

public class Props<T> {
    // 1. Non-public getters
    int getPackageVal() { return 0; }
    public void setPackageVal(int v) {}

    protected String getProtectedVal() { return ""; }
    public void setProtectedVal(String v) {}

    private boolean isPrivateFlag() { return false; }
    public void setPrivateFlag(boolean v) {}

    // 2. Static getter with non-static setter
    public static int getStaticVal() { return 0; }
    public void setStaticVal(int v) {}

    // 3. Getter/setter type mismatch
    public String getMismatch() { return ""; }
    public void setMismatch(int v) {}

    // 3b. Boxed vs primitive mismatch
    public Integer getBoxed() { return 0; }
    public void setBoxed(int v) {}

    // 3c. Generic type arguments mismatch
    public List<String> getItems() { return null; }
    public void setItems(List<Integer> v) {}

    // 3d. Overloaded setter matches getter type: must NOT report
    public String getOverloaded() { return ""; }
    public void setOverloaded(int v) {}
    public void setOverloaded(String v) {}

    // 3e. Type variable setter param: must NOT report
    public String getTypeVar() { return ""; }
    public void setTypeVar(T v) {}

    public String getMethodTypeVar() { return ""; }
    public <U> void setMethodTypeVar(U v) {}

    // 4. Bad getter names
    public boolean hasEnabled() { return false; }
    public void setEnabled(boolean v) {}

    public int count() { return 0; }
    public void setCount(int v) {}

    public boolean shouldRetry() { return false; }
    public void setRetry(boolean v) {}

    // 4b. setIsFoo + isFoo -> report on setter
    public boolean isVisible() { return false; }
    public void setIsVisible(boolean v) {}

    // 4c. Bad getter with dedicated setter already present: must NOT report
    public boolean canEdit() { return false; }
    public void setEdit(boolean v) {}
    public void setCanEdit(boolean v) {}

    // 4d. Bad getter with mismatched return type: must NOT report
    public String hasWrongType() { return ""; }
    public void setWrongType(boolean v) {}

    // 5. Valid properties: must NOT report
    public int getGood() { return 0; }
    public void setGood(int v) {}

    public boolean isReady() { return false; }
    public void setReady(boolean v) {}

    public List<String> getGoodList() { return null; }
    public void setGoodList(List<String> v) {}

    public int[] getArr() { return null; }
    public void setArr(int[] v) {}

    // 6. Non-likely setters: must NOT report
    protected int getProtOnly() { return 0; }
    protected void setProtOnly(int v) {}

    int getStatSetter() { return 0; }
    public static void setStatSetter(int v) {}

    int getTwoParams() { return 0; }
    public void setTwoParams(int a, int b) {}

    int getlower() { return 0; }
    public void setlower(int v) {}

    // 7. Fluent setter (non-void return) + acronym decapitalization
    int getURL() { return 0; }
    public Props<T> setURL(int v) { return this; }

    // 8. Suppressed
    @SuppressLint("KotlinPropertyAccess")
    int getSuppressed() { return 0; }
    public void setSuppressed(int v) {}
}
