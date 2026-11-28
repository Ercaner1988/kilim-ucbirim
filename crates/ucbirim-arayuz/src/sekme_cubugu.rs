//! Üst sekme çubuğu (1. görsel düzeni + Kilim dokusu) ve `⌄` açılır kabuk/yönetim dizelgesi (2. görsel).

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin,
    PopupCloseBehavior, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use kilim_pencere::{Agirlik, PencereDenetimi, TasarimPaleti, piksele_yuvarla, yazi_tipi};
use ucbirim_cekirdek::{KabukProfili, KabukTuru};
use ucbirim_tuval::BolmeDugumu;

pub struct Sekme {
    pub id: u64,
    pub ozel_ad: Option<String>,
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
    AyarlarAc,
    BuyrukPaletiAc,
    HakkindaAc,
}

/// Sekme çubuğunu (`+`, `⌄`, sekmeler, sürükle-sırala, orta tık, sağ tık menüsü) çizer.
pub fn sekme_cubugunu_ciz(
    ui: &mut Ui,
    sekmeler: &[Sekme],
    etkin: usize,
    profiller: &[KabukProfili],
    palet: &TasarimPaleti,
    denetim: &mut PencereDenetimi,
    suruklenen_idx: &mut Option<usize>,
) -> Option<SekmeEylemi> {
    let mut eylem: Option<SekmeEylemi> = None;
    let ppp = ui.ctx().pixels_per_point();
    let satir_h = ui.available_height().max(30.0);

    // Sağdaki `+` ve `⌄` düğmeleri için yer ayır; sekmeler kalan alana sığdırılır.
    let eylem_genisligi = 74.0;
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

                            for (idx, sekme) in sekmeler.iter().enumerate() {
                                let etkin_mi = idx == etkin;
                                let (cevap, kapat_tiklandi) = tek_sekme_ciz(
                                    ui,
                                    sekme,
                                    idx,
                                    etkin_mi,
                                    sekme_genisligi,
                                    satir_h - 4.0,
                                    palet,
                                    ppp,
                                );
                                denetim.etkilesimli_ekle(cevap.rect);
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
                                    for (etiket, secim) in [
                                        (
                                            "Yeniden Adlandır",
                                            SekmeEylemi::YenidenAdlandirBaslat(idx),
                                        ),
                                        ("Çoğalt", SekmeEylemi::Cogalt(idx)),
                                    ] {
                                        if ui.button(etiket).clicked() {
                                            eylem = Some(secim);
                                            ui.close();
                                        }
                                    }
                                    ui.separator();
                                    for (etiket, etkin, secim) in [
                                        (
                                            "Sağdakileri Kapat",
                                            sag_daki_var,
                                            SekmeEylemi::SagdakileriKapat(idx),
                                        ),
                                        (
                                            "Diğerlerini Kapat",
                                            baska_var,
                                            SekmeEylemi::DigerleriniKapat(idx),
                                        ),
                                    ] {
                                        if ui
                                            .add_enabled(etkin, egui::Button::new(etiket))
                                            .clicked()
                                        {
                                            eylem = Some(secim);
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

        // `+` yeni sekme düğmesi
        let arti_r = baslik_ikon_dugmesi(ui, "+", "Yeni sekme (Ctrl+Shift+T)", palet);
        denetim.etkilesimli_ekle(arti_r.rect);
        if arti_r.clicked() {
            eylem = Some(SekmeEylemi::YeniSekme);
        }

        // `⌄` açılır kabuk ve içerik dizelgesi (2. görsel düzeni)
        let menu_r = kabuk_acilir_menusu(ui, profiller, palet, &mut eylem);
        denetim.etkilesimli_ekle(menu_r.rect);
    });

    eylem
}

#[rustfmt::skip]
#[allow(clippy::too_many_arguments)]
fn tek_sekme_ciz(ui: &mut Ui, sekme: &Sekme, idx: usize, etkin: bool, genislik: f32, yukseklik: f32, palet: &TasarimPaleti, ppp: f32) -> (egui::Response, bool) {
    let (rect, cevap) = ui.allocate_exact_size(vec2(genislik, yukseklik), Sense::click_and_drag());
    let r = piksele_yuvarla(rect, ppp);
    let kapat_rect = Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), vec2(18.0, 18.0));
    let kapat_cevap = ui.interact(kapat_rect, ui.make_persistent_id(("kapat", sekme.id)), Sense::click());
    if ui.is_rect_visible(r) {
        let p = ui.painter();
        let ust_kose = CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 };
        if etkin {
            p.rect_filled(r, ust_kose, palet.yuzey);
            p.rect_stroke(r, ust_kose, Stroke::new(1.0, palet.cizgi), StrokeKind::Inside);
            let serit = Rect::from_min_max(r.min, pos2(r.right(), r.top() + 2.5));
            p.rect_filled(serit, ust_kose, palet.vurgu);
        } else {
            let dolgu = if cevap.hovered() { palet.yuzey.gamma_multiply(0.55) } else { Color32::TRANSPARENT };
            p.rect_filled(r, ust_kose, dolgu);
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
        let galley = p.layout_no_wrap(sekme.gorunen_baslik(), yazi_tipi(12.5, agirlik), metin_rengi);
        let kesik_alan = Rect::from_min_max(pos2(metin_x, r.top()), pos2(metin_x + metin_max_w, r.bottom()));
        p.with_clip_rect(kesik_alan).galley(pos2(metin_x, r.center().y - galley.size().y * 0.5), galley, metin_rengi);
        if kapat_cevap.hovered() { p.rect_filled(kapat_rect, CornerRadius::same(4), palet.uzerinde_yikama); }
        let x_renk = match (kapat_cevap.hovered(), etkin) {
            (true, _) => palet.hata,
            (_, true) => palet.murekkep,
            _ => palet.soluk,
        };
        p.text(kapat_rect.center(), Align2::CENTER_CENTER, "×", FontId::proportional(13.0), x_renk);
    }
    let _ = idx;
    (cevap.on_hover_cursor(CursorIcon::Default), kapat_cevap.clicked())
}

