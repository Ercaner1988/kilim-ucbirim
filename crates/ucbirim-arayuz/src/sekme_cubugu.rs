//! Üst sekme çubuğu (1. görsel düzeni + Kilim dokusu) ve `⌄` açılır kabuk/yönetim dizelgesi (2. görsel).

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, Rect, Role,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, ViewportId, WidgetInfo, pos2, vec2,
};
use kilim_pencere::{Agirlik, PencereDenetimi, TasarimPaleti, piksele_yuvarla, yazi_tipi};
use kilim_tema::{Boncuk, PencereDugmesi, boncuk_dugme, pencere_dugmesi};
use ucbirim_ayar::{ArayuzDili, Eylem, KisayolAyarlari, SekmeKenarlikRengi};
use ucbirim_cekirdek::{KabukProfili, KabukTuru};
use ucbirim_tuval::BolmeDugumu;

pub struct Sekme {
    pub id: u64,
    pub ozel_ad: Option<String>,
    /// Geri açılan Claude oturumu sürdürülene dek gösterilen son başlık.
    pub gecici_ad: Option<String>,
    pub kok: Option<BolmeDugumu>,
    pub odakli_bolme: u64,
    pub baslangic_kabugu: KabukProfili,
}

impl Sekme {
    pub fn gorunen_baslik(&self) -> String {
        if let Some(ozel) = &self.ozel_ad {
            let t = ozel.trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
        if let Some(ad) = &self.gecici_ad {
            return ad.clone();
        }
        if let Some(kok) = &self.kok
            && let Some(bolme) = kok.bul(self.odakli_bolme)
        {
            return bolme.baslik();
        }
        self.baslangic_kabugu.ad.clone()
    }

    pub fn etkin_kabuk_turu(&self) -> KabukTuru {
        self.kok
            .as_ref()
            .and_then(|k| k.bul(self.odakli_bolme))
            .map_or(self.baslangic_kabugu.tur, |b| b.kabuk_turu())
    }
}

#[derive(Clone, Debug)]
pub enum SekmeEylemi {
    Sec(usize),
    Kapat(usize),
    Tasi(usize, usize),
    YeniSekme,
    KabukAc(KabukProfili),
    YenidenAdlandirBaslat(usize),
    Cogalt(usize),
    SagdakileriKapat(usize),
    DigerleriniKapat(usize),
    /// Sekmeyi kapatmadan şeritten kaldırır.
    Gizle(usize),
    /// Gizli sekmeyi şeride alıp ona geçer.
    GizliyiGoster(usize),
    GizlileriGoster,
    /// Sekmeyi oturumu sürerken başka pencereye alır; `None`: yeni pencere.
    PencereyeAl(usize, Option<ViewportId>),
    AyarlarAc,
    BuyrukPaletiAc,
    HakkindaAc,
}

/// Sekme çubuğunu (`+`, `⌄`, sekmeler, sürükle-sırala, orta tık, sağ tık menüsü) çizer.
#[allow(
    clippy::too_many_arguments,
    reason = "egui çizicisi; uygulama durumunun ayrı parçaları ayrı ödünç alınıyor"
)]
pub fn sekme_cubugunu_ciz(
    ui: &mut Ui,
    sekmeler: &[Sekme],
    gizli_sekmeler: &[Sekme],
    etkin: usize,
    profiller: &[KabukProfili],
    kenarlik_rengi: SekmeKenarlikRengi,
    palet: &TasarimPaleti,
    denetim: &mut PencereDenetimi,
    suruklenen_idx: &mut Option<usize>,
    kisayollar: &KisayolAyarlari,
    morpheus_basliklar: bool,
    ortalar: &mut Vec<f32>,
    pencereler: &[(ViewportId, String)],
) -> Option<SekmeEylemi> {
    let mut eylem: Option<SekmeEylemi> = None;
    let dil = ArayuzDili::baglamdan(ui.ctx());
    let ppp = ui.ctx().pixels_per_point();
    let satir_h = ui.available_height().max(30.0);
    let aile = ucbirim_tuval::morpheus_ailesi();
    let morpheus = morpheus_basliklar && ui.fonts(|f| f.families().contains(&aile));

    // Sağdaki `+` ve `⌄` düğmeleri için yer ayır; sekmeler kalan alana sığdırılır.
    let eylem_genisligi = if gizli_sekmeler.is_empty() {
        74.0
    } else {
        102.0
    };
    let max_sekme_alani = (ui.available_width() - eylem_genisligi).max(120.0);
    let n = sekmeler.len().max(1) as f32;
    let sekme_genisligi = (max_sekme_alani / n).clamp(96.0, 224.0);

    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;

        let mut sekme_son_x = ui.cursor().left();
        let toplam_sekme_w = (sekme_genisligi * sekmeler.len() as f32
            + 2.0 * sekmeler.len() as f32)
            .min(max_sekme_alani);

        ui.allocate_ui_with_layout(
            vec2(toplam_sekme_w, satir_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("ucbirim-sekme-seridi")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let mut yeni_sira: Option<(usize, usize)> = None;
                            ortalar.clear();

                            for (idx, sekme) in sekmeler.iter().enumerate() {
                                let etkin_mi = idx == etkin;
                                // Tutulan sekmenin kendisi imleçte gezer; yeri şeritte soluk kalır.
                                let opaklik = ui.opacity();
                                if *suruklenen_idx == Some(idx) {
                                    ui.set_opacity(opaklik * 0.4);
                                }
                                let (cevap, kapat_tiklandi) = tek_sekme_ciz(
                                    ui,
                                    sekme,
                                    idx,
                                    etkin_mi,
                                    sekme_genisligi,
                                    satir_h - 4.0,
                                    kenarlik_rengi,
                                    palet,
                                    ppp,
                                    kisayollar,
                                    dil,
                                    morpheus.then_some(&aile),
                                );
                                ui.set_opacity(opaklik);
                                let cevap = if idx < 9 {
                                    cevap.on_hover_text(kisayollar.ipucu(
                                        dil.metin("Sekmeye geç", "Go to tab"),
                                        Eylem::SekmeyeGit(idx as u8 + 1),
                                    ))
                                } else {
                                    cevap.on_hover_text(format!(
                                        "{} ({} / {})",
                                        dil.metin("Sekmeye geç", "Go to tab"),
                                        kisayollar.etiket(Eylem::OncekiSekme),
                                        kisayollar.etiket(Eylem::SonrakiSekme)
                                    ))
                                };
                                denetim.etkilesimli_ekle(cevap.rect);
                                ortalar.push(cevap.rect.center().x);
                                sekme_son_x = sekme_son_x.max(cevap.rect.right());

                                if kapat_tiklandi || cevap.middle_clicked() {
                                    eylem = Some(SekmeEylemi::Kapat(idx));
                                } else if cevap.clicked() {
                                    eylem = Some(SekmeEylemi::Sec(idx));
                                }

                                if cevap.drag_started_by(egui::PointerButton::Primary) {
                                    *suruklenen_idx = Some(idx);
                                }
                                if let Some(kaynak) = *suruklenen_idx
                                    && kaynak != idx
                                    && cevap.hovered()
                                    && ui.input(|i| i.pointer.primary_down())
                                {
                                    yeni_sira = Some((kaynak, idx));
                                    *suruklenen_idx = Some(idx);
                                }

                                let sag_daki_var = idx + 1 < sekmeler.len();
                                let baska_var = sekmeler.len() > 1;
                                cevap.context_menu(|ui| {
                                    for (etiket, buyruk, secim) in [
                                        (
                                            dil.metin("Yeniden Adlandır", "Rename"),
                                            Eylem::YenidenAdlandir,
                                            SekmeEylemi::YenidenAdlandirBaslat(idx),
                                        ),
                                        (
                                            dil.metin("Çoğalt", "Duplicate"),
                                            Eylem::SekmeCogalt,
                                            SekmeEylemi::Cogalt(idx),
                                        ),
                                    ] {
                                        if ui.button(kisayollar.ipucu(etiket, buyruk)).clicked() {
                                            eylem = Some(secim);
                                            ui.close();
                                        }
                                    }
                                    ui.separator();
                                    for (etiket, buyruk, etkin, secim) in [
                                        (
                                            dil.metin(
                                                "Sağdakileri Kapat",
                                                "Close Tabs to the Right",
                                            ),
                                            Eylem::SagdakileriKapat,
                                            sag_daki_var,
                                            SekmeEylemi::SagdakileriKapat(idx),
                                        ),
                                        (
                                            dil.metin("Diğerlerini Kapat", "Close Other Tabs"),
                                            Eylem::DigerleriniKapat,
                                            baska_var,
                                            SekmeEylemi::DigerleriniKapat(idx),
                                        ),
                                    ] {
                                        if ui
                                            .add_enabled(
                                                etkin,
                                                egui::Button::new(kisayollar.ipucu(etiket, buyruk)),
                                            )
                                            .clicked()
                                        {
                                            eylem = Some(secim);
                                            ui.close();
                                        }
                                    }
                                    let gizle = egui::Button::new(dil.metin("Gizle", "Hide"));
                                    if ui
                                        .add_enabled(baska_var, gizle)
                                        .on_hover_text(dil.metin(
                                            "Çalışmayı sürdürür; tesbih boncuğundan geri alınır",
                                            "Keeps running; bring it back from the wooden bead",
                                        ))
                                        .clicked()
                                    {
                                        eylem = Some(SekmeEylemi::Gizle(idx));
                                        ui.close();
                                    }
                                    ui.separator();
                                    let yeni =
                                        dil.metin("Yeni Pencereye Taşı", "Move to New Window");
                                    let yeni = kisayollar.ipucu(yeni, Eylem::SekmeyiAyir);
                                    if ui.add_enabled(baska_var, egui::Button::new(yeni)).clicked()
                                    {
                                        eylem = Some(SekmeEylemi::PencereyeAl(idx, None));
                                        ui.close();
                                    }
                                    for (kimlik, ad) in pencereler {
                                        let tasi = dil.metin("Şu pencereye taşı", "Move to window");
                                        if ui.button(format!("{tasi}: {ad}")).clicked() {
                                            eylem =
                                                Some(SekmeEylemi::PencereyeAl(idx, Some(*kimlik)));
                                            ui.close();
                                        }
                                    }
                                });
                            }

                            if !ui.input(|i| i.pointer.primary_down()) {
                                *suruklenen_idx = None;
                            }
                            if let Some((a, b)) = yeni_sira {
                                eylem = Some(SekmeEylemi::Tasi(a, b));
                            }
                        });
                    });
            },
        );

        // İnce dikey ayırıcı
        let (_, ayirici_r) = ui.allocate_exact_size(vec2(8.0, 18.0), Sense::hover());
        let x = ayirici_r.rect.center().x;
        ui.painter().line_segment(
            [
                pos2(x, ayirici_r.rect.top() + 2.0),
                pos2(x, ayirici_r.rect.bottom() - 2.0),
            ],
            Stroke::new(1.0, palet.cizgi),
        );

        // `+` yeni sekme boncuğu (firuze: yeni/olumlu eylem).
        let arti_r = boncuk_dugme(ui, Boncuk::Firuze, "+", 24.0);
        let yeni_sekme = dil.metin("Yeni sekme", "New tab");
        arti_r.widget_info(|| WidgetInfo::labeled(Role::Button, true, yeni_sekme));
        let etiket = kisayollar.etiket(Eylem::YeniSekme);
        let ipucu = if etiket.is_empty() {
            yeni_sekme.into()
        } else {
            format!("{yeni_sekme} ({etiket})")
        };
        let arti_r = arti_r
            .on_hover_text(ipucu)
            .on_hover_cursor(CursorIcon::PointingHand);
        denetim.etkilesimli_ekle(arti_r.rect);
        if arti_r.clicked() {
            eylem = Some(SekmeEylemi::YeniSekme);
        }

        // `⌄` açılır kabuk ve içerik dizelgesi (2. görsel düzeni)
        let menu_r = kabuk_acilir_menusu(ui, profiller, palet, &mut eylem, kisayollar, dil);
        denetim.etkilesimli_ekle(menu_r.rect);

        if !gizli_sekmeler.is_empty() {
            let r = gizli_sekme_menusu(ui, gizli_sekmeler, palet, &mut eylem, kisayollar, dil);
            denetim.etkilesimli_ekle(r.rect);
        }
    });

    eylem
}

