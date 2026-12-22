package test.pkg;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

public class JavaLaunching extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        context.startActivity(new Intent());
    }

    public static class Nested extends BroadcastReceiver {
        @Override
        public void onReceive(Context context, Intent intent) {
            context.startActivity(new Intent());
        }
    }
}
