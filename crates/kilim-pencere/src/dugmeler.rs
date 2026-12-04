//! Windows 11 ölçünlerine (`46xH` pt, 10 pt piksel-hizalı simge) ve Kilim temasına uyumlu
//! pencere denetim düğmeleri ile Nazar boncuk düğmesi uyarlaması.

use crate::ayar::PencereDugmeStili;
use crate::tasarim::{TasarimPaleti, piksele_yuvarla};
use egui::{
    Color32, CursorIcon, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2,
    vec2,
};
use kilim_tema::{PencereDugmesi as BoncukDugme, pencere_dugmesi};

/// Windows 11 başlık düğmesinin standart mantıksal genişliği (`rune` `Titlebar::CAPTION_BUTTON_WIDTH`).
pub const DUGME_GENISLIK: f32 = 46.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PencereTusu {
    Kucult,
    Buyut,
    Kapat,
}

fn baslik_dili_id() -> egui::Id {
    egui::Id::unique("kilim-pencere-ingilizce")
}

/// Uygulamanın ortak başlık düğmelerinde İngilizce etiket kullanmasını sağlar.
pub fn baslik_dili_ingilizce(ctx: &egui::Context, ingilizce: bool) {
    ctx.data_mut(|d| d.insert_temp(baslik_dili_id(), ingilizce));
}

fn ingilizce_mi(ui: &Ui) -> bool {
    ui.ctx()
        .data(|d| d.get_temp(baslik_dili_id()))
        .unwrap_or(false)
}

impl PencereTusu {
    fn ingilizce_etiket(self, buyutulmus: bool) -> &'static str {
        match self {
            Self::Kucult => "Minimize",
            Self::Buyut if buyutulmus => "Restore",
            Self::Buyut => "Maximize",
            Self::Kapat => "Close",
        }
    }

    pub fn etiket(self, buyutulmus: bool) -> &'static str {
        match self {
            Self::Kucult => "Simge durumuna küçült",
            Self::Buyut if buyutulmus => "Önceki boyuta dön",
            Self::Buyut => "Büyüt",
            Self::Kapat => "Kapat",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BaslikTusuDurumu {
    #[default]
    Bosta,
    Uzerinde(PencereTusu),
    Basili {
        tus: PencereTusu,
        uzerinde: bool,
    },
}

/// Sağ üst pencere düğmelerinin çizim çıktısı (Win32 `HTMINBUTTON` / `HTMAXBUTTON` / `HTCLOSE`
/// için kesin dikdörtgenler ve AccessKit/egui fallback tıklama eylemi).
#[derive(Clone, Copy, Debug, Default)]
pub struct DugmeBolgeleri {
    pub kucult: Option<Rect>,
    pub buyut: Option<Rect>,
    pub kapat: Option<Rect>,
    pub tiklanan: Option<PencereTusu>,
    /// Boncuk küçült tuşu sürüklenmeye başladı (pencere taşınacak).
    pub surukle: bool,
}

/// Seçilen stile göre sağ üst köşe pencere denetimlerini çizer.
pub fn pencere_denetimlerini_ciz(
    ui: &mut Ui,
    p: &TasarimPaleti,
    stili: PencereDugmeStili,
    yukseklik: f32,
    buyutulmus: bool,
    nc_durum: BaslikTusuDurumu,
) -> DugmeBolgeleri {
    match stili {
        PencereDugmeStili::WindowsKilim => {
            windows_kilim_dugmeleri(ui, p, yukseklik, buyutulmus, nc_durum)
        }
        PencereDugmeStili::Boncuk => boncuk_dugmeleri(ui, yukseklik, buyutulmus),
    }
}

fn windows_kilim_dugmeleri(
    ui: &mut Ui,
    p: &TasarimPaleti,
    yukseklik: f32,
    buyutulmus: bool,
    nc_durum: BaslikTusuDurumu,
) -> DugmeBolgeleri {
    let mut bolgeler = DugmeBolgeleri::default();
    let ppp = ui.ctx().pixels_per_point();
    let snap = |pt: f32| (pt * ppp).round().max(1.0) / ppp;
    let boyut = vec2(snap(DUGME_GENISLIK), snap(yukseklik));

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for tus in [PencereTusu::Kucult, PencereTusu::Buyut, PencereTusu::Kapat] {
            let r = tek_windows_dugmesi(ui, p, tus, boyut, buyutulmus, nc_durum);
            match tus {
                PencereTusu::Kucult => bolgeler.kucult = Some(r.rect),
                PencereTusu::Buyut => bolgeler.buyut = Some(r.rect),
                PencereTusu::Kapat => bolgeler.kapat = Some(r.rect),
            }
            if r.clicked() {
                bolgeler.tiklanan = Some(tus);
            }
        }
    });
    bolgeler
}