#[rustfmt::skip]
#[allow(
    clippy::too_many_arguments,
    reason = "egui çizicisi; uygulama durumunun ayrı parçaları ayrı ödünç alınıyor"
)]
fn tek_sekme_ciz(ui: &mut Ui, sekme: &Sekme, idx: usize, etkin: bool, genislik: f32, yukseklik: f32, kenarlik_rengi: SekmeKenarlikRengi, palet: &TasarimPaleti, ppp: f32, kisayollar: &KisayolAyarlari, dil: ArayuzDili, baslik_ailesi: Option<&egui::FontFamily>) -> (egui::Response, bool) {
    let (rect, cevap) = ui.allocate_exact_size(vec2(genislik, yukseklik), Sense::click_and_drag());
    let r = piksele_yuvarla(rect, ppp);
    let kapat_rect = Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), vec2(18.0, 18.0));
    let mut kapat_tiklandi = false;
    if ui.is_rect_visible(r) {
        let p = ui.painter();
        let ust_kose = CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 };
        let dolgu = if etkin {
            palet.yuzey
        } else if cevap.hovered() {
            palet.yuzey.gamma_multiply(0.55)
        } else {
            Color32::TRANSPARENT
        };
        p.rect_filled(r, ust_kose, dolgu);

        let kenarlik = sekme_kenarlik_rengi(kenarlik_rengi, palet);
        let kenarlik_opakligi = if etkin { 1.0 } else { 0.46 };
        let kenarlik_stroke = Stroke::new(
            if etkin { 1.6 } else { 1.0 },
            kenarlik.gamma_multiply(kenarlik_opakligi),
        );
        // Renkli dokuma bandı ve tekrarlanan baklavalar, bütün sekmelerde görünür bir Kilim
        // kenarlığı kurar; kapatma boncuğu ve metin bu dar üst bandın dışında kalır.
        let serit = Rect::from_min_max(r.min, pos2(r.right(), r.top() + 3.5));
        p.rect_filled(
            serit,
            ust_kose,
            kenarlik.gamma_multiply(kenarlik_opakligi),
        );
        p.rect_stroke(r, ust_kose, kenarlik_stroke, StrokeKind::Inside);
        let motif_stroke = Stroke::new(
            1.0,
            palet.yuzey.gamma_multiply(if etkin { 0.9 } else { 0.65 }),
        );
        let motif_y = r.top() + 1.75;
        let motif_sayisi = ((r.width() - 14.0) / 12.0).floor().max(1.0) as usize;
        for i in 0..=motif_sayisi {
            let x = r.left() + 7.0 + (r.width() - 14.0) * i as f32 / motif_sayisi as f32;
            let s = 2.0;
            let sol = pos2(x - s, motif_y);
            let ust = pos2(x, motif_y - s * 0.55);
            let sag = pos2(x + s, motif_y);
            let alt = pos2(x, motif_y + s * 0.55);
            p.line_segment([sol, ust], motif_stroke);
            p.line_segment([ust, sag], motif_stroke);
            p.line_segment([sag, alt], motif_stroke);
            p.line_segment([alt, sol], motif_stroke);
        }
        let metin_rengi = if etkin { palet.murekkep } else { palet.soluk };
        let rozet = sekme.etkin_kabuk_turu().rozet();
        let rozet_r = Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(22.0, 16.0));
        let rozet_dolgu = kabuk_rozet_rengi(sekme.etkin_kabuk_turu(), palet);
        p.rect_filled(rozet_r, CornerRadius::same(3), rozet_dolgu.gamma_multiply(0.22));
        p.rect_stroke(rozet_r, CornerRadius::same(3), Stroke::new(1.0, rozet_dolgu.gamma_multiply(0.6)), StrokeKind::Inside);
        p.text(rozet_r.center(), Align2::CENTER_CENTER, rozet, FontId::monospace(9.5), metin_rengi);
        let metin_x = rozet_r.right() + 6.0;
        let metin_max_w = (kapat_rect.left() - 4.0 - metin_x).max(16.0);
        let agirlik = if etkin { Agirlik::YariKalin } else { Agirlik::Normal };
        let font = baslik_ailesi.map_or_else(|| yazi_tipi(12.5, agirlik), |aile| FontId::new(14.0, aile.clone()));
        let galley = p.layout_no_wrap(sekme.gorunen_baslik(), font, metin_rengi);
        let kesik_alan = Rect::from_min_max(pos2(metin_x, r.top()), pos2(metin_x + metin_max_w, r.bottom()));
        p.with_clip_rect(kesik_alan).galley(pos2(metin_x, r.center().y - galley.size().y * 0.5), galley, metin_rengi);
        // Kilim teması kırmızı (akik) boncuk kapatma düğmesi; başlık çubuğundaki `Gizle` ile aynı desen.
        let kapat_cevap = ui
            .scope_builder(UiBuilder::new().id_salt(("kapat", sekme.id)).max_rect(kapat_rect), |ui| {
                pencere_dugmesi(ui, PencereDugmesi::Gizle, kapat_rect.width())
            })
            .inner;
        kapat_cevap.widget_info(|| {
            WidgetInfo::labeled(Role::Button, true, dil.metin("Sekmeyi kapat", "Close tab"))
        });
        kapat_tiklandi = kapat_cevap.on_hover_text(if etkin {
            kisayollar.ipucu(dil.metin("Etkin sekmeyi kapat", "Close active tab"), Eylem::SekmeKapat)
        } else {
            dil.metin(
                "Sekmeyi kapat (klavyeden önce sekmeye geç)",
                "Close tab (switch to it first via keyboard)",
            )
            .into()
        }).clicked();
    }
    let _ = idx;
    (cevap.on_hover_cursor(CursorIcon::Default), kapat_tiklandi)
}

