package com.cryptominerhub.mobile

import android.app.Application
import com.cryptominerhub.mobile.core.Notifier
import com.cryptominerhub.mobile.data.MonitorWorker

class HubApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        Notifier.ensureChannel(this)
        MonitorWorker.schedule(this)
    }
}
