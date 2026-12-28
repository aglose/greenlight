package example;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

class Forward extends BroadcastReceiver {
    @Override public void onReceive(Context context, Intent intent) {
        context.startActivity(intent);
    }
}

abstract class Relay extends android.app.Service {
    @Override public int onStartCommand(Intent intent, int flags, int id) {
        startActivity(intent);
        return START_NOT_STICKY;
    }
}

class Silent extends BroadcastReceiver {
    @Override public void onReceive(Context context, Intent intent) {}
    void elsewhere(Context context, Intent intent) {
        context.startActivity(intent);
    }
}
