package org.athletica.cabinet

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import org.athletica.cabinet.ui.CabinetApp
import org.athletica.cabinet.ui.CabinetTheme

/** Единственный экран приложения: Compose-дерево кабинета. */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val app = application as CabinetApplication
        setContent {
            CabinetTheme {
                CabinetApp(app)
            }
        }
    }
}
