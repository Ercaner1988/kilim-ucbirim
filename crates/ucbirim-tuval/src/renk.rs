//! Alacritty ANSI / 256 / TrueColor renklerini Kilim açık/koyu paletiyle uyumlu çözme.

use egui::Color32;
use kilim_pencere::TasarimPaleti;
use kilim_tema::Kilim;
use ucbirim_ayar::Ayarlar;
use ucbirim_cekirdek::alacritty_terminal::term::color::Colors;
use ucbirim_cekirdek::alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

/// WCAG karşıtlık oranı (1–21).
fn karsitlik(a: Color32, b: Color32) -> f32 {
    let parlaklik = |renk: Color32| {
        let [r, g, b, _] = egui::Rgba::from(renk.to_opaque()).to_array();
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (parlaklik(a), parlaklik(b));
    a.max(b) / a.min(b)
}

/// Kilim uyumlu uçbirim renk şeması (açık: Semerkant kâğıdı, koyu: sıcak abanoz).
#[derive(Clone, Copy, Debug)]
pub struct UcbirimRenkleri {
    /// Terminal zemini; kullanıcı alfa (opaklık) ayarı uygulanmış hâlidir. `NamedColor::Background` bunu çözer.
    pub arka_plan: Color32,
    /// `arka_plan` ile aynı RGB, her zaman tam opak (ters video gibi zemini yazı rengi yapan yerler için).
    pub arka_plan_opak: Color32,
    pub on_plan: Color32,
    pub imlec: Color32,
    pub secim_arka: Color32,
    pub arama_eslesmesi: Color32,
    ansi: [Color32; 16],
}

impl UcbirimRenkleri {
    /// Zemin: `ayar.terminal_zemin_rengi` varsa o, yoksa tema varsayılanı. Alfa `ayar.terminal_zemin_alfasi()`.
    /// ANSI 16 renk paleti ayardan etkilenmez.
    pub fn kilimden(palet: &TasarimPaleti, ayar: &Ayarlar) -> Self {
        let k: Kilim = if palet.koyu_mu {
            kilim_tema::koyu()
        } else {
            kilim_tema::acik()
        };
        let tema_zemini = if palet.koyu_mu {
            Color32::from_rgb(0x1C, 0x18, 0x14)
        } else {
            k.yuzey
        };
        let arka_plan_opak = match ayar.terminal_zemin_rengi {
            Some([r, g, b]) => Color32::from_rgb(r, g, b),
            None => tema_zemini,
        };
        let alfa = ayar.terminal_zemin_alfasi();
        let arka_plan = if alfa == u8::MAX {
            arka_plan_opak
        } else {
            // `Color32` önceden çarpılmıştır; saydam renk bu kurucuyla doğru üretilir.
            let [r, g, b, _] = arka_plan_opak.to_srgba_unmultiplied();
            Color32::from_rgba_unmultiplied(r, g, b, alfa)
        };
        let on_plan = k.murekkep;

        let ansi = if palet.koyu_mu {
            [
                Color32::from_rgb(0x2E, 0x28, 0x20), // Black
                k.kirmizi,                           // Red
                k.yesil,                             // Green
                k.hardal,                            // Yellow
                k.cini,                              // Blue
                k.mercan,                            // Magenta
                Color32::from_rgb(0x5C, 0xC3, 0xC9), // Cyan (Firuze)
                Color32::from_rgb(0xD8, 0xCB, 0xB2), // White
                k.soluk,                             // BrightBlack
                Color32::from_rgb(0xF0, 0x86, 0x7A), // BrightRed
                Color32::from_rgb(0x78, 0xD4, 0xA3), // BrightGreen
                Color32::from_rgb(0xF2, 0xCA, 0x72), // BrightYellow
                Color32::from_rgb(0x9A, 0xC9, 0xEB), // BrightBlue
                Color32::from_rgb(0xEB, 0x9B, 0x90), // BrightMagenta
                Color32::from_rgb(0x88, 0xDC, 0xE0), // BrightCyan
                Color32::from_rgb(0xFC, 0xF8, 0xEF), // BrightWhite
            ]
        } else {
            [
                Color32::from_rgb(0x3A, 0x2D, 0x21), // Black
                k.kirmizi,                           // Red
                k.yesil,                             // Green
                k.sari,                              // Yellow
                k.cini,                              // Blue
                k.mercan,                            // Magenta
                Color32::from_rgb(0x0E, 0x7C, 0x86), // Cyan (Firuze)
                Color32::from_rgb(0xE8, 0xDE, 0xC9), // White
                k.soluk,                             // BrightBlack
                Color32::from_rgb(0xC9, 0x43, 0x38), // BrightRed
                Color32::from_rgb(0x24, 0x8F, 0x56), // BrightGreen
                Color32::from_rgb(0xB8, 0x7D, 0x0A), // BrightYellow
                Color32::from_rgb(0x1D, 0x6B, 0xA3), // BrightBlue
                Color32::from_rgb(0xCC, 0x55, 0x48), // BrightMagenta
                Color32::from_rgb(0x13, 0x93, 0x9E), // BrightCyan
                Color32::from_rgb(0xFC, 0xF8, 0xEF), // BrightWhite
            ]
        };

        Self {
            arka_plan,
            arka_plan_opak,
            on_plan,
            imlec: palet.vurgu,
            secim_arka: palet.vurgu.gamma_multiply(0.35),
            arama_eslesmesi: k.hardal.gamma_multiply(0.45),
            ansi,
        }
    }

    pub fn renk_coz(&self, c: Color, dinamik: &Colors) -> Color32 {
        match c {
            Color::Spec(Rgb { r, g, b }) => Color32::from_rgb(r, g, b),
            Color::Indexed(idx) => {
                if let Some(Rgb { r, g, b }) = dinamik[idx as usize] {
                    return Color32::from_rgb(r, g, b);
                }
                self.indeksli_renk(idx)
            }
            Color::Named(ad) => {
                if let Some(Rgb { r, g, b }) = dinamik[ad] {
                    return Color32::from_rgb(r, g, b);
                }
                self.adli_renk(ad)
            }
        }
    }

    /// Ters videoda zemin rengiyle yazılan yazının `zemin` üstündeki rengi. Zemin ayarı yazı rengine
    /// yakınsa (saydam zeminde kullanıcı bunu fark etmez) okunabilen ilk palet rengi seçilir.
    pub fn ters_yazi(&self, zemin: Color32) -> Color32 {
        let adaylar = [
            self.arka_plan_opak,
            self.ansi[0],
            self.ansi[15],
            Color32::BLACK,
            Color32::WHITE,
        ];
        adaylar
            .into_iter()
            .find(|aday| karsitlik(*aday, zemin) >= 4.5)
            .unwrap_or(self.arka_plan_opak)
    }

    fn adli_renk(&self, ad: NamedColor) -> Color32 {
        match ad {
            NamedColor::Black => self.ansi[0],
            NamedColor::Red => self.ansi[1],
            NamedColor::Green => self.ansi[2],
            NamedColor::Yellow => self.ansi[3],
            NamedColor::Blue => self.ansi[4],
            NamedColor::Magenta => self.ansi[5],
            NamedColor::Cyan => self.ansi[6],
            NamedColor::White => self.ansi[7],
            NamedColor::BrightBlack => self.ansi[8],
            NamedColor::BrightRed => self.ansi[9],
            NamedColor::BrightGreen => self.ansi[10],
            NamedColor::BrightYellow => self.ansi[11],
            NamedColor::BrightBlue => self.ansi[12],
            NamedColor::BrightMagenta => self.ansi[13],
            NamedColor::BrightCyan => self.ansi[14],
            NamedColor::BrightWhite => self.ansi[15],
            NamedColor::Foreground | NamedColor::BrightForeground => self.on_plan,
            NamedColor::DimForeground => self.on_plan.gamma_multiply(0.66),
            NamedColor::Background => self.arka_plan,
            NamedColor::Cursor => self.imlec,
            _ => self.on_plan,
        }
    }

    fn indeksli_renk(&self, idx: u8) -> Color32 {
        if idx < 16 {
            return self.ansi[idx as usize];
        }
        if idx < 232 {
            let n = idx - 16;
            let b = n % 6;
            let g = (n / 6) % 6;
            let r = n / 36;
            let kademe = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            return Color32::from_rgb(kademe(r), kademe(g), kademe(b));
        }
        let gri = 8 + (idx - 232) * 10;
        Color32::from_rgb(gri, gri, gri)
    }
}

#[cfg(test)]
mod sinama {
    use super::{UcbirimRenkleri, karsitlik};
    use egui::Color32;
    use kilim_pencere::TasarimPaleti;
    use kilim_tema::{Aydinlik, TemaTercihi, Varyant};
    use ucbirim_ayar::Ayarlar;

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

    fn kanallar(renk: Color32) -> [u8; 4] {
        renk.to_srgba_unmultiplied()
    }

    #[test]
    fn ters_yazi_saydam_zemin_rengi_ne_olursa_olsun_okunur() {
        for koyu_mu in [false, true] {
            for zemin in [None, Some([245, 235, 215]), Some([20, 16, 12])] {
                let ayar = Ayarlar {
                    terminal_zemin_rengi: zemin,
                    terminal_zemin_opakligi: 0,
                    ..Default::default()
                };
                let renkler = UcbirimRenkleri::kilimden(&palet(koyu_mu), &ayar);
                let yazi = renkler.ters_yazi(renkler.on_plan);
                assert!(
                    karsitlik(yazi, renkler.on_plan) >= 4.5,
                    "{koyu_mu} {zemin:?} {yazi:?}"
                );
            }
        }
    }

    #[test]
    fn kilimden_terminal_zemini_yüzde_elli_opaklıkta_rgb_ve_alfa_aktarır() {
        for koyu_mu in [false, true] {
            let ayar = Ayarlar {
                terminal_zemin_rengi: Some([12, 34, 56]),
                terminal_zemin_opakligi: 50,
                ..Default::default()
            };
            let renkler = UcbirimRenkleri::kilimden(&palet(koyu_mu), &ayar);

            assert_eq!(kanallar(renkler.arka_plan_opak), [12, 34, 56, 255]);
            assert_eq!(kanallar(renkler.arka_plan), [12, 34, 56, 128]);
        }
    }

    #[test]
    fn kilimden_yüzde_yüz_opaklıkta_arka_planları_eşitler() {
        for koyu_mu in [false, true] {
            let ayar = Ayarlar {
                terminal_zemin_rengi: Some([12, 34, 56]),
                terminal_zemin_opakligi: 100,
                ..Default::default()
            };
            let renkler = UcbirimRenkleri::kilimden(&palet(koyu_mu), &ayar);

            assert_eq!(kanallar(renkler.arka_plan_opak), [12, 34, 56, 255]);
            assert_eq!(kanallar(renkler.arka_plan), [12, 34, 56, 255]);
        }
    }
}
