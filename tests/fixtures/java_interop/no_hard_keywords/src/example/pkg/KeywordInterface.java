package example.pkg;

public interface KeywordInterface {
    int val = 1;
    void fun();
    default void object() {}
    static void when() {}
    private void in() {}
}