fn baslik_ikon_dugmesi(
    ui: &mut Ui,
    simge: &str,
    ipucu: &str,
    palet: &TasarimPaleti,
) -> egui::Response {
    let (rect, cevap) = ui.allocate_exact_size(vec2(28.0, 26.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if cevap.hovered() {
            p.rect_filled(rect, CornerRadius::same(4), palet.uzerinde_yikama);
        }
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            simge,
            FontId::proportional(13.5),
            palet.murekkep,
        );
    }
    cevap
        .on_hover_text(ipucu)
        .on_hover_cursor(CursorIcon::PointingHand)
}

fn kabuk_acilir_menusu(
    ui: &mut Ui,
    profiller: &[KabukProfili],
    palet: &TasarimPaleti,
    eylem: &mut Option<SekmeEylemi>,
) -> egui::Response {
    let dugme = egui::Button::new(RichText::new("⌄").size(13.0).color(palet.murekkep))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(4))
        .min_size(vec2(26.0, 26.0));

    let ayar =
        egui::containers::menu::MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClick);

    let yanit = egui::containers::menu::MenuButton::from_button(dugme)
        .config(ayar)
        .ui(ui, |ui| {
            Frame::NONE
                .fill(palet.yuzey)
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    ui.set_min_width(270.0);
                    for (idx, profil) in profiller.iter().enumerate() {
                        let kisayol = if idx < 9 {
                            format!("Ctrl+Shift+{}", idx + 1)
                        } else {
                            String::new()
                        };
                        let yanit = menu_satiri(
                            ui,
                            profil.tur.rozet(),
                            kabuk_rozet_rengi(profil.tur, palet),
                            &profil.ad,
                            &kisayol,
                            profil.varsayilan_mi,
                            palet,
                        );
                        menu_sec(ui, yanit, eylem, SekmeEylemi::KabukAc(profil.clone()));
                    }

                    ui.separator();

                    for (ikon, baslik, kisayol, secim) in [
                        ("⚙", "Ayarlar", "Ctrl+,", SekmeEylemi::AyarlarAc),
                        (
                            "⚡",
                            "Buyruk Paleti",
                            "Ctrl+Shift+P",
                            SekmeEylemi::BuyrukPaletiAc,
                        ),
                        ("?", "Hakkında", "", SekmeEylemi::HakkindaAc),
                    ] {
                        let yanit =
                            menu_satiri(ui, ikon, palet.soluk, baslik, kisayol, false, palet);
                        menu_sec(ui, yanit, eylem, secim);
                    }
                });
        });

    yanit
        .0
        .on_hover_text("Kabuk seç veya yönetim dizelgesini aç")
}

/// Menü satırı seçildiğinde eylemi kaydeder ve açılır menüyü kapatır.
fn menu_sec(ui: &Ui, yanit: egui::Response, eylem: &mut Option<SekmeEylemi>, secim: SekmeEylemi) {
    if yanit.clicked() {
        *eylem = Some(secim);
        ui.close();
    }
}

fn menu_satiri(
    ui: &mut Ui,
    ikon: &str,
    ikon_renk: Color32,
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
        p.text(
            pos2(rect.left() + 14.0, rect.center().y),
            Align2::CENTER_CENTER,
            ikon,
            FontId::monospace(10.5),
            ikon_renk,
        );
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
