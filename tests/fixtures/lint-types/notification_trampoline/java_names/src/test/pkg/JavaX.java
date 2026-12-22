package test.pkg;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

public class JavaX extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        context.startActivity(new Intent());
    }
}
