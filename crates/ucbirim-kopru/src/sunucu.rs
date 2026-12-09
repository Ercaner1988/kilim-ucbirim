//! Yerel köprü sunucusu: geri döngüde dinler, jetonla el sıkışır, isteği işleyiciye verir.
//!
//! Sunucu `127.0.0.1` üzerinde rastgele bir bağlantı noktasına bağlanır ve portu
//! jetonla birlikte `kopru.json` dosyasına yazar. Durdurulduğunda dosyayı yalnız
//! kendi süreç kimliği yazılıysa siler (başka bir örnek onu ezmiş olabilir).

use crate::jeton::{KopruDosyasi, jeton_uret};
use crate::protokol::{Istek, Yanit, satir_oku, satir_yaz};
use std::io::{BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SunucuHatasi {
    #[error("köprü bağlantı noktası açılamadı: {0}")]
    Baglanamadi(#[from] std::io::Error),
}

/// Köprü isteklerini karşılayan uygulama tarafı.
///
/// `isle` sunucunun bağlantı iş parçacığında çağrılır; arayüz iş parçacığına
/// dokunmamalıdır. Yavaş işler (buyruk çalıştırma) burada beklenir, arayüz
/// bundan etkilenmez.
pub trait Isleyici: Send + Sync + 'static {
    fn isle(&self, istek: &Istek) -> Yanit;
}

/// Çalışan köprü sunucusu; düşürüldüğünde dinlemeyi bırakır.
pub struct Sunucu {
    port: u16,
    durdur: Arc<AtomicBool>,
    dinleyici_ip: Option<JoinHandle<()>>,
}

impl Sunucu {
    /// Sunucuyu başlatır ve bağlantı bilgisini `kopru.json`a yazar.
    pub fn baslat(isleyici: Arc<dyn Isleyici>) -> Result<Self, SunucuHatasi> {
        let dinleyici = TcpListener::bind(("127.0.0.1", 0))?;
        dinleyici.set_nonblocking(true)?;
        let port = dinleyici.local_addr()?.port();
        let jeton = jeton_uret();

        KopruDosyasi {
            port,
            jeton: jeton.clone(),
            pid: std::process::id(),
        }
        .yaz()?;

        let durdur = Arc::new(AtomicBool::new(false));
        let durdur_kopya = durdur.clone();
        let isleyici_kopya = isleyici.clone();

        let ip = std::thread::Builder::new()
            .name("kilim-kopru".into())
            .spawn(move || {
                while !durdur_kopya.load(Ordering::Acquire) {
                    match dinleyici.accept() {
                        Ok((akis, _)) => {
                            let isleyici = isleyici_kopya.clone();
                            let jeton = jeton.clone();
                            #[expect(
                                clippy::let_underscore_must_use,
                                reason = "başlatılamazsa akış kapanışla düşer; istemci bağlantı hatası alır"
                            )]
                            let _ = std::thread::Builder::new()
                                .name("kilim-kopru-istemci".into())
                                .spawn(move || baglantiyi_isle(akis, &jeton, isleyici.as_ref()));
                        }
                        Err(e)
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::WouldBlock
                                    | std::io::ErrorKind::ConnectionAborted
                                    | std::io::ErrorKind::ConnectionReset
                                    | std::io::ErrorKind::Interrupted
                                    | std::io::ErrorKind::TimedOut
                            ) =>
                        {
                            // Windows geri döngüde `accept` ara sıra bu geçici hataları
                            // döndürür; dinleyiciyi kapatmak yerine kısa bekleyip süreriz.
                            std::thread::sleep(Duration::from_millis(40));
                        }
                        Err(_) => break,
                    }
                }
            })?;

        Ok(Self {
            port,
            durdur,
            dinleyici_ip: Some(ip),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for Sunucu {
    fn drop(&mut self) {
        self.durdur.store(true, Ordering::Release);
        if let Some(ip) = self.dinleyici_ip.take() {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "dinleyici panikle bitse de sunucu kapanıyor; bildirilecek yer yok"
            )]
            let _ = ip.join();
        }
        // Bayat dosyayı yalnız bize aitse sil.
        if KopruDosyasi::oku().is_ok_and(|d| d.pid == std::process::id() && d.port == self.port) {
            KopruDosyasi::sil();
        }
    }
}

fn baglantiyi_isle(akis: TcpStream, jeton: &str, isleyici: &dyn Isleyici) {
    // Windows'ta `accept()` ile gelen soket, dinleyicinin non-blocking bayrağını
    // devralır; bu yüzden istek okuması anında `WouldBlock` dönüp bağlantı
    // kapanıyordu (istemci tarafta `10053`). Açıkça bloklamaya alınır. Kurulamazsa
    // bağlantıyı bırak: zaman aşımı olmayan soket iş parçacığını süresiz bekletebilir.
    if soketi_hazirla(&akis).is_err() {
        return;
    }

    let mut okuyucu = match akis.try_clone() {
        Ok(a) => BufReader::new(a),
        Err(_) => return,
    };
    let mut yazici = &akis;

    let mut gelen_jeton = String::new();
    {
        use std::io::BufRead;
        if okuyucu.read_line(&mut gelen_jeton).is_err() {
            return;
        }
    }
    let gelen_jeton = gelen_jeton.trim_end();
    if !sabit_sureli_esit(gelen_jeton, jeton) {
        #[expect(
            clippy::let_underscore_must_use,
            reason = "jeton yanlışsa bağlantı her durumda kapanır; ret iletisi en iyi çabadır"
        )]
        let _ = satir_yaz(&mut yazici, &Yanit::hata("jeton eşleşmedi"));
        return;
    }
    if satir_yaz(&mut yazici, &Yanit::tamam()).is_err() {
        return;
    }

    while let Ok(istek) = satir_oku::<Istek>(&mut okuyucu) {
        let yanit = isleyici.isle(&istek);
        if satir_yaz(&mut yazici, &yanit).is_err() {
            break;
        }
    }
    #[expect(
        clippy::let_underscore_must_use,
        reason = "bağlantı kapanıyor; son boşaltmanın hatasını alacak kimse yok"
    )]
    let _ = yazici.flush();
}

