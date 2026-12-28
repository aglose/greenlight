package example.pkg;

public class LambdaSub extends Lambdas {
    public LambdaSub() {
        super(() -> {}, 0);
    }

    @Override
    public void runFirst(Runnable r, int delay) {}
}
