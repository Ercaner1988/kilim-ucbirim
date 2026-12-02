//! `ucbirim-tuval`: piksel-hizalı uçbirim tuvali, kutu-çizim glifleri, VT girdi köprüsü,
//! bölme ağacı ve sistem monospace yazı tipi kurulumu.

pub mod bolme;
pub mod girdi;
pub mod kutu_glifi;
pub mod renk;
pub mod tuval;

pub use bolme::{BolmeDugumu, BolmeYonu, dugumu_bol, dugumu_kapat};
pub use girdi::{olaylari_vt_yap, tusu_vt_yap};
pub use renk::UcbirimRenkleri;
pub use tuval::{ImlecDurumu, TuvalEylemi, bolme_agacini_ciz};

use egui::{Context, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

/// Yalnız sekme başlığı için yerel Morpheus TR ailesi (kurulmadıysa tanımlı değildir).
pub fn morpheus_ailesi() -> FontFamily {
    FontFamily::Name("morpheus-tr-baslik".into())
}

fn morpheus_ekle(fonts: &mut FontDefinitions, baytlar: Vec<u8>) {
    if read_fonts::FontRef::new(&baytlar).is_err() {
        return;
    }
    let ad = "morpheus-tr".to_owned();
    fonts
        .font_data
        .insert(ad.clone(), Arc::new(FontData::from_owned(baytlar)));
    let mut aile = vec![ad];
    aile.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .into_iter()
            .flatten()
            .cloned(),
    );
    fonts.families.insert(morpheus_ailesi(), aile);
}

/// Monospace yazı tipi (tercih edilen + Windows sistem yedeği) + Inter + Phosphor simgeleri kurar.
pub fn yazilari_kur(ctx: &Context, tercih_yazi_tipi: &str) {
    let mut fonts = FontDefinitions::default();
    kilim_pencere::inter_yazilarini_ekle(&mut fonts);

    let adaylar = windows_monospace_adaylari(tercih_yazi_tipi);
    let mut mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    for (idx, yol) in adaylar.into_iter().enumerate() {
        if let Ok(baytlar) = std::fs::read(&yol) {
            let ad = format!("ucbirim-mono-{idx}");
            fonts
                .font_data
                .insert(ad.clone(), Arc::new(FontData::from_owned(baytlar)));
            mono.insert(idx, ad);
        }
    }

    // Türkçe ve genel Unicode karakterler için Segoe UI ve Segoe UI Symbol yedekleri
    for (ad, dosya) in [
        ("segoe-yedek", r"C:\Windows\Fonts\segoeui.ttf"),
        ("segoe-simge", r"C:\Windows\Fonts\seguisym.ttf"),
    ] {
        if let Ok(baytlar) = std::fs::read(dosya) {
            fonts
                .font_data
                .insert(ad.into(), Arc::new(FontData::from_owned(baytlar)));
            mono.push(ad.into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .push(ad.into());
        }
    }

    fonts.families.insert(FontFamily::Monospace, mono);
    if let Some(yol) = ucbirim_ayar::Ayarlar::dosya_yolu()
        && let Some(ust) = yol.parent()
        && let Ok(baytlar) = std::fs::read(ust.join("fontlar").join("MORPHEUS-TR.ttf"))
    {
        morpheus_ekle(&mut fonts, baytlar);
    }
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn yerel_baslik_fontu_terminal_ailesine_karismaz() {
        let mut fonts = FontDefinitions::default();
        let mono = fonts.families[&FontFamily::Monospace].clone();
        morpheus_ekle(&mut fonts, "Geçersiz yazı tipi".as_bytes().to_vec());
        assert!(!fonts.families.contains_key(&morpheus_ailesi()));
        morpheus_ekle(
            &mut fonts,
            include_bytes!("../../kilim-pencere/assets/fonts/Inter-Regular.ttf").to_vec(),
        );
        assert_eq!(fonts.families[&morpheus_ailesi()][0], "morpheus-tr");
        assert_eq!(fonts.families[&FontFamily::Monospace], mono);
    }
}

fn windows_monospace_adaylari(tercih: &str) -> Vec<String> {
    let mut yollar = Vec::new();
    let yerel = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let esles = |ad: &str| {
        let k = ad.to_ascii_lowercase();
        let mut v = Vec::new();
        if k.contains("cascadia") {
            v.push(format!(r"{yerel}\Microsoft\Windows\Fonts\CascadiaMono.ttf"));
            v.push(r"C:\Windows\Fonts\CascadiaMono.ttf".into());
            v.push(r"C:\Windows\Fonts\CascadiaCode.ttf".into());
        } else if k.contains("consolas") {
            v.push(r"C:\Windows\Fonts\consola.ttf".into());
        } else if k.contains("jetbrains") {
            v.push(format!(
                r"{yerel}\Microsoft\Windows\Fonts\JetBrainsMono-Regular.ttf"
            ));
        }
        v
    };
    yollar.extend(esles(tercih));
    for varsayilan in [
        r"C:\Windows\Fonts\CascadiaMono.ttf",
        r"C:\Windows\Fonts\consola.ttf",
        r"C:\Windows\Fonts\lucon.ttf",
    ] {
        let s = varsayilan.to_string();
        if !yollar.contains(&s) {
            yollar.push(s);
        }
    }
    yollar
}
