//! `ucbirim-ayar`: TOML yapılandırması, başlangıç dizini kuralı (`System32` yasağı) ve
//! atomik dosya kalıcılığı.

pub mod kisayol;
pub mod profil;

pub use kisayol::{Eylem, KisayolAyarlari, TusBirlesimi};
pub use profil::OzelKabuk;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ayarlar {
    pub yazi_tipi: String,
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
    pub ozel_kabuklar: Vec<OzelKabuk>,
    pub kisayollar: KisayolAyarlari,
}

impl Default for Ayarlar {
    fn default() -> Self {
        Self {
            yazi_tipi: "Cascadia Mono".into(),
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

    pub fn sinirlari_duzelt(&mut self) {
        self.yazi_boyutu = self.yazi_boyutu.clamp(8.0, 36.0);
        self.satir_yuksekligi_carpani = self.satir_yuksekligi_carpani.clamp(1.0, 1.8);
        self.kaydirma_gecmisi = self.kaydirma_gecmisi.clamp(500, 100_000);
        self.kenarlik_kalinligi = self.kenarlik_kalinligi.clamp(0.0, 32.0);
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

/// Yarım yazım korumalı atomik dosya yazımı: geçici `.tmp` dosyasına yazar ve `fs::rename` ile taşır.
pub fn atomik_yaz(yol: &Path, icerik: &[u8]) -> std::io::Result<()> {
    if let Some(ust) = yol.parent() {
        std::fs::create_dir_all(ust)?;
    }
    let gecici = yol.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&gecici, icerik)?;
    if let Err(hata) = std::fs::rename(&gecici, yol) {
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
    fn baslangic_dizini_asla_system32_olmaz() {
        let a = Ayarlar {
            varsayilan_dizin: Some(r"C:\Windows\System32".into()),
            ..Default::default()
        };
        let d = a.etkin_baslangic_dizini();
        assert!(!system32_mi(&d));
    }
}
