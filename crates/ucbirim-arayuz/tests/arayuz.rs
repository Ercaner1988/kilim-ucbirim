use egui_kittest::{Harness, kittest::Queryable};
use kilim_pencere::{KilimCerceve, PencereDugmeStili, PencereYapilandirma};
use ucbirim_arayuz::{
    UcbirimUygulamasi,
    pencereler::{YapistirmaKarari, yapistirma_onayi_ciz},
};
use ucbirim_cekirdek::yapistirma_analiz_et;

#[test]
fn ucbirim_arayuzu_ve_sekme_cubugu_baslar() {
    let ayar = PencereYapilandirma {
        dugme_stili: PencereDugmeStili::Boncuk,
        ..Default::default()
    };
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

    // Üretimdeki Boncuk pencere denetimleri ve sekme kapatma düğmesi erişilebilir olmalı
    let _ = harness.get_by_label("Pencereyi taşı");
    let _ = harness.get_by_label("Pencereyi büyüt");
    let _ = harness.get_by_label("Pencereyi gizle");
    let _ = harness.get_by_label("Sekmeyi kapat");
}

#[test]
fn ingilizce_baglamda_yapistirma_onayi_ingilizce_acilir() {
    let analiz = yapistirma_analiz_et("echo ilk\necho ikinci", true);
    let mut font_hazir = false;
    let mut harness = Harness::builder()
        .with_accessibility_check(false)
        .build_ui_state(
            move |ui, _s: &mut ()| {
                let ctx = ui.ctx().clone();
                if !font_hazir {
                    kilim_pencere::inter_yazilarini_kur(&ctx);
                    font_hazir = true;
                }
                ucbirim_ayar::ArayuzDili::En.baglama_kur(&ctx);
                let p = kilim_pencere::TasarimPaleti::baglamdan(&ctx);
                let _ = yapistirma_onayi_ciz(&ctx, &analiz, &p);
            },
            (),
        );
    harness.run();
    let _ = harness.get_by_label("Paste as Single Line");
    let _ = harness.get_by_label("Paste as Is");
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

/// Ayarlar penceresi açıldığında içerik görünmeli. Kapatma boncuğu satırı eskiden
/// pencerenin tüm yüksekliğini alıp içeriği sıfır yükseklikte bırakıyordu.
#[test]
fn ayarlar_penceresi_icerik_gosterir() {
    let mut acik = true;
    let mut ayar = ucbirim_ayar::Ayarlar::default();
    let mut tercih = kilim_tema::TemaTercihi::varsayilan(kilim_tema::Varyant::CamGobegiAltin);
    let profiller: Vec<ucbirim_cekirdek::KabukProfili> = Vec::new();
    let mut durum: Option<String> = None;
    let mut font_hazir = false;

    let mut harness = Harness::builder()
        .with_accessibility_check(false)
        .build_ui_state(
            move |ui, _s: &mut ()| {
                let ctx = ui.ctx().clone();
                if !font_hazir {
                    kilim_pencere::inter_yazilarini_kur(&ctx);
                    font_hazir = true;
                }
                let p = kilim_pencere::TasarimPaleti::baglamdan(&ctx);
                let _ = ucbirim_arayuz::pencereler::ayarlar_penceresi_ciz(
                    &ctx,
                    &mut acik,
                    &mut ayar,
                    &mut tercih,
                    &profiller,
                    &p,
                    &mut durum,
                );
            },
            (),
        );
    harness.run();

    let _ = harness.get_by_label("Kilim Görünümü");
    let _ = harness.get_by_label("Zemin rengi:");
    let _ = harness.get_by_label("Yerel komut köprüsünü aç (127.0.0.1)");
    let _ = harness.get_by_label("Seçilen metni kendiliğinden panoya al");
}
