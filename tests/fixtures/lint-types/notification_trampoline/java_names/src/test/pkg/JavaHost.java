package test.pkg;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;

public class JavaHost {
    public static final PendingIntent PI = null;
    public static final Intent INTENT = new Intent(null, JavaX.class);
    protected Intent mine = new Intent(null, JavaX.class);
    public static PendingIntent getBroadcast(Context c, int a, Intent i, int f) { return null; }
    public Intent getOther() { return null; }
}
