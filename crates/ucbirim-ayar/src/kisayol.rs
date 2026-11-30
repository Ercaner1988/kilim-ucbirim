//! Alacritty'nin Windows/Linux varsayılan kısayollarını temel alan, CLI buyruklarıyla
//! (`Ctrl+C`, `Ctrl+D`, `Ctrl+W`, `Ctrl+R`, `Ctrl+L`, `Ctrl+T`, `Ctrl+Z`, `Ctrl+A`, `Ctrl+E`,
//! `Ctrl+K`, `Ctrl+U`, `Ctrl+P`) çakışmayan, TOML ile özelleştirilebilir kısayol çözümleyicisi.

use egui::{Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Uygulama düzeyinde tüm eylemler.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Eylem {
    SonrakiSekme,
    OncekiSekme,
    SekmeyeGit(u8),
    YeniSekme,
    SekmeVeyaBolmeKapat,
    KabukAc(u8),
    Kopyala,
    Yapistir,
    BuyrukPaleti,
    Ayarlar,
    GecmisteAra,
    GecmisteGeriAra,
    DizinSecerekYeniSekme,
    YatayBol,
    DikeyBol,
    AkilliBol,
    YaziBuyut,
    YaziKucult,
    YaziSifirla,
}

/// Ayrıştırılmış tek bir tuş birleşimi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TusBirlesimi {
    pub mods: Modifiers,
    pub tus: Key,
}

impl TusBirlesimi {
    pub fn yeni(mods: Modifiers, tus: Key) -> Self {
        Self { mods, tus }
    }

    /// `"Ctrl+Shift+T"`, `"Alt+Shift+-"`, `"Ctrl+,"` biçimindeki dizgeyi ayrıştırır.
    pub fn coz(metin: &str) -> Option<Self> {
        let mut mods = Modifiers::NONE;
        let parcalar: Vec<&str> = metin.split('+').map(str::trim).collect();
        if parcalar.is_empty() {
            return None;
        }
        // Son parça boşsa (örn. "Ctrl++" veya "Alt+Shift++") gerçek tuş '+' demektir.
        let (mod_parcalar, tus_str) = if parcalar.last() == Some(&"") && parcalar.len() >= 2 {
            (&parcalar[..parcalar.len() - 2], "+")
        } else {
            (&parcalar[..parcalar.len() - 1], *parcalar.last()?)
        };

        for m in mod_parcalar {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "command" | "cmd" => mods.ctrl = true,
                "shift" => mods.shift = true,
                "alt" => mods.alt = true,
                "" => return None,
                _ => return None,
            }
        }

        let tus = tus_coz(tus_str)?;
        Some(Self { mods, tus })
    }
}

fn tus_coz(s: &str) -> Option<Key> {
    let kucuk = s.trim().to_ascii_lowercase();
    Some(match kucuk.as_str() {
        "tab" => Key::Tab,
        "enter" | "return" => Key::Enter,
        "esc" | "escape" => Key::Escape,
        "space" => Key::Space,
        "," | "comma" => Key::Comma,
        "." | "period" => Key::Period,
        "-" | "minus" => Key::Minus,
        "+" | "plus" => Key::Plus,
        "=" | "equal" | "equals" => Key::Equals,
        "insert" => Key::Insert,
        "0" => Key::Num0,
        "1" => Key::Num1,
        "2" => Key::Num2,
        "3" => Key::Num3,
        "4" => Key::Num4,
        "5" => Key::Num5,
        "6" => Key::Num6,
        "7" => Key::Num7,
        "8" => Key::Num8,
        "9" => Key::Num9,
        "a" => Key::A,
        "b" => Key::B,
        "c" => Key::C,
        "d" => Key::D,
        "e" => Key::E,
        "f" => Key::F,
        "g" => Key::G,
        "h" => Key::H,
        "i" => Key::I,
        "j" => Key::J,
        "k" => Key::K,
        "l" => Key::L,
        "m" => Key::M,
        "n" => Key::N,
        "o" => Key::O,
        "p" => Key::P,
        "q" => Key::Q,
        "r" => Key::R,
        "s" => Key::S,
        "t" => Key::T,
        "u" => Key::U,
        "v" => Key::V,
        "w" => Key::W,
        "x" => Key::X,
        "y" => Key::Y,
        "z" => Key::Z,
        _ => return None,
    })
}

