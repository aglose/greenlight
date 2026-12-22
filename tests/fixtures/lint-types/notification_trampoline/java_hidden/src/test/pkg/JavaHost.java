package test.pkg;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

public class JavaHost extends android.app.Activity {
    protected Intent javaField = new Intent(this, Alarm.class);

    public static class Inherited extends BroadcastReceiver {
        @Override
        public void onReceive(Context context, Intent intent) {
            context.startActivity(new Intent());
        }
    }
}
