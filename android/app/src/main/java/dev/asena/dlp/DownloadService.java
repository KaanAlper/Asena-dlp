package dev.asena.dlp;

import android.app.Notification;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Binder;
import android.os.Build;
import android.os.IBinder;

import androidx.core.app.NotificationCompat;

/** Seal's DownloadService: it does nothing but hold a foreground notification while downloads run. */
public class DownloadService extends Service {
    @Override
    public IBinder onBind(Intent intent) {
        PendingIntent open = PendingIntent.getActivity(this, 0, new Intent(this, MainActivity.class), PendingIntent.FLAG_IMMUTABLE);
        Notification n = new NotificationCompat.Builder(this, Notifier.SERVICE_CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_stat_asena)
                .setContentTitle("Asena is downloading…")
                .setOngoing(true)
                .setContentIntent(open)
                .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
                .build();
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(Notifier.SERVICE_NOTIFICATION_ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
        } else {
            startForeground(Notifier.SERVICE_NOTIFICATION_ID, n);
        }
        return new Binder();
    }

    @Override
    public boolean onUnbind(Intent intent) {
        stopForeground(true);
        stopSelf();
        return super.onUnbind(intent);
    }
}
