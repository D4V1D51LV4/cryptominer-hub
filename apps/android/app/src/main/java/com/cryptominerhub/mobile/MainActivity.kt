package com.cryptominerhub.mobile

import android.Manifest
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import com.cryptominerhub.mobile.data.HubRepository
import com.cryptominerhub.mobile.ui.HubApp
import com.cryptominerhub.mobile.ui.HubTheme

class MainActivity : ComponentActivity() {
    private val notifPerm = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (Build.VERSION.SDK_INT >= 33) notifPerm.launch(Manifest.permission.POST_NOTIFICATIONS)
        setContent { HubTheme { HubApp() } }
    }

    override fun onStart() {
        super.onStart()
        HubRepository.get(this).start()
    }

    override fun onStop() {
        super.onStop()
        // Fora da tela, o monitoramento fica a cargo do verificador periódico (WorkManager).
        HubRepository.get(this).stop()
    }
}
