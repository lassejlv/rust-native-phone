package dev.rustnative.phone

import android.app.ActivityManager
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.os.Handler
import android.os.Looper

/** Main-thread callbacks must not update views between activity instances. */
internal object WorkDelivery {
    private var current: Host? = null
    private var wakePending = false
    private val pending = mutableListOf<() -> Unit>()

    fun attach(host: Host) {
        current = host
        val queued = pending.toList()
        pending.clear()
        queued.forEach { it() }
        if (wakePending) {
            wakePending = false
            Native.wake()
        }
    }

    fun detach(host: Host) {
        if (current === host) current = null
    }

    fun send(event: () -> Unit) {
        if (current != null) event() else pending.add(event)
    }

    fun wake() {
        if (current != null) Native.wake() else wakePending = true
    }
}

/** Also runs when the process starts without an activity. */
class RefreshService : JobService() {
    companion object {
        private const val ID = 0x524e5001
        private const val SUCCESS = 0
        private const val UNAVAILABLE = 1
        private const val DENIED = 2
        private const val REJECTED = 3
        private const val EXPIRED = 4
        private const val CANCELLED = 5
        private var running: RefreshService? = null

        fun request(context: Context, delay: Long): Int {
            val scheduler = context.getSystemService(JobScheduler::class.java) ?: return UNAVAILABLE
            return try {
                val component = ComponentName(context, RefreshService::class.java)
                @Suppress("DEPRECATION")
                context.packageManager.getServiceInfo(component, 0)
                if (delay < 0) {
                    scheduler.cancel(ID)
                } else {
                    if (context.getSystemService(ActivityManager::class.java)?.isBackgroundRestricted == true) {
                        return DENIED
                    }
                    val job = JobInfo.Builder(ID, component).setMinimumLatency(delay).build()
                    if (scheduler.schedule(job) != JobScheduler.RESULT_SUCCESS) return REJECTED
                }
                running?.stop(CANCELLED)
                SUCCESS
            } catch (_: SecurityException) {
                DENIED
            } catch (_: android.content.pm.PackageManager.NameNotFoundException) {
                UNAVAILABLE
            } catch (_: RuntimeException) {
                REJECTED
            }
        }
    }

    private var active: JobParameters? = null
    private val main = Handler(Looper.getMainLooper())

    override fun onStartJob(params: JobParameters): Boolean {
        val started = try {
            Native.startJob(filesDir.path) { result ->
                main.post {
                    if (active === params) {
                        jobFinished(params, false)
                        stop(result)
                    }
                }
            }
        } catch (_: UnsatisfiedLinkError) {
            return false
        }
        if (started) {
            running = this
            active = params
        } else {
            WorkDelivery.send { Native.jobResult(UNAVAILABLE) }
        }
        return started
    }

    override fun onStopJob(params: JobParameters): Boolean {
        if (active?.jobId == params.jobId) stop(EXPIRED)
        return false
    }

    private fun stop(result: Int) {
        active = null
        running = null
        Native.stopJob()
        WorkDelivery.send { Native.jobResult(result) }
    }
}
