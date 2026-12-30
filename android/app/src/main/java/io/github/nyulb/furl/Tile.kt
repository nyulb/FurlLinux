package io.github.nyulb.furl

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import kotlinx.coroutines.Job as Watch
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** The tile in the quick settings: it begins a new archive, or shows how far the work is that is being done. */
class FurlTile : TileService() {
    private val scope = MainScope()
    private var watch: Watch? = null
    private val job get() = (application as FurlApplication).furl.job?.takeIf { it.state == JobState.Running }

    override fun onStartListening() {
        watch?.cancel()
        watch = scope.launch { while (true) { show(); delay(500) } }
    }
    override fun onStopListening() { watch?.cancel() }
    override fun onDestroy() = scope.cancel()

    private fun show() {
        val tile = qsTile ?: return
        val job = job
        tile.state = if (job != null) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        tile.label = if (job != null) getString(job.kind.doing, job.what) else getString(R.string.new_archive)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) tile.subtitle = job?.progress()?.takeIf { it.hasBegun }?.let { "${it.percent()}%" } ?: getString(R.string.app_name)
        tile.updateTile()
    }

    override fun onClick() = if (isLocked) unlockAndRun(::go) else go()
    @SuppressLint("StartActivityAndCollapseDeprecated") // there was no other way up to Android 13
    private fun go() {
        val to = Intent(this, MainActivity::class.java).setAction(if (job != null) Intent.ACTION_MAIN else MainActivity.PACK).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) startActivityAndCollapse(PendingIntent.getActivity(this, 2, to, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
        else @Suppress("DEPRECATION") startActivityAndCollapse(to)
    }
}
