package dev.asena.dlp;

import android.app.Activity;
import android.app.NotificationChannel;
import android.app.NotificationChannelGroup;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.ServiceConnection;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.IBinder;

import androidx.core.app.NotificationCompat;
import androidx.core.content.FileProvider;

import java.io.File;

/**
 * Seal's NotificationUtil and the start/stop of its DownloadService, called from Rust over JNI.
 * One channel for download progress and results, one for the foreground service that keeps the
 * process alive while something downloads.
 */
public final class Notifier {
    static final String CHANNEL_ID = "download_notification";
    static final String SERVICE_CHANNEL_ID = "download_service";
    static final String GROUP_ID = "asena.download.notification";
    static final int SERVICE_NOTIFICATION_ID = 123;

    static final String ACTION_KEY = "dev.asena.dlp.action";
    static final String TASK_ID_KEY = "dev.asena.dlp.taskId";
    static final String NOTIFICATION_ID_KEY = "dev.asena.dlp.notificationId";
    static final String ERROR_REPORT_KEY = "dev.asena.dlp.error_report";
    static final int ACTION_CANCEL_TASK = 0;
    static final int ACTION_ERROR_REPORT = 1;

    private static boolean bound = false;
    private static ServiceConnection connection;

    private Notifier() {}

    // NativeActivity opens libasena_dlp.so with its own loader, which does not make the Rust JNI exports
    // visible to Java. Loading it here too (dlopen returns the same, already open handle) binds the
    // native methods below; without it every call threw UnsatisfiedLinkError.
    static {
        System.loadLibrary("asena_dlp");
    }

    /** Implemented in Rust: the notification's Cancel button asks the queue to cancel a task. */
    public static native void nativeCancel(int taskId);
    /** Implemented in Rust: CookieWebViewActivity returns captured Netscape cookies. */
    public static native void nativeCookies(String url, String netscape);
    /** Implemented in Rust: MainActivity SAF folder picker returns resolved directory path. */
    public static native void nativeDirPicked(String key, String path);
    /** Implemented in Rust: the Back button closes the top-most dialog or page, or backgrounds the app. */
    public static native void nativeBack();
    /** Implemented in Rust: a link shared to (or opened with) the app, queued for the download sheet;
     *  quick: show only the sheet over the app it came from. */
    public static native void nativeShared(String text, boolean quick);

    private static NotificationManager nm(Context c) {
        return (NotificationManager) c.getSystemService(Context.NOTIFICATION_SERVICE);
    }

    public static void init(Context c) {
        if (Build.VERSION.SDK_INT < 26) return;
        NotificationManager m = nm(c);
        m.createNotificationChannelGroup(new NotificationChannelGroup(GROUP_ID, "Download"));
        NotificationChannel ch = new NotificationChannel(CHANNEL_ID, "Download", NotificationManager.IMPORTANCE_LOW);
        ch.setDescription("Notify of downloaded files and progress");
        ch.setGroup(GROUP_ID);
        NotificationChannel sv = new NotificationChannel(SERVICE_CHANNEL_ID, "Download", NotificationManager.IMPORTANCE_LOW);
        sv.setDescription("Asena is downloading…");
        sv.setGroup(GROUP_ID);
        m.createNotificationChannel(ch);
        m.createNotificationChannel(sv);
    }

    public static boolean permitted(Context c) {
        if (Build.VERSION.SDK_INT >= 33) {
            return c.checkSelfPermission("android.permission.POST_NOTIFICATIONS") == PackageManager.PERMISSION_GRANTED;
        }
        return true;
    }

    public static void requestPermission(Activity a) {
        if (Build.VERSION.SDK_INT >= 33 && !permitted(a)) {
            a.requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 77);
        }
    }

    private static PendingIntent receiverIntent(Context c, int notificationId, int action, String key, String value) {
        Intent i = new Intent(c.getApplicationContext(), ActionReceiver.class)
                .putExtra(NOTIFICATION_ID_KEY, notificationId)
                .putExtra(ACTION_KEY, action);
        if (action == ACTION_CANCEL_TASK) i.putExtra(TASK_ID_KEY, notificationId);
        if (key != null) i.putExtra(key, value);
        return PendingIntent.getBroadcast(c.getApplicationContext(), notificationId, i,
                PendingIntent.FLAG_ONE_SHOT | PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** notifyProgress: an ongoing notification with a bar and a Cancel action. */
    public static void progress(Context c, int id, String title, int percent, String text) {
        NotificationCompat.Builder b = new NotificationCompat.Builder(c, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_stat_asena)
                .setContentTitle(title)
                .setProgress(100, Math.max(percent, 0), percent <= 0)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setStyle(new NotificationCompat.BigTextStyle().bigText(text))
                .addAction(0, "Cancel", receiverIntent(c, id, ACTION_CANCEL_TASK, null, null));
        nm(c).notify(id, b.build());
    }

    /** finishNotification: tapping it opens the file. */
    public static void finish(Context c, int id, String title, String text, String path) {
        NotificationManager m = nm(c);
        m.cancel(id);
        NotificationCompat.Builder b = new NotificationCompat.Builder(c, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_stat_asena)
                .setContentTitle(title)
                .setContentText(text)
                .setOngoing(false)
                .setAutoCancel(true);
        if (path != null && !path.isEmpty()) {
            try {
                Uri uri = FileProvider.getUriForFile(c, c.getPackageName() + ".fileprovider", new File(path));
                Intent view = new Intent(Intent.ACTION_VIEW)
                        .setDataAndType(uri, c.getContentResolver().getType(uri))
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                b.setContentIntent(PendingIntent.getActivity(c, 0, view, PendingIntent.FLAG_IMMUTABLE));
            } catch (Exception ignored) {
            }
        }
        m.notify(id, b.build());
    }

    /** notifyError: a "Copy report" action puts the error on the clipboard. */
    public static void error(Context c, int id, String title, String text, String report) {
        NotificationManager m = nm(c);
        m.cancel(id);
        NotificationCompat.Builder b = new NotificationCompat.Builder(c, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_stat_asena)
                .setContentTitle(title)
                .setContentText(text)
                .setOngoing(false)
                .addAction(0, "Copy report", receiverIntent(c, id, ACTION_ERROR_REPORT, ERROR_REPORT_KEY, report));
        m.notify(id, b.build());
    }

    public static void cancel(Context c, int id) {
        nm(c).cancel(id);
    }

    public static void cancelAll(Context c) {
        nm(c).cancelAll();
    }

    /** App.startService / App.stopService: bind the foreground service while a download runs. */
    public static synchronized void service(Context c, boolean on) {
        Context app = c.getApplicationContext();
        if (on && !bound) {
            connection = new ServiceConnection() {
                @Override public void onServiceConnected(ComponentName name, IBinder binder) {}
                @Override public void onServiceDisconnected(ComponentName name) {}
            };
            bound = app.bindService(new Intent(app, DownloadService.class), connection, Context.BIND_AUTO_CREATE);
        } else if (!on && bound) {
            bound = false;
            try { app.unbindService(connection); } catch (Exception ignored) {}
        }
    }
}
