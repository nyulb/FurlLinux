package io.github.nyulb.furl

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.DocumentsContract
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Keeps the app and the processor awake while something is packed or unpacked, and shows how far it is. The work itself is done elsewhere, see `Furl`. */
class WorkService : Service() {
    private val scope = MainScope()
    private val furl get() = (application as FurlApplication).furl
    private val notes get() = getSystemService(NotificationManager::class.java)
    private var awake: PowerManager.WakeLock? = null
    private var watching = false
    private var last = 0

    override fun onBind(intent: Intent?) = null
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        last = startId
        val job = furl.job
        if (intent?.action == CANCEL) {
            job?.cancel()
            if (!watching) stopSelf(startId)
            return START_NOT_STICKY
        }
        for ((id, name, weight) in listOf(Triple(WORK, R.string.channel_work, NotificationManager.IMPORTANCE_LOW), Triple(DONE, R.string.channel_done, NotificationManager.IMPORTANCE_DEFAULT)))
            notes.createNotificationChannel(NotificationChannel(id, getString(name), weight))
        notes.cancel(DONE_ID)
        val note = noteOf(job)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) startForeground(WORK_ID, note, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC) else startForeground(WORK_ID, note)
        if (!watching) scope.launch { watch() }
        return START_NOT_STICKY
    }
    private suspend fun watch() {
        watching = true
        awake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "furl:work").apply { acquire(6 * 3600_000L) }
        var job = furl.job
        while (job?.state == JobState.Running) {
            notes.notify(WORK_ID, noteOf(job))
            delay(500)
            if (job.state != JobState.Running) {
                // whoever has cancelled it knows
                if (!furl.visible && job.state != JobState.Cancelled) notes.notify(DONE_ID, endOf(job))
                job = furl.job
            }
        }
        watching = false
        release()
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf(last)
    }
    private fun release() { awake?.let { if (it.isHeld) it.release() }; awake = null }
    override fun onDestroy() { scope.cancel(); release() }
    /** Android gives such work six hours a day. It goes on without us for as long as the app is there. */
    override fun onTimeout(startId: Int, fgsType: Int) { stopForeground(STOP_FOREGROUND_REMOVE); stopSelf() }

    private fun builder(channel: String) = Notification.Builder(this, channel).setSmallIcon(R.drawable.furl_note).setColor(getColor(R.color.coral))
        .setContentIntent(PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE))
    private fun noteOf(job: Job?): Notification {
        val b = builder(WORK).setOngoing(true).setOnlyAlertOnce(true).setCategory(Notification.CATEGORY_PROGRESS)
        val p = job?.let { runCatching { Native.progress(it.number) }.getOrNull() } ?: return b.setContentTitle(getString(R.string.app_name)).build()
        val part = p.part()
        val left = p.left()?.let { " · " + getString(R.string.time_left, clock(it + 0.5)) }.orEmpty()
        val cancel = PendingIntent.getService(this, 1, Intent(this, WorkService::class.java).setAction(CANCEL), PendingIntent.FLAG_IMMUTABLE)
        return b.setContentTitle(getString(job.kind.doing, job.what)).setContentText("${(part * 100).toInt()}%$left").setProgress(1000, (part * 1000).toInt(), p.total == 0L)
            .addAction(Notification.Action.Builder(null, getString(R.string.cancel), cancel).build()).build()
    }
    private fun endOf(job: Job): Notification {
        val title = when (job.state) {
            JobState.Finished -> if (job.kind == JobKind.Test) getString(R.string.everything_in_order) else getString(job.kind.doneIn, duration(this, job.stats?.seconds ?: 0.0))
            else -> getString(R.string.failed)
        }
        return builder(DONE).setContentTitle(title).setContentText(job.error.ifEmpty { job.what }).setAutoCancel(true).build()
    }

    companion object {
        private const val WORK = "work"
        private const val DONE = "done"
        private const val WORK_ID = 1
        private const val DONE_ID = 2
        private const val CANCEL = "cancel"
        /** Without it the work goes on as well, only not for sure once the app is out of sight. */
        fun start(context: Context, files: List<Uri>) {
            val plain = Intent(context, WorkService::class.java)
            // Files that were lent to the window can be read for as long as there is one. So the service gets them as well, for somebody may wipe the window away.
            val lent = files.filter { it.scheme == "content" && !DocumentsContract.isTreeUri(it) }
            val clip = lent.firstOrNull()?.let { ClipData.newRawUri(null, it) }
            lent.drop(1).forEach { clip!!.addItem(ClipData.Item(it)) }
            val with = Intent(plain).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION).apply { clipData = clip }
            runCatching { context.startForegroundService(if (clip != null) with else plain) }.recoverCatching { context.startForegroundService(plain) }
        }
        fun forgetEnd(context: Context) = context.getSystemService(NotificationManager::class.java).cancel(DONE_ID)
    }
}