fn tek_windows_dugmesi(
    ui: &mut Ui,
    p: &TasarimPaleti,
    tus: PencereTusu,
    boyut: egui::Vec2,
    buyutulmus: bool,
    nc_durum: BaslikTusuDurumu,
) -> Response {
    let (rect, cevap) = ui.allocate_exact_size(boyut, Sense::click());
    let etiket = if ingilizce_mi(ui) {
        tus.ingilizce_etiket(buyutulmus)
    } else {
        tus.etiket(buyutulmus)
    };
    cevap.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), etiket));

    if ui.is_rect_visible(rect) {
        let ppp = ui.ctx().pixels_per_point();
        let r = piksele_yuvarla(rect, ppp);

        let (nc_hover, nc_basili) = match nc_durum {
            BaslikTusuDurumu::Uzerinde(t) if t == tus => (true, false),
            BaslikTusuDurumu::Basili { tus: t, uzerinde } if t == tus => (uzerinde, true),
            _ => (false, false),
        };
        let uzerinde = nc_hover || cevap.hovered();
        let basili = (nc_basili && nc_hover) || cevap.is_pointer_button_down_on();

        let (dolgu, simge_renk) = match tus {
            PencereTusu::Kapat if basili => (p.hata.gamma_multiply(0.85), Color32::WHITE),
            PencereTusu::Kapat if uzerinde => (p.hata, Color32::WHITE),
            _ if basili => (p.basili_yikama, p.murekkep),
            _ if uzerinde => (p.uzerinde_yikama, p.murekkep),
            _ => (Color32::TRANSPARENT, p.murekkep),
        };

        let painter = ui.painter();
        if dolgu != Color32::TRANSPARENT {
            painter.rect_filled(r, 0.0, dolgu);
        }
        simge_ciz(painter, r, tus, buyutulmus, simge_renk, ppp);
    }

    cevap
        .on_hover_text(etiket)
        .on_hover_cursor(CursorIcon::Default)
}

