package example;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.view.View;
import androidx.core.app.NotificationCompat;

class Example extends Activity {
    void notifyUser(Context context, NotificationCompat.Builder builder) {
        Intent intent = new Intent(context, Forward.class);
        PendingIntent pending = PendingIntent.getBroadcast(context, 0, intent, 0);
        builder.setContentIntent(pending);
        builder.addAction(0, "Launch", pending);
        Intent service = new Intent(context, Relay.class);
        new NotificationCompat.Builder(context, "channel").setContentIntent(
                PendingIntent.getService(context, 0, service, 0));
        builder.setFullScreenIntent(PendingIntent.getBroadcast(context, 1, intent, 0), true);
        builder.setContentIntent(PendingIntent.getBroadcast(context, 2, new Intent(context, Forward.class), 0));
        builder.setContentIntent(PendingIntent.getActivity(context, 0, intent, 0));
    }

    void platform(Context context, android.app.Notification.Builder builder) {
        Intent intent = new Intent(context, Forward.class);
        builder.setContentIntent(PendingIntent.getBroadcast(context, 0, intent, 0));
    }

    void silent(Context context, NotificationCompat.Builder builder) {
        Intent intent = new Intent(context, Forward.class);
        intent = new Intent(context, Silent.class);
        builder.setContentIntent(PendingIntent.getBroadcast(context, 0, intent, 0));
    }

    <T extends android.widget.TextView> T bind(T view) { return view; }
    <T> T attach(int id, T view) { return view; }
    <T extends View> T safe(T view) { return view; }
    View plain(View view) { return view; }

    void views(View root) {
        bind(findViewById(android.R.id.title)).setEnabled(true);
        this.bind(findViewById(2)).setEnabled(true);
        bind(root.findViewById(3)).setEnabled(true);
        attach(0, requireViewById(4)).toString();
        bind((android.widget.TextView) findViewById(5)).setEnabled(true);
        plain(findViewById(6)).setEnabled(true);
        safe(findViewById(8)).setEnabled(true);
        View value = bind(findViewById(7));
    }
}