/// Sürüklenirken imleci izleyen sekme; `sonuc` bırakılınca ne olacağını söyler.
pub(crate) fn tasinan_sekmeyi_ciz(
    ui: &Ui,
    baslik: &str,
    tur: KabukTuru,
    sonuc: &str,
    kenarlik: SekmeKenarlikRengi,
    palet: &TasarimPaleti,
) {
    let r = ui.ctx().content_rect();
    let p = ui.painter().with_clip_rect(r);
    let kenarlik = sekme_kenarlik_rengi(kenarlik, palet);
    p.rect_filled(r, 0, palet.yuzey);
    p.rect_filled(
        Rect::from_min_size(r.min, vec2(r.width(), 3.5)),
        0,
        kenarlik,
    );
    p.rect_stroke(r, 0, Stroke::new(1.6, kenarlik), StrokeKind::Inside);
    let y = r.top() + 20.0;
    let rozet = Rect::from_center_size(pos2(r.left() + 20.0, y), vec2(22.0, 16.0));
    let renk = kabuk_rozet_rengi(tur, palet);
    p.rect_filled(rozet, 3, renk.gamma_multiply(0.22));
    p.text(
        rozet.center(),
        Align2::CENTER_CENTER,
        tur.rozet(),
        FontId::monospace(9.5),
        palet.murekkep,
    );
    let yazi = p.with_clip_rect(r.shrink(6.0));
    for (yer, metin, punto, agirlik, renk) in [
        (
            pos2(rozet.right() + 6.0, y),
            baslik,
            12.5,
            Agirlik::YariKalin,
            palet.murekkep,
        ),
        (
            pos2(r.left() + 9.0, r.bottom() - 13.0),
            sonuc,
            11.5,
            Agirlik::Normal,
            palet.soluk,
        ),
    ] {
        yazi.text(
            yer,
            Align2::LEFT_CENTER,
            metin,
            yazi_tipi(punto, agirlik),
            renk,
        );
    }
}

