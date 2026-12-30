//! Kapanışta açık olan sekmelerin kaydı (`sekmeler.toml`).

use crate::{AyarHatasi, Ayarlar, atomik_yaz};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// Tek bir bölme: hangi kabuk, hangi dizin, içinde hangi Claude Code oturumu.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KayitliBolme {
    pub kabuk: String,
    pub dizin: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claude: Option<String>,
    /// Çalışan kabuğun süreç numarası; Claude oturumu bununla bulunur, dosyaya yazılmaz.
    #[serde(skip)]
    pub pid: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tur", rename_all = "snake_case")]
pub enum KayitliDugum {
    Yaprak(KayitliBolme),
    Bol {
        yatay: bool,
        oran: f32,
        ilk: Box<KayitliDugum>,
        ikinci: Box<KayitliDugum>,
    },
}

impl KayitliDugum {
    /// Bölmeleri soldan sağa gezer.
    pub fn her_bolmede(&mut self, f: &mut impl FnMut(&mut KayitliBolme)) {
        match self {
            Self::Yaprak(b) => f(b),
            Self::Bol { ilk, ikinci, .. } => {
                ilk.her_bolmede(f);
                ikinci.her_bolmede(f);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KayitliSekme {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ozel_ad: Option<String>,
    /// Claude oturumu sürdürülene dek sekmede görünecek son başlık.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baslik: Option<String>,
    #[serde(default)]
    pub gizli: bool,
    /// Odaktaki bölmenin soldan sağa sırası.
    #[serde(default)]
    pub odak: usize,
    pub kok: KayitliDugum,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KayitliPencere {
    /// Etkin sekmenin görünür sekmeler içindeki sırası.
    pub etkin: usize,
    pub sekmeler: Vec<KayitliSekme>,
    /// Sekmelerin taşındığı öteki pencereler; onların kendi `ekler`i boştur.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ekler: Vec<KayitliPencere>,
}

#[derive(Default)]
struct Durum {
    son: Option<String>,
    bitti: bool,
}

/// Kaydın sahibi. Kilit dosyası sayesinde aynı anda yalnız bir pencere okur ve yazar.
pub struct SekmeDeposu {
    yol: PathBuf,
    _kilit: File,
    durum: Mutex<Durum>,
}

impl SekmeDeposu {
    /// Kaydı sahiplenip okur; başka bir pencere sahipse `None` döner.
    ///
    /// # Hatalar
    /// Dosya okunamaz ya da çözülemezse döner; bozuk kayıt ezilmez.
    pub fn ac() -> Result<Option<(Self, KayitliPencere)>, AyarHatasi> {
        let ayar = Ayarlar::dosya_yolu().ok_or(AyarHatasi::DizinYok)?;
        Self::ac_yoldan(&ayar.with_file_name("sekmeler.toml"))
    }

    fn ac_yoldan(yol: &Path) -> Result<Option<(Self, KayitliPencere)>, AyarHatasi> {
        if let Some(ust) = yol.parent() {
            std::fs::create_dir_all(ust)?;
        }
        let kilit = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(yol.with_extension("kilit"))?;
        match kilit.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(e)) => return Err(e.into()),
        }
        let kayit = match std::fs::read_to_string(yol) {
            Ok(m) => toml::from_str(&m).map_err(|e| AyarHatasi::Toml(e.to_string()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => KayitliPencere::default(),
            Err(e) => return Err(e.into()),
        };
        let depo = Self {
            yol: yol.to_path_buf(),
            _kilit: kilit,
            durum: Mutex::default(),
        };
        Ok(Some((depo, kayit)))
    }

    /// Kaydı değiştiyse yazar. `son` kapanış kaydıdır: ardından gelen yazmalar yok sayılır.
    ///
    /// # Hatalar
    /// Kayıt dosyaya yazılamazsa döner.
    pub fn yaz(&self, kayit: &KayitliPencere, son: bool) -> Result<(), AyarHatasi> {
        let metin = toml::to_string_pretty(kayit).map_err(|e| AyarHatasi::Toml(e.to_string()))?;
        let mut durum = self.durum.lock().unwrap_or_else(PoisonError::into_inner);
        if durum.bitti {
            return Ok(());
        }
        durum.bitti = son;
        if durum.son.as_ref() != Some(&metin) {
            atomik_yaz(&self.yol, metin.as_bytes())?;
            durum.son = Some(metin);
        }
        Ok(())
    }

    /// Diskteki son kaydı olduğu gibi bırakıp yazmayı bitirir.
    pub fn bitir(&self) {
        self.durum
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .bitti = true;
    }
}

#[cfg(test)]
mod sinama {
    use super::*;

    fn yaprak(dizin: &str, claude: Option<&str>) -> KayitliDugum {
        KayitliDugum::Yaprak(KayitliBolme {
            kabuk: "pwsh".into(),
            dizin: dizin.into(),
            claude: claude.map(Into::into),
            pid: None,
        })
    }

    #[test]
    fn kayit_gidip_gelir_tek_sahiplidir_ve_kapanistan_sonra_ezilmez() {
        let kok = std::env::temp_dir().join(format!("kilim-sekmeler-{}", std::process::id()));
        let yol = kok.join("sekmeler.toml");
        let (depo, bos) = SekmeDeposu::ac_yoldan(&yol).unwrap().unwrap();
        assert!(bos.sekmeler.is_empty());
        assert!(SekmeDeposu::ac_yoldan(&yol).unwrap().is_none());

        let ek = KayitliPencere {
            etkin: 0,
            sekmeler: vec![KayitliSekme {
                ozel_ad: None,
                baslik: Some("öteki".into()),
                gizli: false,
                odak: 0,
                kok: yaprak(r"C:\d", None),
            }],
            ekler: Vec::new(),
        };
        let kayit = KayitliPencere {
            ekler: vec![ek],
            etkin: 1,
            sekmeler: vec![KayitliSekme {
                ozel_ad: Some("iş".into()),
                baslik: None,
                gizli: false,
                odak: 1,
                kok: KayitliDugum::Bol {
                    yatay: true,
                    oran: 0.25,
                    ilk: Box::new(yaprak(r"C:\a b", None)),
                    ikinci: Box::new(yaprak(r"C:\c", Some("kimlik"))),
                },
            }],
        };
        depo.yaz(&kayit, true).unwrap();
        depo.yaz(&KayitliPencere::default(), true).unwrap();
        drop(depo);
        let (depo, okunan) = SekmeDeposu::ac_yoldan(&yol).unwrap().unwrap();
        assert_eq!(okunan, kayit);
        drop(depo);

        std::fs::write(&yol, "bozuk = [").unwrap();
        assert!(SekmeDeposu::ac_yoldan(&yol).is_err());
        assert_eq!(std::fs::read_to_string(&yol).unwrap(), "bozuk = [");
        std::fs::remove_dir_all(kok).unwrap();
    }
}
