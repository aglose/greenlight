package sample;

import android.os.Build;
import android.os.VibrationEffect;
import android.widget.TextView;
import androidx.annotation.RequiresApi;

public class JavaProbe {
    public static void render(TextView view) {
        view.setText("Java sample");
        VibrationEffect.createOneShot(10L, 50);
    }

    public static void renderClean(TextView view) {
        view.setText(R.string.sample_label);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            VibrationEffect.createOneShot(10L, 50);
        }
    }

    @RequiresApi(Build.VERSION_CODES.O)
    public static void renderRequiresApi() {
        VibrationEffect.createOneShot(10L, 50);
    }
}