fn sekme_kenarlik_rengi(secim: SekmeKenarlikRengi, palet: &TasarimPaleti) -> Color32 {
    match secim {
        // Firuze iki temada ayrı tonlanır: açık Semerkant kâğıdında koyu turkuaz, koyu
        // abanozda açık firuze. Tek ton kullanıldığında koyu temada karşıtlık sınıra
        // düşüyordu (`sinama::sekme_kenarligi_iki_temada_okunur`).
        SekmeKenarlikRengi::Firuze if palet.koyu_mu => Color32::from_rgb(0x5C, 0xC3, 0xC9),
        SekmeKenarlikRengi::Firuze => Color32::from_rgb(0x0E, 0x7C, 0x86),
        SekmeKenarlikRengi::Akik => palet.hata,
    }
}

/// Kısayolun, çizilen pencerenin dizelgesini açtıran geçici imi.
pub(crate) fn dizelge_istegi(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("kabuk-dizelgesi-ac", ctx.viewport_id()))
}

fn kabuk_acilir_menusu(
    ui: &mut Ui,
    profiller: &[KabukProfili],
    palet: &TasarimPaleti,
    eylem: &mut Option<SekmeEylemi>,
    kisayollar: &KisayolAyarlari,
    dil: ArayuzDili,
) -> egui::Response {
    // `⌄` dizelge boncuğu (kehribar: açılır menü/ikincil eylem).
    let dugme = boncuk_dugme(ui, Boncuk::Kehribar, "⌄", 24.0);
    dugme.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            dil.metin("Kabuk dizelgesi", "Shell panel"),
        )
    });

    let istek = dizelge_istegi(ui.ctx());
    let klavyeyle_ac = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<bool>(istek).unwrap_or(false));
    let popup = egui::Popup::menu(&dugme);
    let popup = if klavyeyle_ac {
        popup.open_memory(egui::SetOpenCommand::Bool(true))
    } else {
        popup
    };
    popup.show(|ui| {
        Frame::NONE
            .fill(palet.yuzey)
            .inner_margin(Margin::same(4))
            .show(ui, |ui| {
                ui.set_min_width(270.0);
                for (idx, profil) in profiller.iter().enumerate() {
                    let kisayol = if idx < 9 {
                        kisayollar.etiket(Eylem::KabukAc(idx as u8 + 1))
                    } else {
                        String::new()
                    };
                    let yanit = menu_satiri(
                        ui,
                        MenuIkon::Metin(profil.tur.rozet(), kabuk_rozet_rengi(profil.tur, palet)),
                        &profil.ad,
                        &kisayol,
                        profil.varsayilan_mi,
                        palet,
                    );
                    menu_sec(ui, yanit, eylem, SekmeEylemi::KabukAc(profil.clone()));
                }

                ui.separator();

                // Yönetim girdileri Kilim boncuğu taşır: ayarlar (telkari), buyruk
                // paleti (lapis), hakkında (sırma). Kapatma her yerde akik kalır.
                for (boncuk, baslik, buyruk, secim) in [
                    (
                        Boncuk::Telkari,
                        dil.metin("Ayarlar", "Settings"),
                        Eylem::Ayarlar,
                        SekmeEylemi::AyarlarAc,
                    ),
                    (
                        Boncuk::Lapis,
                        dil.metin("Buyruk Paleti", "Command Palette"),
                        Eylem::BuyrukPaleti,
                        SekmeEylemi::BuyrukPaletiAc,
                    ),
                    (
                        Boncuk::Sirma,
                        dil.metin("Hakkında", "About"),
                        Eylem::Hakkinda,
                        SekmeEylemi::HakkindaAc,
                    ),
                ] {
                    let yanit = menu_satiri(
                        ui,
                        MenuIkon::Boncuk(boncuk),
                        baslik,
                        &kisayollar.etiket(buyruk),
                        false,
                        palet,
                    );
                    menu_sec(ui, yanit, eylem, secim);
                }
            });
    });

    dugme
        .on_hover_text(kisayollar.ipucu(
            dil.metin("Kabuk ve yönetim dizelgesi", "Shell and management panel"),
            Eylem::KabukDizelgesi,
        ))
        .on_hover_cursor(CursorIcon::PointingHand)
}

