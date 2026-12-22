package test.pkg;

import android.app.Service;
import android.content.Intent;
import android.os.IBinder;

public class JavaService extends Service {
    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        startActivity(intent);
        return START_NOT_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
