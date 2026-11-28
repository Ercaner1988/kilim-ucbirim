use egui_kittest::{Harness, kittest::Queryable};
use kilim_pencere::{KilimCerceve, PencereYapilandirma};
use ucbirim_arayuz::{
    UcbirimUygulamasi,
    pencereler::{YapistirmaKarari, yapistirma_onayi_ciz},
};
use ucbirim_cekirdek::yapistirma_analiz_et;

#[test]
fn ucbirim_arayuzu_ve_sekme_cubugu_baslar() {
    let ayar = PencereYapilandirma::default();
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let app = UcbirimUygulamasi::yeni(&cc);
    let mut font_hazir = false;
    let mut harness = Harness::new_ui_state(
        move |ui, cerceve: &mut KilimCerceve<UcbirimUygulamasi>| {
            if !font_hazir {
                kilim_pencere::inter_yazilarini_kur(ui.ctx());
                font_hazir = true;
            }
            cerceve.kare(ui);
        },
        KilimCerceve::yeni(&cc, app, ayar),
    );
    harness.run();

    // Sağ üst pencere denetimleri erişilebilir olmalı
    let _ = harness.get_by_label("Simge durumuna küçült");
    let _ = harness.get_by_label("Büyüt");
    let _ = harness.get_by_label("Kapat");
}

#[test]
fn cok_satirli_yapistirma_onay_kutusu_uc_secenek_sunar() {
    let analiz = yapistirma_analiz_et("echo ilk\necho ikinci", true);
    assert!(analiz.onay_gerekli);

    let mut font_hazir = false;
    let mut harness = Harness::new_ui_state(
        move |ui, secim: &mut Option<YapistirmaKarari>| {
            let ctx = ui.ctx().clone();
            if !font_hazir {
                kilim_pencere::inter_yazilarini_kur(&ctx);
                font_hazir = true;
            }
            let p = kilim_pencere::TasarimPaleti::baglamdan(&ctx);
            if let Some(k) = yapistirma_onayi_ciz(&ctx, &analiz, &p) {
                *secim = Some(k);
            }
        },
        None,
    );
    harness.run();

    harness.get_by_label("Tek Satır Olarak Yapıştır").click();
    harness.run();
    assert!(matches!(
        harness.state(),
        Some(YapistirmaKarari::TekSatir(s)) if s == "echo ilk echo ikinci"
    ));
}
