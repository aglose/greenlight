package test.pkg;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

public class JavaBase {
    protected PendingIntent pending;
    public Intent topIntent;
    public PendingIntent getShared() { return null; }
    public static class Inherited extends BroadcastReceiver {
        @Override
        public void onReceive(Context context, Intent intent) {}
    }
}