fn soketi_hazirla(akis: &TcpStream) -> std::io::Result<()> {
    akis.set_nonblocking(false)?;
    akis.set_nodelay(true)?;
    akis.set_read_timeout(Some(Duration::from_secs(15)))?;
    akis.set_write_timeout(Some(Duration::from_secs(180)))
}

/// Uzunluk sızdırmayan sabit süreli karşılaştırma.
fn sabit_sureli_esit(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut fark = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        fark |= x ^ y;
    }
    fark == 0
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::protokol::{Sinirlar, satir_oku as oku, satir_yaz as yaz};
    use std::io::BufReader;

    struct Yalanci;

    impl Isleyici for Yalanci {
        fn isle(&self, istek: &Istek) -> Yanit {
            match istek {
                Istek::Ping => Yanit::tamam().ciktiyla("pong".into(), 0),
                Istek::Calistir { buyruk, .. } => {
                    Yanit::tamam().ciktiyla(format!("çalıştı: {buyruk}"), 7)
                }
                _ => Yanit::hata("desteklenmiyor"),
            }
        }
    }

    fn bagli_istemci(port: u16, jeton: &str) -> (TcpStream, BufReader<TcpStream>) {
        let akis = TcpStream::connect(("127.0.0.1", port)).unwrap();
        akis.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut okuyucu = BufReader::new(akis.try_clone().unwrap());
        let mut yazici = &akis;
        yazici.write_all(jeton.as_bytes()).unwrap();
        yazici.write_all(b"\n").unwrap();
        yazici.flush().unwrap();
        let el: Yanit = oku(&mut okuyucu).unwrap();
        assert!(el.tamam, "el sıkışma başarısız: {:?}", el.hata);
        (akis, okuyucu)
    }

    /// `kopru.json` süreç genelinde tek dosyadır; paralel koşan sınamalar birbirinin
    /// bağlantı bilgisini ezmesin diye dosyaya dokunan sınamalar bu kilitle sıraya girer.
    fn dosya_kilidi() -> std::sync::MutexGuard<'static, ()> {
        static KILIT: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
        KILIT
            .get_or_init(|| std::sync::Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn jetonlu_istek_yanit_dongusu_calisir() {
        let _kilit = dosya_kilidi();
        let sunucu = Sunucu::baslat(Arc::new(Yalanci)).unwrap();
        let dosya = KopruDosyasi::oku().unwrap();
        assert_eq!(dosya.port, sunucu.port());
        assert_eq!(dosya.pid, std::process::id());

        let (akis, mut okuyucu) = bagli_istemci(sunucu.port(), &dosya.jeton);
        let mut yazici = &akis;
        yaz(
            &mut yazici,
            &Istek::Calistir {
                bolme: 1,
                buyruk: "echo ğ".into(),
                sinirlar: Sinirlar::default(),
            },
        )
        .unwrap();
        let yanit: Yanit = oku(&mut okuyucu).unwrap();
        assert!(yanit.tamam);
        assert_eq!(yanit.cikti.as_deref(), Some("çalıştı: echo ğ"));
        assert_eq!(yanit.sonraki_bas, Some(7));
        drop(sunucu);
        assert!(
            KopruDosyasi::oku().is_err(),
            "sunucu düşünce köprü dosyası silinmeli"
        );
    }

    #[test]
    fn yanlis_jeton_reddedilir() {
        let _kilit = dosya_kilidi();
        let sunucu = Sunucu::baslat(Arc::new(Yalanci)).unwrap();
        let akis = TcpStream::connect(("127.0.0.1", sunucu.port())).unwrap();
        akis.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut okuyucu = BufReader::new(akis.try_clone().unwrap());
        let mut yazici = &akis;
        yazici.write_all(b"yanlis-jeton\n").unwrap();
        yazici.flush().unwrap();
        let yanit: Yanit = oku(&mut okuyucu).unwrap();
        assert!(!yanit.tamam);
        assert!(yanit.hata.is_some());
    }

    #[test]
    fn sabit_sureli_karsilastirma_dogru() {
        assert!(sabit_sureli_esit("abc", "abc"));
        assert!(!sabit_sureli_esit("abc", "abd"));
        assert!(!sabit_sureli_esit("abc", "ab"));
        assert!(!sabit_sureli_esit("", "a"));
        assert!(sabit_sureli_esit("", ""));
    }
}