/// Gizli sekmelerin sayısını taşıyan tesbih boncuğu; tıklanınca listesi açılır.
fn gizli_sekme_menusu(
    ui: &mut Ui,
    gizli_sekmeler: &[Sekme],
    palet: &TasarimPaleti,
    eylem: &mut Option<SekmeEylemi>,
    kisayollar: &KisayolAyarlari,
    dil: ArayuzDili,
) -> egui::Response {
    let sayi = gizli_sekmeler.len().to_string();
    let dugme = boncuk_dugme(ui, Boncuk::Tesbih, &sayi, 24.0);
    let etiket = dil.metin("Gizli sekmeler", "Hidden tabs");
    dugme.widget_info(|| WidgetInfo::labeled(Role::Button, true, etiket));
    egui::Popup::menu(&dugme).show(|ui| {
        Frame::NONE
            .fill(palet.yuzey)
            .inner_margin(Margin::same(4))
            .show(ui, |ui| {
                ui.set_min_width(270.0);
                for (idx, sekme) in gizli_sekmeler.iter().enumerate() {
                    let tur = sekme.etkin_kabuk_turu();
                    let ikon = MenuIkon::Metin(tur.rozet(), kabuk_rozet_rengi(tur, palet));
                    let yanit = menu_satiri(ui, ikon, &sekme.gorunen_baslik(), "", false, palet);
                    menu_sec(ui, yanit, eylem, SekmeEylemi::GizliyiGoster(idx));
                }
                ui.separator();
                let yanit = menu_satiri(
                    ui,
                    MenuIkon::Boncuk(Boncuk::Tesbih),
                    dil.metin("Tümünü Göster", "Show All"),
                    &kisayollar.etiket(Eylem::GizliSekmeleriGoster),
                    false,
                    palet,
                );
                menu_sec(ui, yanit, eylem, SekmeEylemi::GizlileriGoster);
            });
    });
    dugme
        .on_hover_text(kisayollar.ipucu(etiket, Eylem::GizliSekmeleriGoster))
        .on_hover_cursor(CursorIcon::PointingHand)
}

