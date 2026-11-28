//! İbnünnedim `DESIGN.md` ve `rune-kit` uyumlu tasarım tokenları, gömülü Inter yazı tipleri
//! ve batık kâğıt (`sunken`) yüzey yardımcıları.

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Rect,
    RichText, Stroke, StrokeKind, Ui,
};
use kilim_tema::{KOYU_KAGIT, Kilim};
use std::sync::Arc;

// 4 px ızgara boşluk sabitleri (İbnünnedim DESIGN.md)
pub const GAP_XS: f32 = 4.0;
pub const GAP_SM: f32 = 8.0;
pub const GAP_MD: f32 = 12.0;
pub const GAP_LG: f32 = 16.0;
pub const INSET_SM: f32 = 8.0;
pub const INSET_MD: f32 = 16.0;
pub const INSET_LG: f32 = 24.0;

pub const RADIUS_CONTROL: u8 = 4;
pub const RADIUS_CARD: u8 = 8;
pub const RADIUS_FULL: u8 = 255;
pub const BORDER_WIDTH: f32 = 1.0;

pub const SIZE_CAPTION: f32 = 12.0;
pub const SIZE_BODY: f32 = 14.0;
pub const SIZE_SUBTITLE: f32 = 17.0;
pub const SIZE_TITLE: f32 = 20.0;
pub const SIZE_DISPLAY: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agirlik {
    Normal,
    Orta,
    YariKalin,
}

impl Agirlik {
    fn aile_adi(self) -> &'static str {
        match self {
            Agirlik::Normal => "Inter-Regular",
            Agirlik::Orta => "Inter-Medium",
            Agirlik::YariKalin => "Inter-SemiBold",
        }
    }
}

pub fn yazi_tipi(boyut: f32, agirlik: Agirlik) -> FontId {
    FontId::new(boyut, FontFamily::Name(agirlik.aile_adi().into()))
}

pub fn zengin_metin(
    metin: impl Into<String>,
    boyut: f32,
    agirlik: Agirlik,
    renk: Color32,
) -> RichText {
    RichText::new(metin.into())
        .font(yazi_tipi(boyut, agirlik))
        .color(renk)
}

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

/// Gömülü Inter yazı tiplerini egui bağlamına kurar (varsa mevcut monospace zinciri korunur).
pub fn inter_yazilarini_ekle(fonts: &mut FontDefinitions) {
    fonts.font_data.insert(
        "Inter-Regular".into(),
        Arc::new(FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "Inter-Medium".into(),
        Arc::new(FontData::from_static(INTER_MEDIUM)),
    );
    fonts.font_data.insert(
        "Inter-SemiBold".into(),
        Arc::new(FontData::from_static(INTER_SEMIBOLD)),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter-Regular".to_string());
    fonts.families.insert(
        FontFamily::Name("Inter-Regular".into()),
        vec!["Inter-Regular".to_string()],
    );
    fonts.families.insert(
        FontFamily::Name("Inter-Medium".into()),
        vec!["Inter-Medium".to_string()],
    );
    fonts.families.insert(
        FontFamily::Name("Inter-SemiBold".into()),
        vec!["Inter-SemiBold".to_string()],
    );
}

/// Bağlama yalnız Inter yazı tiplerini kurar.
pub fn inter_yazilarini_kur(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    inter_yazilarini_ekle(&mut fonts);
    ctx.set_fonts(fonts);
}

/// Etkin Kilim paletinden türetilmiş anlamsal renk takımı.
#[derive(Clone, Copy, Debug)]
pub struct TasarimPaleti {
    pub koyu_mu: bool,
    pub zem: Color32,
    pub yuzey: Color32,
    pub cizgi: Color32,
    pub cizgi_koyu: Color32,
    pub murekkep: Color32,
    pub soluk: Color32,
    pub vurgu: Color32,
    pub vurgu_ustunde: Color32,
    pub basari: Color32,
    pub uyari: Color32,
    pub hata: Color32,
    pub uzerinde_yikama: Color32,
    pub basili_yikama: Color32,
}

impl TasarimPaleti {
    pub fn baglamdan(ctx: &Context) -> Self {
        let koyu_mu = ctx.theme() == egui::Theme::Dark;
        let k: Kilim = if koyu_mu {
            kilim_tema::koyu()
        } else {
            kilim_tema::acik()
        };
        let vurgu = kilim_tema::etkin_varyant(ctx).vurgu(koyu_mu);
        let vurgu_ustunde = kilim_tema::okunur_metin(vurgu, &k);
        let uzerinde_yikama = k.murekkep.gamma_multiply(if koyu_mu { 0.08 } else { 0.06 });
        let basili_yikama = k.murekkep.gamma_multiply(if koyu_mu { 0.14 } else { 0.11 });
        Self {
            koyu_mu,
            zem: k.zem,
            yuzey: k.yuzey,
            cizgi: k.cizgi,
            cizgi_koyu: k.cizgi_koyu,
            murekkep: k.murekkep,
            soluk: k.soluk,
            vurgu,
            vurgu_ustunde,
            basari: k.yesil,
            uyari: k.sari,
            hata: k.kirmizi,
            uzerinde_yikama,
            basili_yikama,
        }
    }
}

/// Batık kâğıt yüzeyi (edilgin sekmeler ve metin girişleri için; İbnünnedim `bge-theme` kalıbı).
#[derive(Clone, Copy, Debug)]
pub struct BatmisKagit {
    pub ton: Color32,
    pub murekkep: Color32,
    pub soluk: Color32,
}

pub fn batmis_kagit(ctx: &Context) -> BatmisKagit {
    let (ton, k) = match ctx.theme() {
        egui::Theme::Light => (KOYU_KAGIT, kilim_tema::koyu()),
        egui::Theme::Dark => (Color32::WHITE, kilim_tema::acik()),
    };
    BatmisKagit {
        ton,
        murekkep: k.murekkep,
        soluk: k.soluk,
    }
}

/// Fiziksel piksele hizalı dikdörtgen (`%125` DPI kesirli ölçeklemelerinde bulanıklığı önler).
#[inline]
pub fn piksele_yuvarla(rect: Rect, ppp: f32) -> Rect {
    if ppp <= 0.0 {
        return rect;
    }
    let snap = |v: f32| (v * ppp).round() / ppp;
    Rect::from_min_max(
        egui::pos2(snap(rect.min.x), snap(rect.min.y)),
        egui::pos2(snap(rect.max.x), snap(rect.max.y)),
    )
}

/// Kâğıt dokusu + ince kenarlık çizer.
pub fn kagit_kart(ui: &Ui, rect: Rect, ton: Color32, cizgi: Color32, kose: u8) {
    let r = piksele_yuvarla(rect, ui.ctx().pixels_per_point());
    kilim_tema::kagit_ciz_yuvarlak(ui.painter(), r, ton, CornerRadius::same(kose));
    ui.painter().rect_stroke(
        r,
        CornerRadius::same(kose),
        Stroke::new(BORDER_WIDTH, cizgi),
        StrokeKind::Inside,
    );
}

/// İbnünnedim tarzı yüzey kartı.
pub fn kart<R>(ui: &mut Ui, p: &TasarimPaleti, icerik: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(p.yuzey)
        .stroke(Stroke::new(BORDER_WIDTH, p.cizgi))
        .corner_radius(CornerRadius::same(RADIUS_CARD))
        .inner_margin(Margin::same(INSET_MD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            icerik(ui)
        })
        .inner
}
