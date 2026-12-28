package example.pkg;

public class PropSub extends PropBase implements PropIface {
    // Covariant getter overriding superclass getter -> reports!
    @Override
    public String getText() { return ""; }
    public void setText(String s) {}

    // Covariant getter overriding interface getter -> must NOT report!
    @Override
    public String getIfaceText() { return ""; }
    public void setIfaceText(String s) {}

    // Inherited non-public getter from superclass -> reports on superclass getter!
    public void setInheritedNonPublic(int v) {}

    // Bad getter overriding super method -> must NOT report!
    @Override
    public boolean hasBaseFlag() { return true; }
    public void setBaseFlag(boolean v) {}
}
