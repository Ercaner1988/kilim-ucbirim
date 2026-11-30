//! Köprü istek/yanıt türleri ve satır başına JSON çerçeveleme.
//!
//! Her mesaj tek satır JSON'dur (satır sonu `\n`). Böylece protokol hem akış
//! üzerinde sınır kontrolü yapabilir hem de tel üzerinde insan tarafından
//! okunabilir kalır.

use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, Write};

/// Tek bir komutun süre ve boyut sınırları.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sinirlar {
    /// Komutun toplam bekleme süresi (ms).
    pub zaman_asimi_ms: u32,
    /// Çıktıdan döndürülecek en çok bayt.
    pub en_cok_bayt: usize,
    /// Yeni çıktı gelmeyince komutun bittiği sayıldığı sessizlik (ms).
    pub sessizlik_ms: u32,
}

impl Sinirlar {
    pub const EN_COK_ZAMAN_ASIMI_MS: u32 = 120_000;
    pub const EN_COK_BAYT: usize = 256 * 1024;
    pub const EN_COK_SESSIZLIK_MS: u32 = 5_000;
    pub const EN_AZ_ZAMAN_ASIMI_MS: u32 = 200;

    /// İstemciden gelen değerleri güvenli aralığa sıkıştırır.
    pub fn sinirla(self) -> Self {
        Self {
            zaman_asimi_ms: self
                .zaman_asimi_ms
                .clamp(Self::EN_AZ_ZAMAN_ASIMI_MS, Self::EN_COK_ZAMAN_ASIMI_MS),
            en_cok_bayt: self.en_cok_bayt.clamp(1, Self::EN_COK_BAYT),
            sessizlik_ms: self.sessizlik_ms.clamp(50, Self::EN_COK_SESSIZLIK_MS),
        }
    }
}

impl Default for Sinirlar {
    fn default() -> Self {
        Self {
            zaman_asimi_ms: 30_000,
            en_cok_bayt: 64 * 1024,
            sessizlik_ms: 350,
        }
    }
}

/// Bir bölmenin (sekme yaprağının) köprüye görünen özeti.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OturumBilgisi {
    pub bolme: u64,
    pub baslik: String,
    pub calisma_dizini: String,
    pub kapandi: bool,
}

/// İstemciden sunucuya giden istek.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Istek {
    /// Bağlantı ve jeton sınaması.
    Ping,
    /// Açık bölmeleri listeler.
    Liste,
    /// Bölmede buyruk çalıştırır ve çıktısını döndürür.
    Calistir {
        bolme: u64,
        buyruk: String,
        sinirlar: Sinirlar,
    },
    /// Bölmeye ham metin yazar (satır sonu eklenmez).
    Yaz { bolme: u64, metin: String },
    /// Bölmenin global `bas` ofsetinden sonraki çıktısını döndürür.
    Oku {
        bolme: u64,
        bas: u64,
        en_cok_bayt: usize,
    },
}

/// Sunucudan istemciye giden yanıt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Yanit {
    pub tamam: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hata: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cikti: Option<String>,
    /// Dönen `cikti`'nin bittiği global ofset; sonraki `Oku` çağrısına `bas` olarak verilir.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sonraki_bas: Option<u64>,
    /// Komut zaman aşımına uğradıysa `true` (çıktı yine de döner).
    #[serde(default)]
    pub kesildi: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub oturumlar: Vec<OturumBilgisi>,
}

impl Yanit {
    pub fn tamam() -> Self {
        Self {
            tamam: true,
            hata: None,
            cikti: None,
            sonraki_bas: None,
            kesildi: false,
            oturumlar: Vec::new(),
        }
    }

    pub fn hata(mesaj: impl Into<String>) -> Self {
        Self {
            tamam: false,
            hata: Some(mesaj.into()),
            cikti: None,
            sonraki_bas: None,
            kesildi: false,
            oturumlar: Vec::new(),
        }
    }

    pub fn ciktiyla(mut self, metin: String, sonraki_bas: u64) -> Self {
        self.cikti = Some(metin);
        self.sonraki_bas = Some(sonraki_bas);
        self
    }
}

/// Tek satır JSON yazar.
pub fn satir_yaz<T: Serialize>(yazici: &mut impl Write, deger: &T) -> io::Result<()> {
    let metin =
        serde_json::to_string(deger).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    yazici.write_all(metin.as_bytes())?;
    yazici.write_all(b"\n")?;
    yazici.flush()
}

/// Tek satır JSON okur. Boş satır `UnexpectedEof` döndürür.
pub fn satir_oku<T: for<'d> Deserialize<'d>>(okuyucu: &mut impl BufRead) -> io::Result<T> {
    let mut satir = String::new();
    let n = okuyucu.read_line(&mut satir)?;
    if n == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "köprü bağlantısı kapandı",
        ));
    }
    serde_json::from_str(satir.trim_end())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn sinirlar_ust_siniri_asamaz() {
        let s = Sinirlar {
            zaman_asimi_ms: 10_000_000,
            en_cok_bayt: usize::MAX,
            sessizlik_ms: 99_999,
        }
        .sinirla();
        assert_eq!(s.zaman_asimi_ms, Sinirlar::EN_COK_ZAMAN_ASIMI_MS);
        assert_eq!(s.en_cok_bayt, Sinirlar::EN_COK_BAYT);
        assert_eq!(s.sessizlik_ms, Sinirlar::EN_COK_SESSIZLIK_MS);
    }

    #[test]
    fn sinirlar_alt_sinirin_altina_inemez() {
        let s = Sinirlar {
            zaman_asimi_ms: 0,
            en_cok_bayt: 0,
            sessizlik_ms: 0,
        }
        .sinirla();
        assert_eq!(s.zaman_asimi_ms, Sinirlar::EN_AZ_ZAMAN_ASIMI_MS);
        assert_eq!(s.en_cok_bayt, 1);
        assert_eq!(s.sessizlik_ms, 50);
    }

    #[test]
    fn istek_ve_yanit_satirda_gidip_gelir() {
        let istek = Istek::Calistir {
            bolme: 7,
            buyruk: "git --no-optional-locks status --short".into(),
            sinirlar: Sinirlar::default(),
        };
        let mut tampon: Vec<u8> = Vec::new();
        satir_yaz(&mut tampon, &istek).unwrap();
        assert_eq!(tampon.iter().filter(|b| **b == b'\n').count(), 1);
        let geri: Istek = satir_oku(&mut &tampon[..]).unwrap();
        assert_eq!(geri, istek);

        let yanit = Yanit::tamam().ciktiyla("Şiğ ıİ".into(), 42);
        let mut tampon: Vec<u8> = Vec::new();
        satir_yaz(&mut tampon, &yanit).unwrap();
        let geri: Yanit = satir_oku(&mut &tampon[..]).unwrap();
        assert_eq!(geri.cikti.as_deref(), Some("Şiğ ıİ"));
        assert_eq!(geri.sonraki_bas, Some(42));
        assert!(geri.tamam);
    }

    #[test]
    fn bos_akis_hatali_okunur() {
        let hata = satir_oku::<Istek>(&mut &b""[..]).unwrap_err();
        assert_eq!(hata.kind(), std::io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn bozuk_json_veri_hatasi_dondurur() {
        let hata = satir_oku::<Istek>(&mut &b"{bozuk}\n"[..]).unwrap_err();
        assert_eq!(hata.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn hata_yaniti_tamam_degildir() {
        let y = Yanit::hata("bölme yok");
        assert!(!y.tamam);
        assert_eq!(y.hata.as_deref(), Some("bölme yok"));
    }
}
