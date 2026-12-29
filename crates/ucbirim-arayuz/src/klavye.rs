//! Klavye olaylarını uygulama kısayolu, yapıştırma ya da uçbirim girdisi olarak ayırır.

use egui::{Event, Key, Modifiers};
use std::sync::Arc;
use ucbirim_ayar::{Eylem, TusBirlesimi};

pub(crate) enum KlavyeGirdisi {
    Eylem(Eylem),
    Yapistir(String),
    Gorsel(Arc<egui::ColorImage>),
    Terminal(Event),
    Yoksay,
}

pub(crate) fn klavye_girdisi(olay: Event, kisayollar: &[(Eylem, TusBirlesimi)]) -> KlavyeGirdisi {
    if let Event::Key {
        key,
        physical_key,
        pressed: true,
        repeat,
        modifiers,
    } = &olay
        && let Some(eylem) = kisayol_bul(*key, *physical_key, *modifiers, kisayollar)
    {
        return if *repeat {
            KlavyeGirdisi::Yoksay
        } else {
            KlavyeGirdisi::Eylem(eylem)
        };
    }
    match olay {
        Event::Paste(metin) => KlavyeGirdisi::Yapistir(metin),
        Event::PasteImage(gorsel) => KlavyeGirdisi::Gorsel(gorsel),
        _ => KlavyeGirdisi::Terminal(olay),
    }
}

/// Ctrl'siz Alt kısayolunda egui tuşun ardından harfini de yollar; Alt+Shift+- yeni bölmeye `_`
/// yazmasın diye o harf atılır.
pub(crate) fn kisayol_harflerini_at(
    olaylar: Vec<Event>,
    kisayollar: &[(Eylem, TusBirlesimi)],
) -> Vec<Event> {
    let mut kisayoldan_sonra = false;
    olaylar
        .into_iter()
        .filter(|olay| {
            let at = kisayoldan_sonra && matches!(olay, Event::Text(_));
            kisayoldan_sonra = matches!(
                olay,
                Event::Key { key, physical_key, pressed: true, modifiers, .. }
                    if modifiers.alt
                        && !modifiers.ctrl
                        && kisayol_bul(*key, *physical_key, *modifiers, kisayollar)
                            .is_some()
            );
            !at
        })
        .collect()
}

/// egui basılan işareti bildirir: Türkçe Q'da Shift+2 `'`, Shift+7 `/` olur. "Ctrl+Shift+2" yine
/// de 2 tuşunu anlattığı için rakamlarda tuşun konumuna da bakılır.
///
/// `kisayollar` Shift'li eşlemeleri önce verir; Türkçe Q'da `+` de olan Ctrl+Shift+4 bu yüzden
/// yazıyı büyütmez, dördüncü kabuğu açar.
fn kisayol_bul(
    tus: Key,
    fiziksel: Option<Key>,
    mods: Modifiers,
    kisayollar: &[(Eylem, TusBirlesimi)],
) -> Option<Eylem> {
    // `=` konumu Shift'le `=` yazmaz: egui adını bilmediği işarette konumu bildirir. Türkçe Q'da
    // o konum `-` tuşudur ve işaret `_` olur.
    let tus = if mods.shift && tus == Key::Equals && fiziksel == Some(Key::Equals) {
        Key::Minus
    } else {
        tus
    };
    // NumLock kapalıyken sayısal tuş takımı da rakam konumu bildirir; orada basılan yön tuşudur.
    let yon_tusu = matches!(
        tus,
        Key::Insert
            | Key::Delete
            | Key::Home
            | Key::End
            | Key::PageUp
            | Key::PageDown
            | Key::ArrowUp
            | Key::ArrowDown
            | Key::ArrowLeft
            | Key::ArrowRight
    );
    let rakam = fiziksel.filter(|k| !yon_tusu && (Key::Num0..=Key::Num9).contains(k));
    kisayollar
        .iter()
        .find(|(_, b)| {
            let tus_uyar = if b.mods.shift {
                mods.shift && (tus == b.tus || rakam == Some(b.tus))
            } else {
                // `+` ve `=` kimi düzende yalnız Shift'le yazılır.
                tus == b.tus && (!mods.shift || matches!(tus, Key::Plus | Key::Equals))
            };
            tus_uyar && mods.ctrl == b.mods.ctrl && mods.alt == b.mods.alt && !mods.mac_cmd
        })
        .map(|(eylem, _)| *eylem)
}

#[cfg(test)]
mod sinama {
    use super::*;

    fn bas(tus: Key, mods: Modifiers) -> Event {
        Event::Key {
            key: tus,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: mods,
        }
    }

    #[test]
    fn turkce_q_isaretleri_kisayolun_tusunu_bulur() {
        let kisayollar = ucbirim_ayar::KisayolAyarlari::default().eslesmeler();
        let bul = |tus, fiziksel, mods| kisayol_bul(tus, Some(fiziksel), mods, &kisayollar);
        let cs = Modifiers::CTRL | Modifiers::SHIFT;
        let alt_shift = Modifiers::ALT | Modifiers::SHIFT;

        for (tus, fiziksel, n) in [
            (Key::Exclamationmark, Key::Num1, 1),
            (Key::Quote, Key::Num2, 2),
            (Key::Num3, Key::Num3, 3),
            (Key::Plus, Key::Num4, 4),
            (Key::Slash, Key::Num7, 7),
        ] {
            assert_eq!(bul(tus, fiziksel, cs), Some(Eylem::KabukAc(n)));
        }
        assert_eq!(
            bul(Key::Equals, Key::Equals, alt_shift),
            Some(Eylem::YatayBol)
        );
        assert_eq!(bul(Key::Plus, Key::Num4, alt_shift), Some(Eylem::DikeyBol));
        assert_eq!(bul(Key::Equals, Key::Num0, cs), Some(Eylem::YaziBuyut));
        assert_eq!(
            bul(Key::Plus, Key::Plus, Modifiers::CTRL),
            Some(Eylem::YaziBuyut)
        );
        assert_eq!(
            bul(Key::Num2, Key::Num2, Modifiers::CTRL),
            Some(Eylem::SekmeyeGit(2))
        );
        assert_eq!(bul(Key::Equals, Key::Equals, cs), None);
        assert_eq!(bul(Key::End, Key::Num1, cs), None);
        assert_eq!(bul(Key::Quote, Key::Num2, Modifiers::SHIFT), None);
    }

    #[test]
    fn alt_kisayolunun_harfi_atilir_yazilan_metin_kalir() {
        let kisayollar = ucbirim_ayar::KisayolAyarlari::default().eslesmeler();
        let metin = |m: &str| Event::Text(m.into());
        let bol = bas(Key::Plus, Modifiers::ALT | Modifiers::SHIFT);
        let kalan = kisayol_harflerini_at(
            vec![
                bol.clone(),
                metin("+"),
                metin("a"),
                bas(Key::Plus, Modifiers::SHIFT),
                metin("+"),
            ],
            &kisayollar,
        );
        assert_eq!(
            kalan,
            [
                bol,
                metin("a"),
                bas(Key::Plus, Modifiers::SHIFT),
                metin("+")
            ]
        );
    }
}