/// 10 pt simgeleri 1 cihaz pikseli çizgi kalınlığıyla fiziksel piksele hizalı çizer
/// (`rune` `titlebar/caption.rs` ölçüsü).
fn simge_ciz(
    painter: &egui::Painter,
    r: Rect,
    tus: PencereTusu,
    buyutulmus: bool,
    renk: Color32,
    ppp: f32,
) {
    let c = r.center();
    let birim = (1.0_f32 / ppp).max(0.5);
    let kalinlik = (1.0_f32 * ppp).round().max(1.0) / ppp;
    let yarim = ((5.0_f32 * ppp).round() / ppp).max(4.0);
    let snap = |v: f32| (v * ppp).round() / ppp;
    let stroke = Stroke::new(kalinlik, renk);

    match tus {
        PencereTusu::Kucult => {
            let y = snap(c.y);
            painter.line_segment(
                [pos2(snap(c.x - yarim), y), pos2(snap(c.x + yarim), y)],
                stroke,
            );
        }
        PencereTusu::Buyut if buyutulmus => {
            let kay = (2.0_f32 * ppp).round().max(1.0) / ppp;
            let on = Rect::from_min_max(
                pos2(snap(c.x - yarim), snap(c.y - yarim + kay)),
                pos2(snap(c.x + yarim - kay), snap(c.y + yarim)),
            );
            let arka = on.translate(vec2(kay, -kay));
            // Arka karenin yalnız ön kare tarafından örtülmeyen üst ve sağ kenarları.
            painter.line_segment(
                [
                    pos2(arka.left(), arka.top() + kay),
                    pos2(arka.left(), arka.top()),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(arka.left(), arka.top()),
                    pos2(arka.right(), arka.top()),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(arka.right(), arka.top()),
                    pos2(arka.right(), arka.bottom()),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(arka.right(), arka.bottom()),
                    pos2(on.right(), arka.bottom()),
                ],
                stroke,
            );
            painter.rect_stroke(on, 1.0, stroke, StrokeKind::Middle);
        }
        PencereTusu::Buyut => {
            let kare = Rect::from_min_max(
                pos2(snap(c.x - yarim), snap(c.y - yarim)),
                pos2(snap(c.x + yarim), snap(c.y + yarim)),
            );
            painter.rect_stroke(kare, 1.5, stroke, StrokeKind::Middle);
        }
        PencereTusu::Kapat => {
            let (x0, y0) = (snap(c.x - yarim), snap(c.y - yarim));
            let (x1, y1) = (snap(c.x + yarim), snap(c.y + yarim));
            let _ = birim;
            painter.line_segment([pos2(x0, y0), pos2(x1, y1)], stroke);
            painter.line_segment([pos2(x1, y0), pos2(x0, y1)], stroke);
        }
    }
}

fn boncuk_dugmeleri(ui: &mut Ui, yukseklik: f32, buyutulmus: bool) -> DugmeBolgeleri {
    let mut bolgeler = DugmeBolgeleri::default();
    let cap = (yukseklik - 6.0).clamp(18.0, 26.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let ui_rtl = ui.layout().prefer_right_to_left();
        let buyut_tur = if buyutulmus {
            BoncukDugme::GeriAl
        } else {
            BoncukDugme::Buyut
        };
        // Görünen sıra her düzende soldan sağa mavi · turuncu · kırmızı. Sağa yaslı (RTL)
        // kapta ilk çizilen en sağa düştüğü için çizim sırası düzene göre çevrilir.
        let mut ciz = |tur: BoncukDugme| pencere_dugmesi(ui, tur, cap);
        let (kucult_r, buyut_r, kapat_r) = if ui_rtl {
            let kapat = ciz(BoncukDugme::Gizle);
            let buyut = ciz(buyut_tur);
            (ciz(BoncukDugme::Tasi), buyut, kapat)
        } else {
            let kucult = ciz(BoncukDugme::Tasi);
            let buyut = ciz(buyut_tur);
            (kucult, buyut, ciz(BoncukDugme::Gizle))
        };
        // Mavi (firuze) boncuk: tıklama Windows küçültmesi, sürükleme pencereyi taşır.
        // Görev çubuğu düğmesi olmayan uygulama (Nazar) kendi simgesinden geri getirir.
        let ingilizce = ingilizce_mi(ui);
        let kucult_r = kucult_r.on_hover_text(if ingilizce {
            "Minimize; drag to move the window"
        } else {
            "Simge durumuna küçült; sürükleyerek taşı"
        });
        if ingilizce {
            for (r, etiket) in [
                (&kucult_r, "Move window"),
                (&buyut_r, PencereTusu::Buyut.ingilizce_etiket(buyutulmus)),
                (&kapat_r, "Hide window"),
            ] {
                r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), etiket));
            }
        }

        if kucult_r.drag_started() {
            bolgeler.surukle = true;
        }
        if kucult_r.clicked() {
            bolgeler.tiklanan = Some(PencereTusu::Kucult);
        }
        if buyut_r.clicked() {
            bolgeler.tiklanan = Some(PencereTusu::Buyut);
        }
        if kapat_r.clicked() {
            bolgeler.tiklanan = Some(PencereTusu::Kapat);
        }
        bolgeler.kucult = Some(kucult_r.rect);
        bolgeler.buyut = Some(buyut_r.rect);
        bolgeler.kapat = Some(kapat_r.rect);
    });
    bolgeler
}