/// Menü satırı seçildiğinde eylemi kaydeder ve açılır menüyü kapatır.
fn menu_sec(ui: &Ui, yanit: egui::Response, eylem: &mut Option<SekmeEylemi>, secim: SekmeEylemi) {
    if yanit.clicked() {
        *eylem = Some(secim);
        ui.close();
    }
}

/// Menü satırı ikonu: ya metin rozeti (kabuk türleri) ya da Kilim boncuğu
/// (yönetim girdileri). Boncuk anlam taşır: benzer işlev benzer boncuk alır.
enum MenuIkon<'a> {
    Metin(&'a str, Color32),
    Boncuk(Boncuk),
}

fn menu_satiri(
    ui: &mut Ui,
    ikon: MenuIkon<'_>,
    baslik: &str,
    kisayol: &str,
    kalin: bool,
    palet: &TasarimPaleti,
) -> egui::Response {
    let boyut = vec2(ui.available_width().max(240.0), 26.0);
    let (rect, cevap) = ui.allocate_exact_size(boyut, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if cevap.hovered() {
            p.rect_filled(rect, CornerRadius::same(4), palet.uzerinde_yikama);
        }
        match ikon {
            MenuIkon::Metin(metin, renk) => {
                p.text(
                    pos2(rect.left() + 14.0, rect.center().y),
                    Align2::CENTER_CENTER,
                    metin,
                    FontId::monospace(10.5),
                    renk,
                );
            }
            MenuIkon::Boncuk(boncuk) => {
                // Doku doğrudan boyanır: `ui.put`/`boncuk_dugme` kullanılsaydı ayrı bir
                // widget açılır ve satırın tıklamasını yutardı.
                let cap = 18.0;
                let ikon_rect = Rect::from_center_size(
                    pos2(rect.left() + 16.0, rect.center().y),
                    vec2(cap, cap),
                );
                let doku = kilim_tema::dokular(ui.ctx()).boncuk(boncuk).id();
                p.image(
                    doku,
                    ikon_rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        let agirlik = if kalin {
            Agirlik::YariKalin
        } else {
            Agirlik::Normal
        };
        p.text(
            pos2(rect.left() + 30.0, rect.center().y),
            Align2::LEFT_CENTER,
            baslik,
            yazi_tipi(13.0, agirlik),
            palet.murekkep,
        );
        if !kisayol.is_empty() {
            p.text(
                pos2(rect.right() - 8.0, rect.center().y),
                Align2::RIGHT_CENTER,
                kisayol,
                yazi_tipi(11.5, Agirlik::Normal),
                palet.soluk,
            );
        }
    }
    let cevap = if kisayol.is_empty() {
        cevap
    } else {
        cevap.on_hover_text(kisayol)
    };
    cevap.on_hover_cursor(CursorIcon::PointingHand)
}

fn kabuk_rozet_rengi(tur: KabukTuru, palet: &TasarimPaleti) -> Color32 {
    match tur {
        KabukTuru::PowerShell | KabukTuru::Pwsh | KabukTuru::VsDevPs => palet.vurgu,
        KabukTuru::Cmd | KabukTuru::VsDevCmd => palet.murekkep,
        KabukTuru::GitBash => palet.hata,
        KabukTuru::Wsl => palet.uyari,
        KabukTuru::Ozel => palet.basari,
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use kilim_tema::{Aydinlik, TemaTercihi, Varyant};

    fn palet(koyu_mu: bool) -> TasarimPaleti {
        let ctx = egui::Context::default();
        let mut tercih = TemaTercihi::varsayilan(Varyant::CamGobegiAltin);
        tercih.aydinlik = if koyu_mu {
            Aydinlik::Koyu
        } else {
            Aydinlik::Acik
        };
        kilim_tema::giydir(&ctx, &tercih);
        TasarimPaleti::baglamdan(&ctx)
    }

    fn parlaklik(renk: Color32) -> f32 {
        let [r, g, b, _] = renk.to_srgba_unmultiplied();
        let kanal = |k: u8| {
            let x = f32::from(k) / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * kanal(r) + 0.7152 * kanal(g) + 0.0722 * kanal(b)
    }

    fn karsitlik(a: Color32, b: Color32) -> f32 {
        let (a, b) = (parlaklik(a), parlaklik(b));
        let (buyuk, kucuk) = if a > b { (a, b) } else { (b, a) };
        (buyuk + 0.05) / (kucuk + 0.05)
    }

    #[test]
    fn sekme_kenarligi_firuze_ve_akik_secimine_gore_degisir() {
        for koyu_mu in [false, true] {
            let p = palet(koyu_mu);
            assert_ne!(
                sekme_kenarlik_rengi(SekmeKenarlikRengi::Firuze, &p),
                sekme_kenarlik_rengi(SekmeKenarlikRengi::Akik, &p)
            );
        }
        assert_eq!(
            sekme_kenarlik_rengi(SekmeKenarlikRengi::Firuze, &palet(false)),
            Color32::from_rgb(0x0E, 0x7C, 0x86)
        );
    }

    /// 3.5 px dokuma bandı metin değil, ama seçilebilir bir kenarlık göstergesi:
    /// WCAG metin-dışı ölçütü olan 3:1 iki temada da tutmalı.
    #[test]
    fn sekme_kenarligi_iki_temada_okunur() {
        for koyu_mu in [false, true] {
            let p = palet(koyu_mu);
            for secim in [SekmeKenarlikRengi::Firuze, SekmeKenarlikRengi::Akik] {
                let renk = sekme_kenarlik_rengi(secim, &p);
                let olcum = karsitlik(renk, p.yuzey);
                assert!(
                    olcum >= 3.0,
                    "{secim:?} koyu_mu={koyu_mu}: yüzeye karşı karşıtlık {olcum:.2} < 3.0"
                );
            }
        }
    }
}
