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
    Hakkinda,
    KabukDizelgesi,
    SonrakiBolme,
    OncekiBolme,
    YenidenAdlandir,
    SekmeCogalt,
    SekmeKapat,
    SagdakileriKapat,
    DigerleriniKapat,
    SekmeyiSolaTasi,
    SekmeyiSagaTasi,
    /// Etkin sekmeyi ayrı pencereye alır.
    SekmeyiAyir,
    TumunuSec,
    EkraniTemizle,
    DizinDegistir,
    GezgindeAc,
    DizinYoluKopyala,
    DizinYerImleri,
    DiziniYerImineEkle,
    UstDizineGec,

    GecmisteAra,
    GecmisteGeriAra,
    DizinSecerekYeniSekme,
    YatayBol,
    DikeyBol,
    AkilliBol,
    YaziBuyut,
    YaziKucult,
    YaziSifirla,
    /// Yazma satırını açar, odağı satır ile uçbirim arasında gezdirir.
    YazmaSatiri,
    /// Yazma satırına sesle yazmayı başlatır ya da bitirir.
    Dikte,
    /// Arka planda gizli açılmış uygulama sekmelerini şeride alır.
    GizliSekmeleriGoster,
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
        // `Ctrl++` artı tuşudur; eksik yazılmış `Ctrl+` eşleme değildir.
        let (mod_parcalar, tus_str) = if parcalar.ends_with(&["", ""]) {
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
        "f1" => Key::F1,
        "f2" => Key::F2,
        "f3" => Key::F3,
        "f4" => Key::F4,
        "f5" => Key::F5,
        "f6" => Key::F6,
        "f7" => Key::F7,
        "f8" => Key::F8,
        "f9" => Key::F9,
        "f10" => Key::F10,
        "f11" => Key::F11,
        "f12" => Key::F12,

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
    pub hakkinda: String,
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
            hakkinda: "Ctrl+Shift+H".into(),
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
    /// Fare ipucunda etkin eşlemeyi işlev adıyla birlikte gösterir.
    pub fn ipucu(&self, ad: &str, eylem: Eylem) -> String {
        let etiket = self.etiket(eylem);
        if etiket.is_empty() {
            ad.to_owned()
        } else {
            format!("{ad} ({etiket})")
        }
    }

    /// Etkin eşlemelerin kullanıcıya gösterilen tuşları.
    pub fn etiket(&self, eylem: Eylem) -> String {
        self.etiketli_eslesmeler()
            .into_iter()
            .filter(|(e, _, _)| *e == eylem)
            .map(|(_, _, etiket)| etiket)
            .collect::<Vec<_>>()
            .join(" / ")
    }

    pub fn eslesmeler(&self) -> Vec<(Eylem, TusBirlesimi)> {
        self.etiketli_eslesmeler()
            .into_iter()
            .map(|(e, b, _)| (e, b))
            .collect()
    }

    /// Etkileşim sırasına göre `(Eylem, TusBirlesimi, etiket)` listesi üretir.
    /// Shift içeren birleşimler, Shift'siz olanlardan önce değerlendirilir.
    fn etiketli_eslesmeler(&self) -> Vec<(Eylem, TusBirlesimi, String)> {
        let mut liste = Vec::new();
        let mut ekle = |eylem: Eylem, metin: &str| {
            if let Some(b) = TusBirlesimi::coz(metin) {
                liste.push((eylem, b, metin.trim().into()));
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
        ekle(Eylem::Hakkinda, &self.hakkinda);
        ekle(Eylem::DizinYerImleri, "Ctrl+Shift+J");
        ekle(Eylem::DiziniYerImineEkle, "Ctrl+Shift+K");
        ekle(Eylem::KabukDizelgesi, "Ctrl+Shift+M");
        ekle(Eylem::SonrakiBolme, "Ctrl+Shift+N");
        ekle(Eylem::OncekiBolme, "Ctrl+Shift+I");
        ekle(Eylem::YenidenAdlandir, "Ctrl+Shift+F2");
        ekle(Eylem::SekmeCogalt, "Ctrl+Shift+F3");
        ekle(Eylem::SekmeKapat, "Ctrl+Shift+F4");
        ekle(Eylem::SagdakileriKapat, "Ctrl+Shift+F5");
        ekle(Eylem::DigerleriniKapat, "Ctrl+Shift+F6");
        ekle(Eylem::SekmeyiSolaTasi, "Ctrl+Shift+F7");
        ekle(Eylem::SekmeyiSagaTasi, "Ctrl+Shift+F8");
        ekle(Eylem::SekmeyiAyir, "Ctrl+Shift+E");
        ekle(Eylem::TumunuSec, "Ctrl+Shift+A");
        ekle(Eylem::EkraniTemizle, "Ctrl+Shift+L");
        ekle(Eylem::DizinDegistir, "Ctrl+Shift+F9");
        ekle(Eylem::GezgindeAc, "Ctrl+Shift+F10");
        ekle(Eylem::DizinYoluKopyala, "Ctrl+Shift+F11");
        ekle(Eylem::UstDizineGec, "Ctrl+Shift+F12");
        ekle(Eylem::YazmaSatiri, "Ctrl+Shift+Y");
        ekle(Eylem::Dikte, "Ctrl+Shift+Space");
        ekle(Eylem::GizliSekmeleriGoster, "Ctrl+Shift+G");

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
            ekle(Eylem::KabukAc(n), &format!("Ctrl+Shift+{n}"));
            ekle(Eylem::SekmeyeGit(n), &format!("Ctrl+{n}"));
        }

        // Shift+Ctrl birleşimleri düz Ctrl birleşimlerinden önce gelsin.
        liste.sort_by_key(|(_, b, _)| (!b.mods.shift, !b.mods.alt, !b.mods.ctrl));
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
        for (idx, (_, b)) in es.iter().enumerate() {
            assert!(
                !es[..idx].iter().any(|(_, onceki)| onceki == b),
                "Çakışan eşleme: {b:?}"
            );
            assert!(
                ![
                    "Alt+Tab",
                    "Alt+Esc",
                    "Alt+Space",
                    "Ctrl+Esc",
                    "Ctrl+Shift+Esc"
                ]
                .iter()
                .any(|metin| TusBirlesimi::coz(metin) == Some(*b)),
                "Windows kısayoluyla çakışma: {b:?}"
            );
            assert!(
                !KisayolAyarlari::cli_ile_cakisir_mi(*b),
                "CLI tuşu ile çakışma: {b:?}"
            );
        }
    }

    #[test]
    fn etiket_ayardaki_gecerli_eslemeyi_gosterir() {
        let mut k = KisayolAyarlari {
            yeni_sekme: "Ctrl+Shift+Q".into(),
            ..Default::default()
        };
        assert_eq!(k.etiket(Eylem::YeniSekme), "Ctrl+Shift+Q");
        k.yeni_sekme = "Geçersiz tuş".into();
        assert!(k.etiket(Eylem::YeniSekme).is_empty());
    }

    #[test]
    fn ozel_arti_ve_virgul_cozulur() {
        assert!(TusBirlesimi::coz("Ctrl+").is_none());
        assert!(TusBirlesimi::coz("Alt+Shift+").is_none());
        assert_eq!(TusBirlesimi::coz("+").unwrap().tus, Key::Plus);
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
