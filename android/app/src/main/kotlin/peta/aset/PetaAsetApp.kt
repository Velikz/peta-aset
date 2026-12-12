package peta.aset

import android.app.Application
import org.maplibre.android.MapLibre
import peta.aset.data.BasisPeta
import peta.aset.data.Pengaturan
import peta.aset.data.Repositori
import peta.aset.sinkron.KerjaSinkron

class PetaAsetApp : Application() {
    lateinit var repo: Repositori
        private set

    override fun onCreate() {
        super.onCreate()
        MapLibre.getInstance(this)
        repo = Repositori(this, BasisPeta.buat(this), Pengaturan(this))
        if (repo.pengaturan.terpasang) KerjaSinkron.jadwalkanBerkala(this)
    }
}
