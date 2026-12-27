use egui_kittest::{Harness, kittest::Queryable};
use kilim_pencere::{
    KapatmaKarari, KilimCerceve, KilimUygulama, PencereDenetimi, PencereDugmeStili,
    PencereYapilandirma, TasarimPaleti,
};
use kilim_tema::{Aydinlik, Gorunum, TemaTercihi, Varyant};

struct OrnekUygulama {
    tercih: TemaTercihi,
    kapatma_karari: KapatmaKarari,
    kare_basladi: bool,
    ust_cizildi: bool,
    govde_cizildi: bool,
}

impl OrnekUygulama {
    fn yeni(kapatma_karari: KapatmaKarari) -> Self {
        let mut tercih = TemaTercihi::varsayilan(Varyant::CamGobegiAltin);
        tercih.gorunum = Gorunum::Kilim;
        tercih.aydinlik = Aydinlik::Koyu;
        Self {
            tercih,
            kapatma_karari,
            kare_basladi: false,
            ust_cizildi: false,
            govde_cizildi: false,
        }
    }
}

impl KilimUygulama for OrnekUygulama {
    fn tercih(&self) -> &TemaTercihi {
        &self.tercih
    }

    fn tercih_mut(&mut self) -> &mut TemaTercihi {
        &mut self.tercih
    }

    fn kare_basi(&mut self, _ctx: &egui::Context) {
        self.kare_basladi = true;
    }

    fn ust_cubuk(&mut self, ui: &mut egui::Ui, denetim: &mut PencereDenetimi) {
        assert!(self.kare_basladi, "kare_basi üst çubuktan önce çağrılmalı");
        self.ust_cizildi = true;
        let r = ui.button("Sekme");
        denetim.etkilesimli_ekle(r.rect);
    }

    fn govde(&mut self, ui: &mut egui::Ui, _denetim: &mut PencereDenetimi) {
        // Bayrak her karede sıfırlanır; yoksa sıra yalnız ilk karede sınanır.
        self.kare_basladi = false;
        self.govde_cizildi = true;
        ui.label("Ortak pencere gövdesi");
    }

    fn kapatma_istegi(&mut self, _ctx: &egui::Context) -> KapatmaKarari {
        self.kapatma_karari
    }
}

#[test]
fn windows_kilim_pencere_dugmeleri_erisilebilir_ve_cizilir() {
    let ayar = PencereYapilandirma {
        dugme_stili: PencereDugmeStili::WindowsKilim,
        ..Default::default()
    };

    let mut harness = Harness::new_ui_state(
        |ui, cerceve: &mut KilimCerceve<OrnekUygulama>| {
            cerceve.kare(ui);
        },
        KilimCerceve::yeni(
            &eframe::CreationContext::_new_kittest(egui::Context::default()),
            OrnekUygulama::yeni(KapatmaKarari::TepsiyeGizle),
            ayar,
        ),
    );
    harness.run();
    assert!(harness.state().uygulama.ust_cizildi);
    assert!(harness.state().uygulama.govde_cizildi);

    let _ = harness.get_by_label("Simge durumuna küçült");
    let _ = harness.get_by_label("Büyüt");
    let _ = harness.get_by_label("Kapat");
}

#[test]
fn tasarim_paleti_acik_ve_koyu_temada_uretilir() {
    for (aydinlik, koyu_beklenen) in [(Aydinlik::Acik, false), (Aydinlik::Koyu, true)] {
        let ctx = egui::Context::default();
        let mut t = TemaTercihi::varsayilan(Varyant::CamGobegiAltin);
        t.aydinlik = aydinlik;
        kilim_tema::giydir(&ctx, &t);
        let p = TasarimPaleti::baglamdan(&ctx);
        assert_eq!(p.koyu_mu, koyu_beklenen);
        assert_ne!(p.zem, p.murekkep);
    }
}
