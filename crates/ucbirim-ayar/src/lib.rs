//! `ucbirim-ayar`: TOML yapılandırması, başlangıç dizini kuralı (`System32` yasağı) ve
//! atomik dosya kalıcılığı.

pub mod kisayol;
pub mod profil;
mod sekmeler;

pub use kisayol::{Eylem, KisayolAyarlari, TusBirlesimi};
pub use profil::OzelKabuk;
pub use sekmeler::{KayitliBolme, KayitliDugum, KayitliPencere, KayitliSekme, SekmeDeposu};

use serde::{Deserialize, Deserializer, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Terminal zemin opaklığının (yüzde) alt ve üst sınırı.
pub const ZEMIN_OPAKLIGI_ENAZ: u8 = 0;
pub const ZEMIN_OPAKLIGI_ENCOK: u8 = 100;

/// Elle düzenlenmiş TOML'da aralık dışı tamsayı (`-5`, `300` vb.) tüm dosyayı reddettirmesin diye
/// opaklığı geniş tamsayı olarak okuyup `0..=100` aralığına sıkıştırır.
fn zemin_opakligi_oku<'de, D: Deserializer<'de>>(cozucu: D) -> Result<u8, D::Error> {
    let ham = i64::deserialize(cozucu)?;
    Ok(ham.clamp(
        i64::from(ZEMIN_OPAKLIGI_ENAZ),
        i64::from(ZEMIN_OPAKLIGI_ENCOK),
    ) as u8)
}

#[derive(Debug, Error)]
pub enum AyarHatasi {
    #[error("yapılandırma dizini bulunamadı")]
    DizinYok,
    #[error("dosya G/Ç hatası: {0}")]
    GecersizIo(#[from] std::io::Error),
    #[error("TOML ayrıştırma/yazma hatası: {0}")]
    Toml(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GpuArkaUcSecimi {
    /// Varsayılan: yalnızca DirectX 12 (`wgpu` / OpenGL kapalı).
    #[default]
    DirectX12,
    /// Önce Vulkan dener; uygun bağdaştırıcı yoksa DirectX 12'ye düşer.
    VulkanOnceDirectX12,
}

/// Sekme kenarlığının Kilim renk ailesi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SekmeKenarlikRengi {
    /// Firuze/turkuaz: varsayılan Kilim vurgu rengi.
    #[default]
    Firuze,
    /// Akik/kırmızı: sıcak Kilim vurgu rengi.
    Akik,
}

/// Başka bir programın açtığı konsolun (Windows varsayılan uçbirim devri) sekmesi nasıl gelsin?
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UygulamaSekmesi {
    /// Sekme açılır ve öne geçer.
    #[default]
    OneGecir,
    /// Sekme şeride eklenir ama bulunduğunuz sekme değişmez.
    ArkaPlanda,
    /// Sekme şeritte görünmez; şeritteki boncuk sayar ve istenince gösterir.
    Gizli,
}

/// Sesle yazılan söz ne zaman yazıya çevrilsin?
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DikteKipi {
    /// Uzun konuşma sürerken, duraklamalardan bölünerek; bitince daha az beklenir.
    #[default]
    Parcali,
    /// Bitince bir kerede; motor sözün tamamını bağlamıyla görür.
    Toplu,
    /// Söz söylenirken yazı da akar; yetişebilmek için her zaman hızlı model çevirir.
    Konusurken,
}

/// Sesle yazma hangi modelle çevirsin?
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DikteModeli {
    /// Büyük model (`model.bin`).
    #[default]
    Dogru,
    /// Küçük model (`model-hizli.bin`): çabuk biter, daha çok yanılır.
    Hizli,
}

/// Kullanıcı arayüzünün kayıtlı dili. Eski ayarlarda Türkçe korunur.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArayuzDili {
    #[default]
    Tr,
    En,
}

impl ArayuzDili {
    pub const fn metin<'a>(self, tr: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Tr => tr,
            Self::En => en,
        }
    }

    pub fn baglama_kur(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("kilim-ucbirim-dil"), self));
    }

    pub fn baglamdan(ctx: &egui::Context) -> Self {
        ctx.data(|d| d.get_temp(egui::Id::unique("kilim-ucbirim-dil")))
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ayarlar {
    pub arayuz_dili: ArayuzDili,
    pub yazi_tipi: String,
    /// Yerel Morpheus TR dosyası varsa yalnız sekme başlıklarında kullanır.
    pub morpheus_basliklar: bool,
    pub yazi_boyutu: f32,
    pub satir_yuksekligi_carpani: f32,
    pub varsayilan_kabuk: Option<String>,
    pub varsayilan_dizin: Option<String>,
    pub cok_satirli_yapistirma_onayi: bool,
    pub yol_cubugu_goster: bool,
    pub imlec_yanip_sonsun: bool,
    pub kaydirma_gecmisi: usize,
    pub kenarlik_kalinligi: f32,
    pub gpu_arka_ucu: GpuArkaUcSecimi,
    /// Sekme kenarlığının Kilim renk ailesi; eski dosyalarda varsayılanı `Firuze` olur.
    pub sekme_kenarlik_rengi: SekmeKenarlikRengi,
    /// Terminal zemin rengi (RGB). `None` ise etkin Kilim temasının varsayılan zemini kullanılır.
    /// TOML'da `terminal_zemin_rengi = [28, 24, 20]`; açık ve koyu temada aynı renk uygulanır.
    /// (Değer alanları tablolardan önce gelmelidir: sıra TOML çıktısını etkiler.)
    pub terminal_zemin_rengi: Option<[u8; 3]>,
    /// Terminal zemin opaklığı, yüzde olarak `0..=100` (100 = tam opak, 0 = tam saydam).
    #[serde(deserialize_with = "zemin_opakligi_oku")]
    pub terminal_zemin_opakligi: u8,
    /// Yerel komut köprüsü açık mı? Varsayılan `false`: köprü yalnız kullanıcı
    /// ayarlardan açtığında `127.0.0.1` üzerinde dinler ve jetonla el sıkışır.
    pub kopru_etkin: bool,
    /// Pencerenin altında çok satırlı yazma satırı gösterilsin mi (`Ctrl+Enter` gönderir)?
    pub yazma_satiri: bool,
    pub dikte_kipi: DikteKipi,
    pub dikte_modeli: DikteModeli,
    /// Fareyle seçilen metin seçim bitince kendiliğinden panoya alınsın mı?
    pub secince_kopyala: bool,
    pub uygulama_sekmesi: UygulamaSekmesi,
    /// Bildirim alanında (tepside) boncuk simgesi gösterilsin mi? Yalnız Windows.
    pub tepsi_simgesi: bool,
    /// Pencereyi kapatmak sekmeleri kapatmasın, pencere tepsiye insin mi?
    pub kapatinca_tepsiye: bool,
    /// Sonraki açılışlar yeni pencere yerine açık pencerede sekme mi açsın? Yalnız Windows.
    pub tek_pencere: bool,
    /// Kapanan pencerenin sekmeleri ve Claude Code oturumları sonraki açılışta geri gelsin mi?
    pub sekmeleri_geri_ac: bool,
    /// 30 saniyeden uzun süren iş bitince, sekmesine bakılmıyorsa haber verilsin mi?
    pub is_bildirimi: bool,
    pub ozel_kabuklar: Vec<OzelKabuk>,
    pub kisayollar: KisayolAyarlari,
}

impl Default for Ayarlar {
    fn default() -> Self {
        Self {
            arayuz_dili: ArayuzDili::Tr,
            yazi_tipi: "Cascadia Mono".into(),
            morpheus_basliklar: false,
            yazi_boyutu: 13.5,
            satir_yuksekligi_carpani: 1.22,
            varsayilan_kabuk: None,
            varsayilan_dizin: None,
            cok_satirli_yapistirma_onayi: true,
            yol_cubugu_goster: true,
            imlec_yanip_sonsun: true,
            kaydirma_gecmisi: 10_000,
            kenarlik_kalinligi: 6.0,
            gpu_arka_ucu: GpuArkaUcSecimi::DirectX12,
            sekme_kenarlik_rengi: SekmeKenarlikRengi::Firuze,
            terminal_zemin_rengi: None,
            terminal_zemin_opakligi: ZEMIN_OPAKLIGI_ENCOK,
            kopru_etkin: false,
            yazma_satiri: false,
            dikte_kipi: DikteKipi::Parcali,
            dikte_modeli: DikteModeli::Dogru,
            secince_kopyala: true,
            uygulama_sekmesi: UygulamaSekmesi::OneGecir,
            tepsi_simgesi: true,
            kapatinca_tepsiye: false,
            tek_pencere: true,
            sekmeleri_geri_ac: true,
            is_bildirimi: true,
            ozel_kabuklar: Vec::new(),
            kisayollar: KisayolAyarlari::default(),
        }
    }
}

impl Ayarlar {
    /// `%APPDATA%\kilim-ucbirim\ucbirim.toml` yolunu döndürür.
    pub fn dosya_yolu() -> Option<PathBuf> {
        let kok = if cfg!(windows) {
            std::env::var_os("APPDATA").map(PathBuf::from)
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        }?;
        Some(kok.join("kilim-ucbirim").join("ucbirim.toml"))
    }

    pub fn yukle_yoldan(yol: &Path) -> Result<Self, AyarHatasi> {
        if !yol.exists() {
            return Ok(Self::default());
        }
        let metin = std::fs::read_to_string(yol)?;
        let mut ayar: Self = toml::from_str(&metin).map_err(|e| AyarHatasi::Toml(e.to_string()))?;
        ayar.sinirlari_duzelt();
        Ok(ayar)
    }

    pub fn yukle() -> Self {
        Self::dosya_yolu()
            .and_then(|y| Self::yukle_yoldan(&y).ok())
            .unwrap_or_default()
    }

    pub fn kaydet(&self) -> Result<(), AyarHatasi> {
        let yol = Self::dosya_yolu().ok_or(AyarHatasi::DizinYok)?;
        self.kaydet_yola(&yol)
    }

    pub fn kaydet_yola(&self, yol: &Path) -> Result<(), AyarHatasi> {
        let metin = toml::to_string_pretty(self).map_err(|e| AyarHatasi::Toml(e.to_string()))?;
        atomik_yaz(yol, metin.as_bytes())?;
        Ok(())
    }

    /// Yalnız yazma satırı tercihini diske işler; Ayarlar penceresindeki kaydedilmemiş öteki
    /// değişiklikleri yazmaz, okunamayan dosyayı ezmez.
    pub fn yazma_satirini_kaydet(acik: bool) -> Result<(), AyarHatasi> {
        let yol = Self::dosya_yolu().ok_or(AyarHatasi::DizinYok)?;
        let mut kayitli = Self::yukle_yoldan(&yol)?;
        kayitli.yazma_satiri = acik;
        kayitli.kaydet_yola(&yol)
    }

    /// Yalnız sesle yazma seçimini diske işler; bkz. [`Self::yazma_satirini_kaydet`].
    pub fn dikteyi_kaydet(kip: DikteKipi, model: DikteModeli) -> Result<(), AyarHatasi> {
        let yol = Self::dosya_yolu().ok_or(AyarHatasi::DizinYok)?;
        let mut kayitli = Self::yukle_yoldan(&yol)?;
        kayitli.dikte_kipi = kip;
        kayitli.dikte_modeli = model;
        kayitli.kaydet_yola(&yol)
    }

    pub fn sinirlari_duzelt(&mut self) {
        self.yazi_boyutu = self.yazi_boyutu.clamp(8.0, 36.0);
        self.satir_yuksekligi_carpani = self.satir_yuksekligi_carpani.clamp(1.0, 1.8);
        self.kaydirma_gecmisi = self.kaydirma_gecmisi.clamp(500, 100_000);
        self.kenarlik_kalinligi = self.kenarlik_kalinligi.clamp(0.0, 32.0);
        self.terminal_zemin_opakligi = self
            .terminal_zemin_opakligi
            .clamp(ZEMIN_OPAKLIGI_ENAZ, ZEMIN_OPAKLIGI_ENCOK);
    }

    /// Zemin opaklığının `0..=255` alfa karşılığı (en yakına yuvarlar; 100 → 255, 50 → 128, 0 → 0).
    /// Alan aralık dışıysa önce sınıra çekilir.
    pub fn terminal_zemin_alfasi(&self) -> u8 {
        let yuzde = u16::from(
            self.terminal_zemin_opakligi
                .clamp(ZEMIN_OPAKLIGI_ENAZ, ZEMIN_OPAKLIGI_ENCOK),
        );
        ((yuzde * 255 + 50) / 100) as u8
    }

    /// Güvenli başlangıç dizini: asla `C:\Windows\System32` dönmez.
    /// Sıra: kullanıcının `varsayilan_dizin` ayarı → Masaüstü → Kullanıcı Profili.
    pub fn etkin_baslangic_dizini(&self) -> PathBuf {
        if let Some(ozel) = &self.varsayilan_dizin {
            let p = PathBuf::from(ozel);
            if p.is_dir() && !system32_mi(&p) {
                return p;
            }
        }
        if let Some(masaustu) = kullanici_masaustu()
            && masaustu.is_dir()
        {
            return masaustu;
        }
        if let Some(profil) = kullanici_ev_dizini()
            && profil.is_dir()
            && !system32_mi(&profil)
        {
            return profil;
        }
        std::env::temp_dir()
    }
}

/// Terminal dizin yer imleri; Ayarlar penceresindeki kaydedilmemiş değişikliklerden bağımsızdır.
#[derive(Default, Serialize, Deserialize)]
pub struct DizinYerImleri {
    pub dizinler: Vec<PathBuf>,
}

impl DizinYerImleri {
    fn dosya_yolu() -> Result<PathBuf, AyarHatasi> {
        Ayarlar::dosya_yolu()
            .map(|yol| yol.with_file_name("dizin-yer-imleri.toml"))
            .ok_or(AyarHatasi::DizinYok)
    }

    pub fn yukle() -> Result<Self, AyarHatasi> {
        Self::yukle_yoldan(&Self::dosya_yolu()?)
    }

    fn yukle_yoldan(yol: &Path) -> Result<Self, AyarHatasi> {
        match std::fs::read_to_string(yol) {
            Ok(metin) => toml::from_str(&metin).map_err(|e| AyarHatasi::Toml(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Değişikliği diskteki son listeye uygular; okunamayan listeyi ezmez.
    pub fn guncelle(yol: &Path, ekle: bool) -> Result<Self, AyarHatasi> {
        Self::guncelle_yoldan(&Self::dosya_yolu()?, yol, ekle)
    }

    fn guncelle_yoldan(dosya: &Path, yol: &Path, ekle: bool) -> Result<Self, AyarHatasi> {
        let mut liste = Self::yukle_yoldan(dosya)?;
        if ekle {
            if !liste.dizinler.iter().any(|p| p == yol) {
                liste.dizinler.push(yol.to_path_buf());
            }
        } else {
            liste.dizinler.retain(|p| p != yol);
        }
        let metin = toml::to_string_pretty(&liste).map_err(|e| AyarHatasi::Toml(e.to_string()))?;
        atomik_yaz(dosya, metin.as_bytes())?;
        Ok(liste)
    }
}

/// Yarım yazım korumalı atomik dosya yazımı: geçici `.tmp` dosyasına yazar ve `fs::rename` ile taşır.
pub fn atomik_yaz(yol: &Path, icerik: &[u8]) -> std::io::Result<()> {
    if let Some(ust) = yol.parent() {
        std::fs::create_dir_all(ust)?;
    }
    let gecici = yol.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&gecici, icerik)?;
    if let Err(hata) = std::fs::rename(&gecici, yol) {
        #[expect(
            clippy::let_underscore_must_use,
            reason = "asıl hata (rename) döndürülüyor; geçici dosya temizliği en iyi çabadır"
        )]
        let _ = std::fs::remove_file(&gecici);
        return Err(hata);
    }
    Ok(())
}

fn system32_mi(yol: &Path) -> bool {
    let s = yol.to_string_lossy().to_ascii_lowercase();
    s.contains("\\windows\\system32") || s.contains("/windows/system32")
}

fn kullanici_ev_dizini() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

fn kullanici_masaustu() -> Option<PathBuf> {
    kullanici_ev_dizini().map(|h| h.join("Desktop"))
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn eski_ayar_turkce_kalir_ve_ingilizce_kalici_olur() {
        let eski: Ayarlar = toml::from_str("yazi_tipi = 'İşler'").unwrap();
        assert_eq!(eski.arayuz_dili, ArayuzDili::Tr);
        let ingilizce = Ayarlar {
            arayuz_dili: ArayuzDili::En,
            ..eski
        };
        let toml = toml::to_string_pretty(&ingilizce).unwrap();
        assert!(toml.contains("arayuz_dili = \"en\""));
        let geri: Ayarlar = toml::from_str(&toml).unwrap();
        assert_eq!(geri.arayuz_dili, ArayuzDili::En);
        assert_eq!(geri.yazi_tipi, "İşler");
    }

    #[test]
    fn dizin_yer_imleri_kalicidir_ve_bozuk_dosya_ezilmez() {
        let dosya =
            std::env::temp_dir().join(format!("kilim-yer-imleri-{}.toml", std::process::id()));
        let dizin = std::env::temp_dir().join("İşler ve Şiir");
        assert!(
            DizinYerImleri::yukle_yoldan(&dosya)
                .unwrap()
                .dizinler
                .is_empty()
        );
        for _ in 0..2 {
            DizinYerImleri::guncelle_yoldan(&dosya, &dizin, true).unwrap();
        }
        assert_eq!(
            DizinYerImleri::yukle_yoldan(&dosya).unwrap().dizinler,
            std::slice::from_ref(&dizin)
        );
        DizinYerImleri::guncelle_yoldan(&dosya, &dizin, false).unwrap();
        assert!(
            DizinYerImleri::yukle_yoldan(&dosya)
                .unwrap()
                .dizinler
                .is_empty()
        );
        std::fs::write(&dosya, b"dizinler = [").unwrap();
        assert!(DizinYerImleri::guncelle_yoldan(&dosya, &dizin, true).is_err());
        assert_eq!(std::fs::read(&dosya).unwrap(), b"dizinler = [");
        std::fs::remove_file(dosya).unwrap();
    }

    #[test]
    fn toml_gidip_gelir_ve_atomik_yazilir() {
        let dir = std::env::temp_dir().join(format!("ucbirim-ayar-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let yol = dir.join("ucbirim.toml");

        let a = Ayarlar {
            yazi_boyutu: 15.0,
            cok_satirli_yapistirma_onayi: false,
            ..Default::default()
        };
        a.kaydet_yola(&yol).unwrap();

        let yuklenen = Ayarlar::yukle_yoldan(&yol).unwrap();
        assert_eq!(yuklenen, a);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sekme_kenarligi_eski_tomlda_firuze_ve_secim_kalici() {
        let eski: Ayarlar = toml::from_str("yazi_tipi = 'Cascadia Mono'")
            .expect("eski TOML eksik yeni alanla okunmalı");
        assert_eq!(eski.sekme_kenarlik_rengi, SekmeKenarlikRengi::Firuze);

        for renk in [SekmeKenarlikRengi::Firuze, SekmeKenarlikRengi::Akik] {
            let ayar = Ayarlar {
                sekme_kenarlik_rengi: renk,
                ..Default::default()
            };
            let metin = toml::to_string_pretty(&ayar).expect("sekme rengi yazılmalı");
            let cozulen: Ayarlar = toml::from_str(&metin).expect("sekme rengi okunmalı");
            assert_eq!(cozulen.sekme_kenarlik_rengi, renk);
        }
    }

    #[test]
    fn gpu_arka_ucu_toml_gidip_gelir() {
        for (secim, ad) in [
            (GpuArkaUcSecimi::DirectX12, "DirectX12"),
            (GpuArkaUcSecimi::VulkanOnceDirectX12, "VulkanOnceDirectX12"),
        ] {
            let ayar = Ayarlar {
                gpu_arka_ucu: secim,
                ..Default::default()
            };
            let metin = toml::to_string_pretty(&ayar).expect("TOML yazımı başarmalı");
            assert!(metin.contains(ad), "seri çıktıda `{ad}` bulunmalı: {metin}");
            let cozulen: Ayarlar = toml::from_str(&metin).expect("TOML çözümlemesi başarmalı");
            assert_eq!(cozulen.gpu_arka_ucu, secim);
        }

        let varsayilan: Ayarlar = toml::from_str("yazi_tipi = 'Cascadia Mono'")
            .expect("eksik alan varsayılanı kullanmalı");
        assert_eq!(varsayilan.gpu_arka_ucu, GpuArkaUcSecimi::DirectX12);
    }

    #[test]
    fn zemin_alanlari_varsayilani_tema_zemini_ve_tam_opaklik_olur() {
        let a = Ayarlar::default();
        assert_eq!(a.terminal_zemin_rengi, None);
        assert_eq!(a.terminal_zemin_opakligi, 100);
        assert_eq!(a.terminal_zemin_alfasi(), 255);

        // Eski (bu alanlardan önceki) TOML dosyası geriye uyumlu okunmalı.
        let eski: Ayarlar = toml::from_str(
            "yazi_tipi = 'Cascadia Mono'\nyazi_boyutu = 14.0\nkaydirma_gecmisi = 2000\n",
        )
        .expect("eski TOML okunmalı");
        assert_eq!(eski.terminal_zemin_rengi, None);
        assert_eq!(eski.terminal_zemin_opakligi, 100);
        assert_eq!(eski.yazi_boyutu, 14.0);

        // Yalnız opaklık verilirse renk tema varsayılanında kalır; yalnız renk verilirse opaklık 100 olur.
        let yalniz_opaklik: Ayarlar = toml::from_str("terminal_zemin_opakligi = 70").unwrap();
        assert_eq!(yalniz_opaklik.terminal_zemin_rengi, None);
        assert_eq!(yalniz_opaklik.terminal_zemin_opakligi, 70);
        let yalniz_renk: Ayarlar = toml::from_str("terminal_zemin_rengi = [1, 2, 3]").unwrap();
        assert_eq!(yalniz_renk.terminal_zemin_rengi, Some([1, 2, 3]));
        assert_eq!(yalniz_renk.terminal_zemin_opakligi, 100);
    }

    #[test]
    fn zemin_rengi_ve_opakligi_toml_gidip_gelir() {
        let dir = std::env::temp_dir().join(format!("ucbirim-zemin-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let yol = dir.join("ucbirim.toml");

        let a = Ayarlar {
            terminal_zemin_rengi: Some([0x00, 0x00, 0x00]),
            terminal_zemin_opakligi: 85,
            ..Default::default()
        };
        a.kaydet_yola(&yol).unwrap();

        let metin = std::fs::read_to_string(&yol).unwrap();
        assert!(
            metin.contains("terminal_zemin_rengi"),
            "seri çıktı: {metin}"
        );
        assert!(
            metin.contains("terminal_zemin_opakligi = 85"),
            "seri çıktı: {metin}"
        );

        let yuklenen = Ayarlar::yukle_yoldan(&yol).unwrap();
        assert_eq!(yuklenen, a);

        // `None` alanı yazımda atlanır ve geri okununca yine `None` olur.
        let varsayilan = Ayarlar::default();
        varsayilan.kaydet_yola(&yol).unwrap();
        assert_eq!(Ayarlar::yukle_yoldan(&yol).unwrap(), varsayilan);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zemin_opakligi_sinirlari_duzeltilir() {
        // Alan yüklemede (aralık dışı tamsayı dosyayı reddettirmez).
        let yuksek: Ayarlar = toml::from_str("terminal_zemin_opakligi = 300").unwrap();
        assert_eq!(yuksek.terminal_zemin_opakligi, 100);
        let negatif: Ayarlar = toml::from_str("terminal_zemin_opakligi = -7").unwrap();
        assert_eq!(negatif.terminal_zemin_opakligi, 0);

        // Bellekteki değer (ör. arayüzden gelen) `sinirlari_duzelt` ile sıkıştırılır.
        let mut a = Ayarlar {
            terminal_zemin_opakligi: 250,
            ..Default::default()
        };
        a.sinirlari_duzelt();
        assert_eq!(a.terminal_zemin_opakligi, 100);

        // Alfa türetimi sınır dışı değerde de taşmaz.
        let tasan = Ayarlar {
            terminal_zemin_opakligi: 255,
            ..Default::default()
        };
        assert_eq!(tasan.terminal_zemin_alfasi(), 255);
        for (yuzde, alfa) in [(0u8, 0u8), (50, 128), (100, 255)] {
            let ayar = Ayarlar {
                terminal_zemin_opakligi: yuzde,
                ..Default::default()
            };
            assert_eq!(ayar.terminal_zemin_alfasi(), alfa, "%{yuzde}");
        }
    }

    #[test]
    fn kopru_varsayilan_kapali_ve_toml_gidip_gelir() {
        // Güvenlik varsayılanı: köprü kendiliğinden açılmaz.
        assert!(!Ayarlar::default().kopru_etkin);
        let eski: Ayarlar = toml::from_str("yazi_tipi = 'Cascadia Mono'")
            .expect("eski TOML eksik yeni alanla okunmalı");
        assert!(!eski.kopru_etkin);

        let acik = Ayarlar {
            kopru_etkin: true,
            ..Default::default()
        };
        let metin = toml::to_string_pretty(&acik).expect("köprü ayarı yazılmalı");
        let geri: Ayarlar = toml::from_str(&metin).expect("köprü ayarı okunmalı");
        assert!(geri.kopru_etkin);
    }

    #[test]
    fn yazma_ve_tepsi_ayarlari_eski_dosyada_varsayilan_kalir_ve_gidip_gelir() {
        let eski: Ayarlar = toml::from_str("yazi_tipi = 'Cascadia Mono'").unwrap();
        assert!(!eski.yazma_satiri && eski.secince_kopyala);
        assert!(eski.tepsi_simgesi && !eski.kapatinca_tepsiye && eski.tek_pencere);
        assert_eq!(eski.uygulama_sekmesi, UygulamaSekmesi::OneGecir);
        assert_eq!(eski.dikte_kipi, DikteKipi::Parcali);
        assert_eq!(eski.dikte_modeli, DikteModeli::Dogru);

        let secili = Ayarlar {
            yazma_satiri: true,
            secince_kopyala: false,
            uygulama_sekmesi: UygulamaSekmesi::Gizli,
            dikte_kipi: DikteKipi::Toplu,
            dikte_modeli: DikteModeli::Hizli,
            kapatinca_tepsiye: true,
            ..Default::default()
        };
        let metin = toml::to_string_pretty(&secili).unwrap();
        assert!(metin.contains("uygulama_sekmesi = \"gizli\""));
        assert!(metin.contains("dikte_kipi = \"toplu\""));
        assert!(metin.contains("dikte_modeli = \"hizli\""));
        assert_eq!(toml::from_str::<Ayarlar>(&metin).unwrap(), secili);
    }

    #[test]
    fn baslangic_dizini_asla_system32_olmaz() {
        let a = Ayarlar {
            varsayilan_dizin: Some(r"C:\Windows\System32".into()),
            ..Default::default()
        };
        let d = a.etkin_baslangic_dizini();
        assert!(!system32_mi(&d));
    }
}