/// TOML dosyasında okunabilir adlarla tutulan kısayol çizelgesi.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KisayolAyarlari {
    pub sonraki_sekme: String,
    pub onceki_sekme: String,
    pub yeni_sekme: String,
    pub sekme_kapat: String,
    pub kopyala: String,
    pub yapistir: String,
    pub buyruk_paleti: String,
    pub ayarlar: String,
    pub gecmiste_ara: String,
    pub gecmiste_geri_ara: String,
    pub dizin_secerek_yeni_sekme: String,
    pub secimden_yapistir: String,
    pub yatay_bol: String,
    pub dikey_bol: String,
    pub akilli_bol: String,
    pub yazi_buyut: String,
    pub yazi_buyut_es: String,
    pub yazi_kucult: String,
    pub yazi_sifirla: String,
    pub ozel: BTreeMap<String, String>,
}

impl Default for KisayolAyarlari {
    fn default() -> Self {
        Self {
            sonraki_sekme: "Ctrl+Tab".into(),
            onceki_sekme: "Ctrl+Shift+Tab".into(),
            yeni_sekme: "Ctrl+Shift+T".into(),
            sekme_kapat: "Ctrl+Shift+W".into(),
            kopyala: "Ctrl+Shift+C".into(),
            yapistir: "Ctrl+Shift+V".into(),
            buyruk_paleti: "Ctrl+Shift+P".into(),
            ayarlar: "Ctrl+,".into(),
            gecmiste_ara: "Ctrl+Shift+F".into(),
            gecmiste_geri_ara: "Ctrl+Shift+B".into(),
            dizin_secerek_yeni_sekme: "Ctrl+Shift+O".into(),
            secimden_yapistir: "Shift+Insert".into(),
            yatay_bol: "Alt+Shift+-".into(),
            dikey_bol: "Alt+Shift++".into(),
            akilli_bol: "Alt+Shift+D".into(),
            yazi_buyut: "Ctrl++".into(),
            yazi_buyut_es: "Ctrl+=".into(),
            yazi_kucult: "Ctrl+-".into(),
            yazi_sifirla: "Ctrl+0".into(),
            ozel: BTreeMap::new(),
        }
    }
}

