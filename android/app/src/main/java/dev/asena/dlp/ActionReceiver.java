package dev.asena.dlp;

import android.content.BroadcastReceiver;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.widget.Toast;

/** Seal's NotificationActionReceiver: Cancel stops a task, "Copy report" copies the error. */
public class ActionReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        if (intent == null) return;
        int notificationId = intent.getIntExtra(Notifier.NOTIFICATION_ID_KEY, 0);
        int action = intent.getIntExtra(Notifier.ACTION_KEY, Notifier.ACTION_CANCEL_TASK);
        if (action == Notifier.ACTION_CANCEL_TASK) {
            Notifier.cancel(context, notificationId);
            try { Notifier.nativeCancel(intent.getIntExtra(Notifier.TASK_ID_KEY, notificationId)); } catch (UnsatisfiedLinkError ignored) {}
        } else if (action == Notifier.ACTION_ERROR_REPORT) {
            String report = intent.getStringExtra(Notifier.ERROR_REPORT_KEY);
            if (report != null && !report.isEmpty()) {
                ClipboardManager cm = (ClipboardManager) context.getSystemService(Context.CLIPBOARD_SERVICE);
                cm.setPrimaryClip(ClipData.newPlainText(null, report));
                Toast.makeText(context, "Error report copied to clipboard", Toast.LENGTH_SHORT).show();
                Notifier.cancel(context, notificationId);
            }
        }
    }
}
