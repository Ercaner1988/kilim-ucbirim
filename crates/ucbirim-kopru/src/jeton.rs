//! Köprü jetonu ve bağlantı dosyası.
//!
//! Sunucu her açılışta yeni bir jeton üretir ve `%APPDATA%\kilim-ucbirim\kopru.json`
//! dosyasına yazar. CLI istemcisi bu dosyadan bağlantı noktasını ve jetonu okur.
//!
//! Jeton bir yetki sınırı değildir (bağlanan istemci kabukta zaten kullanıcının
//! yetkileriyle çalışır); aynı makinedeki başka süreçlerin kazara bağlanmasını
//! engelleyen bir el sıkışma değeridir.

use serde::{Deserialize, Serialize};
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::path::PathBuf;

/// `kopru.json` içeriği.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KopruDosyasi {
    /// Sunucunun dinlediği geri döngü bağlantı noktası.
    pub port: u16,
    /// El sıkışma jetonu (64 onaltılık karakter).
    pub jeton: String,
    /// Sunucuyu çalıştıran süreç kimliği (bayat dosya ayıklamak için).
    pub pid: u32,
}

/// `%APPDATA%\kilim-ucbirim\kopru.json` yolu.
pub fn kopru_dosya_yolu() -> Option<PathBuf> {
    let kok = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }?;
    Some(kok.join("kilim-ucbirim").join("kopru.json"))
}

/// İşletim sisteminin tohumladığı `RandomState` anahtarlarıyla 32 baytlık jeton üretir.
///
/// `RandomState` tohumunu işletim sisteminden alır; anahtarlı karmayı farklı
/// girdilerle çağırmak tahmin edilemez, tekrar etmeyen 32 bayt verir.
pub fn jeton_uret() -> String {
    let durum = RandomState::new();
    let pid = u64::from(std::process::id());
    let mut jeton = String::with_capacity(64);
    for i in 0..4u64 {
        let parca = durum.hash_one((pid, i, "kilim-kopru"));
        jeton.push_str(&format!("{parca:016x}"));
    }
    jeton
}

impl KopruDosyasi {
    /// Dosyayı atomik yazar (`%.tmp` + `rename`).
    pub fn yaz(&self) -> std::io::Result<()> {
        let yol = kopru_dosya_yolu().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "yapılandırma dizini yok")
        })?;
        let metin = serde_json::to_vec_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        if let Some(ust) = yol.parent() {
            std::fs::create_dir_all(ust)?;
        }
        let gecici = yol.with_extension(format!("tmp.{}", std::process::id()));
        std::fs::write(&gecici, &metin)?;
        if let Err(hata) = std::fs::rename(&gecici, &yol) {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "asıl hata (rename) döndürülüyor; geçici dosya temizliği en iyi çabadır"
            )]
            let _ = std::fs::remove_file(&gecici);
            return Err(hata);
        }
        Ok(())
    }

    /// Dosyayı okur; yoksa `NotFound` döner.
    pub fn oku() -> std::io::Result<Self> {
        let yol = kopru_dosya_yolu().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "yapılandırma dizini yok")
        })?;
        let metin = std::fs::read_to_string(yol)?;
        serde_json::from_str(&metin)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    /// Dosyayı siler (yoksa sessiz geçer).
    pub fn sil() {
        if let Some(yol) = kopru_dosya_yolu() {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "belgelenmiş davranış: dosya yoksa ya da silinemezse sessiz geçilir"
            )]
            let _ = std::fs::remove_file(yol);
        }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn jeton_64_onaltilik_karakter_ve_tekrar_etmez() {
        let a = jeton_uret();
        let b = jeton_uret();
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b, "iki jeton aynı olmamalı");
    }

    #[test]
    fn dosya_yolu_kullanici_yapilandirmasinda() {
        let yol = kopru_dosya_yolu().expect("yapılandırma dizini bulunmalı");
        assert!(yol.ends_with("kilim-ucbirim/kopru.json"));
    }

    #[test]
    fn dosya_json_gidip_gelir() {
        let d = KopruDosyasi {
            port: 51_234,
            jeton: "a".repeat(64),
            pid: 4321,
        };
        let metin = serde_json::to_string(&d).unwrap();
        let geri: KopruDosyasi = serde_json::from_str(&metin).unwrap();
        assert_eq!(geri, d);
    }
}