impl KisayolAyarlari {
    /// Etkileşim sırasına göre `(Eylem, TusBirlesimi, etiket)` listesi üretir.
    /// Shift içeren birleşimler, Shift'siz olanlardan önce değerlendirilir.
    pub fn eslesmeler(&self) -> Vec<(Eylem, TusBirlesimi)> {
        let mut liste = Vec::new();
        let mut ekle = |eylem: Eylem, metin: &str| {
            if let Some(b) = TusBirlesimi::coz(metin) {
                liste.push((eylem, b));
            }
        };

        ekle(Eylem::OncekiSekme, &self.onceki_sekme);
        ekle(Eylem::SonrakiSekme, &self.sonraki_sekme);
        ekle(Eylem::YeniSekme, &self.yeni_sekme);
        ekle(Eylem::SekmeVeyaBolmeKapat, &self.sekme_kapat);
        ekle(Eylem::Kopyala, &self.kopyala);
        ekle(Eylem::Yapistir, &self.yapistir);
        ekle(Eylem::Yapistir, &self.secimden_yapistir);
        ekle(Eylem::BuyrukPaleti, &self.buyruk_paleti);
        ekle(Eylem::Ayarlar, &self.ayarlar);
        ekle(Eylem::GecmisteAra, &self.gecmiste_ara);
        ekle(Eylem::GecmisteGeriAra, &self.gecmiste_geri_ara);
        ekle(Eylem::DizinSecerekYeniSekme, &self.dizin_secerek_yeni_sekme);
        ekle(Eylem::YatayBol, &self.yatay_bol);
        ekle(Eylem::DikeyBol, &self.dikey_bol);
        ekle(Eylem::AkilliBol, &self.akilli_bol);
        ekle(Eylem::YaziBuyut, &self.yazi_buyut);
        ekle(Eylem::YaziBuyut, &self.yazi_buyut_es);
        ekle(Eylem::YaziKucult, &self.yazi_kucult);
        ekle(Eylem::YaziSifirla, &self.yazi_sifirla);

        for n in 1..=9u8 {
            if let Some(b) = TusBirlesimi::coz(&format!("Ctrl+Shift+{n}")) {
                liste.push((Eylem::KabukAc(n), b));
            }
            if let Some(b) = TusBirlesimi::coz(&format!("Ctrl+{n}")) {
                liste.push((Eylem::SekmeyeGit(n), b));
            }
        }

        // Shift+Ctrl birleşimleri düz Ctrl birleşimlerinden önce gelsin.
        liste.sort_by_key(|(_, b)| (!b.mods.shift, !b.mods.alt, !b.mods.ctrl));
        liste
    }

    /// Tek bir `Modifiers` + `Key` olayının çakışan CLI buyruğu olup olmadığını denetler.
    pub fn cli_ile_cakisir_mi(b: TusBirlesimi) -> bool {
        if !b.mods.ctrl || b.mods.shift || b.mods.alt {
            return false;
        }
        matches!(
            b.tus,
            Key::C
                | Key::D
                | Key::W
                | Key::R
                | Key::L
                | Key::T
                | Key::Z
                | Key::A
                | Key::E
                | Key::K
                | Key::U
                | Key::P
        )
    }
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn varsayilan_kisayollar_cozulur_ve_cli_ile_cakismaz() {
        let k = KisayolAyarlari::default();
        let es = k.eslesmeler();
        assert!(es.len() >= 30);
        for (_, b) in &es {
            assert!(
                !KisayolAyarlari::cli_ile_cakisir_mi(*b),
                "CLI tuşu ile çakışma: {b:?}"
            );
        }
    }

    #[test]
    fn ozel_arti_ve_virgul_cozulur() {
        let p = TusBirlesimi::coz("Alt+Shift++").unwrap();
        assert!(p.mods.alt && p.mods.shift && p.tus == Key::Plus);
        let c = TusBirlesimi::coz("Ctrl+,").unwrap();
        assert!(c.mods.ctrl && !c.mods.shift && c.tus == Key::Comma);
    }

    #[test]
    fn alacritty_kisayollari_varsayilan_clock() {
        let k = KisayolAyarlari::default();
        let es = k.eslesmeler();
        let v = TusBirlesimi::coz("Ctrl+Shift+V").unwrap();
        assert!(es.iter().any(|(e, b)| *e == Eylem::Yapistir && *b == v));
        let c = TusBirlesimi::coz("Ctrl+Shift+C").unwrap();
        assert!(es.iter().any(|(e, b)| *e == Eylem::Kopyala && *b == c));
        let b = TusBirlesimi::coz("Ctrl+Shift+B").unwrap();
        assert!(
            es.iter()
                .any(|(e, x)| *e == Eylem::GecmisteGeriAra && *x == b)
        );
        let ins = TusBirlesimi::coz("Shift+Insert").unwrap();
        assert!(es.iter().any(|(e, x)| *e == Eylem::Yapistir && *x == ins));
        let esittir = TusBirlesimi::coz("Ctrl+=").unwrap();
        assert!(esittir.tus == Key::Equals);
        assert!(
            es.iter()
                .any(|(e, x)| *e == Eylem::YaziBuyut && *x == esittir)
        );
    }
}
