//! CLI istemcisi: `kopru.json`ı okur, geri döngüye bağlanır ve el sıkışır.

use crate::jeton::KopruDosyasi;
use crate::protokol::{Istek, Yanit, satir_oku, satir_yaz};
use std::io::{BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum IstemciHatasi {
    #[error("köprü açık değil: `{0}` (Kilim Uçbirim'de Ayarlar → Komut köprüsü)")]
    KopruKapali(String),
    #[error("köprü dosyası okunamadı: {0}")]
    Dosya(#[from] std::io::Error),
    #[error("köprü jetonu reddedildi")]
    JetonReddedildi,
    #[error("köprü yanıtı çözülemedi: {0}")]
    BozukYanit(String),
}

/// Bağlı köprü istemcisi.
pub struct Istemci {
    akis: TcpStream,
    okuyucu: BufReader<TcpStream>,
}

impl Istemci {
    /// Köprü dosyasından bağlantı bilgisini okur, bağlanır ve jetonla el sıkışır.
    pub fn baglan() -> Result<Self, IstemciHatasi> {
        let dosya = KopruDosyasi::oku().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => IstemciHatasi::KopruKapali("kopru.json yok".into()),
            _ => IstemciHatasi::Dosya(e),
        })?;

        let adres = ("127.0.0.1", dosya.port)
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| IstemciHatasi::KopruKapali(format!("port {}", dosya.port)))?;

        let akis = TcpStream::connect_timeout(&adres, Duration::from_secs(5)).map_err(|e| {
            IstemciHatasi::KopruKapali(format!(
                "port {} açık değil ({e}); bir önceki oturum çökmüşse kopru.json bayat olabilir",
                dosya.port
            ))
        })?;
        akis.set_nodelay(true)?;
        // Zaman aşımı kurulamazsa yanıt gelmeyen köprüde sonsuza dek beklenirdi.
        akis.set_read_timeout(Some(Duration::from_secs(180)))?;

        let mut okuyucu = BufReader::new(akis.try_clone()?);
        {
            let mut yazici = &akis;
            yazici.write_all(dosya.jeton.as_bytes())?;
            yazici.write_all(b"\n")?;
            yazici.flush()?;
        }

        let el: Yanit =
            satir_oku(&mut okuyucu).map_err(|e| IstemciHatasi::BozukYanit(e.to_string()))?;
        if !el.tamam {
            return Err(IstemciHatasi::JetonReddedildi);
        }

        Ok(Self { akis, okuyucu })
    }

    /// Tek bir istek gönderir ve yanıtı döndürür.
    pub fn istek(&mut self, istek: &Istek) -> Result<Yanit, IstemciHatasi> {
        {
            let mut yazici = &self.akis;
            satir_yaz(&mut yazici, istek).map_err(|e| IstemciHatasi::BozukYanit(e.to_string()))?;
        }
        satir_oku(&mut self.okuyucu).map_err(|e| IstemciHatasi::BozukYanit(e.to_string()))
    }
}
