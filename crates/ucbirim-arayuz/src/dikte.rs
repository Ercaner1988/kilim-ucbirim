//! Yazma satırına sesle yazma. Mikrofon burada dinlenir; söz bu bilgisayarda çalışan whisper.cpp
//! sunucusunda yazıya çevrilir. Ses diske yazılmaz ve bilgisayardan çıkmaz.
//!
//! Motor ve model Kilim'le gelmez: `%LOCALAPPDATA%\kilim-ucbirim\dikte` içinde
//! `whisper-server.exe` ve `model.bin` aranır.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use parking_lot::Mutex;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};
use ucbirim_ayar::ArayuzDili;

/// Whisper'ın beklediği örnekleme hızı.
const HIZ: u32 = 16_000;
/// Unutulan mikrofon sonsuza dek dinlemesin.
const EN_UZUN: Duration = Duration::from_secs(5 * 60);
const EN_KISA: Duration = Duration::from_millis(400);
/// Bundan sessiz kayıtta söz yoktur; whisper sessizliğe metin uydurabilir.
const SESSIZLIK: f32 = 0.01;
/// Model belleği tutar (yaklaşık 0,8 GB); bu kadar kullanılmazsa sunucu kapanır.
const BOSTA_KAPAT: Duration = Duration::from_secs(6 * 60);
const ACILIS_SINIRI: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub(crate) enum DikteHatasi {
    KurulumYok(PathBuf),
    MikrofonYok,
    Mikrofon(String),
    SesYok,
    Motor(String),
}

impl DikteHatasi {
    pub(crate) fn metin(&self, dil: ArayuzDili) -> String {
        match self {
            Self::KurulumYok(yol) => format!(
                "{}: {}",
                dil.metin(
                    "Sesle yazma kurulu değil, dosya yok",
                    "Dictation is not installed, missing file"
                ),
                yol.display()
            ),
            Self::MikrofonYok => dil
                .metin("Mikrofon bulunamadı", "No microphone found")
                .to_owned(),
            Self::Mikrofon(e) => format!(
                "{}: {e}",
                dil.metin(
                    "Mikrofon açılamadı (Windows gizlilik ayarına da bakın)",
                    "Cannot open the microphone (check Windows privacy settings)"
                )
            ),
            Self::SesYok => dil
                .metin(
                    "Ses duyulmadı; mikrofonu denetleyin",
                    "Heard nothing; check the microphone",
                )
                .to_owned(),
            Self::Motor(e) => format!(
                "{}: {e}",
                dil.metin("Söz yazıya çevrilemedi", "Cannot transcribe the speech")
            ),
        }
    }
}

#[derive(Default)]
struct Kayit {
    ornekler: Vec<f32>,
    hata: Option<String>,
}

#[derive(Default)]
enum Durum {
    #[default]
    Bos,
    Dinliyor {
        /// Düşürülünce mikrofon kapanır.
        akis: cpal::Stream,
        kayit: Arc<Mutex<Kayit>>,
        hiz: u32,
        bas: Instant,
    },
    Yaziyor(Receiver<Result<String, DikteHatasi>>),
}

#[derive(Default)]
pub(crate) struct Dikte {
    durum: Durum,
}

/// Düğmenin göstereceği durum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gorunum {
    Bos,
    Dinliyor(Duration),
    Yaziyor,
}

impl Dikte {
    pub(crate) fn gorunum(&self) -> Gorunum {
        match &self.durum {
            Durum::Bos => Gorunum::Bos,
            Durum::Dinliyor { bas, .. } => Gorunum::Dinliyor(bas.elapsed()),
            Durum::Yaziyor(_) => Gorunum::Yaziyor,
        }
    }

    /// Boştaysa dinlemeye başlar, dinliyorsa bitirip yazıya çevirir. Çevirirken bir şey yapmaz.
    pub(crate) fn degistir(&mut self, dil: ArayuzDili) -> Result<(), DikteHatasi> {
        match std::mem::take(&mut self.durum) {
            Durum::Bos => {
                // Model konuşma sürerken yüklensin; bitince beklenmesin.
                sunucuyu_hazirla(&dikte_klasoru())?;
                self.durum = dinle()?;
            }
            Durum::Dinliyor {
                akis,
                kayit,
                hiz,
                bas,
            } => {
                drop(akis);
                let sure = bas.elapsed();
                let kayit = std::mem::take(&mut *kayit.lock());
                if let Some(e) = kayit.hata {
                    return Err(DikteHatasi::Mikrofon(e));
                }
                // Yanlışlıkla iki kez basıldı.
                if sure < EN_KISA {
                    return Ok(());
                }
                if !ses_var_mi(&kayit.ornekler) {
                    return Err(DikteHatasi::SesYok);
                }
                let (gonder, al) = channel();
                std::thread::spawn(move || {
                    let sonuc = yaziya_cevir(&kayit.ornekler, hiz, dil);
                    // Alıcı yoksa kullanıcı vazgeçmiştir; metin atılır.
                    drop(gonder.send(sonuc));
                });
                self.durum = Durum::Yaziyor(al);
            }
            yaziyor @ Durum::Yaziyor(_) => self.durum = yaziyor,
        }
        Ok(())
    }

    /// Kaydı ya da süren çeviriyi atar; bir şey atıldıysa `true`.
    pub(crate) fn vazgec(&mut self) -> bool {
        !matches!(std::mem::take(&mut self.durum), Durum::Bos)
    }

    /// Her karede çağrılır: süresi dolan kaydı bitirir, hazır metni bir kez verir.
    pub(crate) fn sonuc(&mut self, dil: ArayuzDili) -> Option<Result<String, DikteHatasi>> {
        match &self.durum {
            Durum::Bos => None,
            Durum::Dinliyor { bas, kayit, .. } => {
                if bas.elapsed() < EN_UZUN && kayit.lock().hata.is_none() {
                    return None;
                }
                self.degistir(dil).err().map(Err)
            }
            Durum::Yaziyor(al) => {
                let sonuc = match al.try_recv() {
                    Ok(sonuc) => sonuc,
                    Err(TryRecvError::Empty) => return None,
                    Err(TryRecvError::Disconnected) => {
                        Err(DikteHatasi::Motor("iş parçacığı bitti".into()))
                    }
                };
                self.durum = Durum::Bos;
                Some(sonuc)
            }
        }
    }
}

fn dikte_klasoru() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("kilim-ucbirim")
        .join("dikte")
}

fn dinle() -> Result<Durum, DikteHatasi> {
    let hata = |e: cpal::Error| DikteHatasi::Mikrofon(e.to_string());
    let aygit = cpal::default_host()
        .default_input_device()
        .ok_or(DikteHatasi::MikrofonYok)?;
    let ayar = aygit.default_input_config().map_err(hata)?;
    let kayit = Arc::new(Mutex::new(Kayit::default()));
    let akis = match ayar.sample_format() {
        SampleFormat::F32 => akis_kur::<f32>(&aygit, &ayar, &kayit),
        SampleFormat::I16 => akis_kur::<i16>(&aygit, &ayar, &kayit),
        SampleFormat::I32 => akis_kur::<i32>(&aygit, &ayar, &kayit),
        bicim => return Err(DikteHatasi::Mikrofon(bicim.to_string())),
    }
    .map_err(hata)?;
    akis.play().map_err(hata)?;
    Ok(Durum::Dinliyor {
        akis,
        kayit,
        hiz: ayar.sample_rate(),
        bas: Instant::now(),
    })
}

fn akis_kur<T>(
    aygit: &cpal::Device,
    ayar: &cpal::SupportedStreamConfig,
    kayit: &Arc<Mutex<Kayit>>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let kanal = usize::from(ayar.channels()).max(1);
    let en_cok = ayar.sample_rate() as usize * EN_UZUN.as_secs() as usize;
    let (yazilan, hatali) = (Arc::clone(kayit), Arc::clone(kayit));
    aygit.build_input_stream(
        (*ayar).into(),
        move |veri: &[T], _: &_| {
            let mut k = yazilan.lock();
            if k.ornekler.len() < en_cok {
                k.ornekler.extend(veri.chunks_exact(kanal).map(|kare| {
                    kare.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / kanal as f32
                }));
            }
        },
        move |e: cpal::Error| {
            use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
            // Bunlarda kayıt sürer; ötekilerde mikrofon gitmiştir.
            if !matches!(e.kind(), DeviceChanged | RealtimeDenied | Xrun) {
                hatali.lock().hata = Some(e.to_string());
            }
        },
        None,
    )
}

fn ses_var_mi(ornekler: &[f32]) -> bool {
    ornekler.iter().any(|s| s.abs() >= SESSIZLIK)
}

/// 16 kHz, tek kanallı, 16 bitlik WAV. Hız düşürülürken aradaki örneklerin ortalaması alınır.
fn wav(ornekler: &[f32], hiz: u32) -> Vec<u8> {
    let adet = (ornekler.len() as u64 * u64::from(HIZ) / u64::from(hiz.max(1))) as usize;
    let yer = |i: usize| (i as u64 * u64::from(hiz) / u64::from(HIZ)) as usize;
    let boy = (adet * 2) as u32;
    let mut cikti = Vec::with_capacity(44 + adet * 2);
    cikti.extend_from_slice(b"RIFF");
    cikti.extend_from_slice(&(36 + boy).to_le_bytes());
    cikti.extend_from_slice(b"WAVEfmt ");
    cikti.extend_from_slice(&16u32.to_le_bytes());
    for alan in [1u16, 1] {
        cikti.extend_from_slice(&alan.to_le_bytes());
    }
    cikti.extend_from_slice(&HIZ.to_le_bytes());
    cikti.extend_from_slice(&(HIZ * 2).to_le_bytes());
    for alan in [2u16, 16] {
        cikti.extend_from_slice(&alan.to_le_bytes());
    }
    cikti.extend_from_slice(b"data");
    cikti.extend_from_slice(&boy.to_le_bytes());
    for i in 0..adet {
        let bas = yer(i).min(ornekler.len() - 1);
        let son = yer(i + 1).clamp(bas + 1, ornekler.len());
        let dilim = &ornekler[bas..son];
        let s = dilim.iter().sum::<f32>() / dilim.len() as f32;
        cikti.extend_from_slice(&i16::from_sample(s.clamp(-1.0, 1.0)).to_le_bytes());
    }
    cikti
}

struct Sunucu {
    cocuk: Child,
    kapi: u16,
    son: Instant,
}

impl Drop for Sunucu {
    fn drop(&mut self) {
        // Zaten kapandıysa öldürme hata verir; istenen de kapanmış olmasıdır.
        drop(self.cocuk.kill());
        drop(self.cocuk.wait());
    }
}

/// Bütün pencereler aynı sunucuyu kullanır.
static SUNUCU: Mutex<Option<Sunucu>> = Mutex::new(None);

/// Sunucu çalışmıyorsa başlatır; hazır olmasını beklemez.
fn sunucuyu_hazirla(klasor: &Path) -> Result<u16, DikteHatasi> {
    let motor = |e: std::io::Error| DikteHatasi::Motor(e.to_string());
    let mut sunucu = SUNUCU.lock();
    if let Some(s) = sunucu.as_mut()
        && matches!(s.cocuk.try_wait(), Ok(None))
    {
        s.son = Instant::now();
        return Ok(s.kapi);
    }
    *sunucu = None;
    let (program, model) = (klasor.join("whisper-server.exe"), klasor.join("model.bin"));
    if let Some(yok) = [&program, &model].into_iter().find(|y| !y.is_file()) {
        return Err(DikteHatasi::KurulumYok(yok.clone()));
    }
    let kapi = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|d| d.local_addr())
        .map_err(motor)?
        .port();
    let mut komut = Command::new(&program);
    komut
        .args(["--host", "127.0.0.1", "--port", &kapi.to_string()])
        // Tek aday yeter: ölçümde doğruluk aynı, süre yarıya yakın.
        .args(["--beam-size", "1", "--threads", "6", "--model"])
        .arg(&model)
        .current_dir(klasor)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        komut.creation_flags(CREATE_NO_WINDOW);
    }
    let yeni = Sunucu {
        cocuk: komut.spawn().map_err(motor)?,
        kapi,
        son: Instant::now(),
    };
    kilim_pencere::surec::omrunu_bagla(&yeni.cocuk).map_err(motor)?;
    *sunucu = Some(yeni);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(30));
            let mut sunucu = SUNUCU.lock();
            match sunucu.as_ref() {
                Some(s) if s.kapi == kapi && s.son.elapsed() < BOSTA_KAPAT => {}
                Some(s) if s.kapi == kapi => {
                    *sunucu = None;
                    return;
                }
                _ => return,
            }
        }
    });
    Ok(kapi)
}

/// Sunucu modeli yükleyince bağlantı kabul eder.
fn baglan(kapi: u16) -> Result<TcpStream, DikteHatasi> {
    let bas = Instant::now();
    loop {
        match TcpStream::connect((Ipv4Addr::LOCALHOST, kapi)) {
            Ok(akis) => return Ok(akis),
            Err(e) if bas.elapsed() > ACILIS_SINIRI => {
                return Err(DikteHatasi::Motor(e.to_string()));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(150)),
        }
        let kapandi = SUNUCU
            .lock()
            .as_mut()
            .is_none_or(|s| !matches!(s.cocuk.try_wait(), Ok(None)));
        if kapandi {
            return Err(DikteHatasi::Motor("whisper-server".into()));
        }
    }
}

fn yaziya_cevir(ornekler: &[f32], hiz: u32, dil: ArayuzDili) -> Result<String, DikteHatasi> {
    let kapi = sunucuyu_hazirla(&dikte_klasoru())?;
    let akis = baglan(kapi)?;
    iste(akis, &wav(ornekler, hiz), dil).map_err(|e| DikteHatasi::Motor(e.to_string()))
}

fn iste(mut akis: TcpStream, wav: &[u8], dil: ArayuzDili) -> std::io::Result<String> {
    const SINIR: &str = "kilim-dikte-7d1f0c52";
    let (kod, ipucu) = match dil {
        ArayuzDili::Tr => (
            "tr",
            "Claude Code, PR, CI, commit, push, merge, repo, terminal.",
        ),
        ArayuzDili::En => (
            "en",
            "Claude Code, PR, CI, commit, push, merge, repo, terminal.",
        ),
    };
    let mut govde = Vec::with_capacity(wav.len() + 1024);
    for (ad, deger) in [
        ("language", kod),
        ("prompt", ipucu),
        // Emin olamadığı kaydı baştan denemesin; bekleme süresi öngörülebilir kalsın.
        ("temperature_inc", "0.0"),
        ("response_format", "json"),
    ] {
        write!(
            govde,
            "--{SINIR}\r\nContent-Disposition: form-data; name=\"{ad}\"\r\n\r\n{deger}\r\n"
        )?;
    }
    write!(
        govde,
        "--{SINIR}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"ses.wav\"\r\n\
         Content-Type: audio/wav\r\n\r\n"
    )?;
    govde.extend_from_slice(wav);
    write!(govde, "\r\n--{SINIR}--\r\n")?;

    akis.set_read_timeout(Some(EN_UZUN))?;
    write!(
        akis,
        "POST /inference HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\
         Content-Type: multipart/form-data; boundary={SINIR}\r\nContent-Length: {}\r\n\r\n",
        govde.len()
    )?;
    akis.write_all(&govde)?;
    let mut yanit = Vec::new();
    akis.read_to_end(&mut yanit)?;
    yaniti_coz(&yanit).ok_or_else(|| {
        let bas = String::from_utf8_lossy(&yanit[..yanit.len().min(80)]).into_owned();
        std::io::Error::other(bas)
    })
}

/// Sunucunun yanıtındaki metin, tek satırda.
fn yaniti_coz(yanit: &[u8]) -> Option<String> {
    let bol = yanit.windows(4).position(|p| p == b"\r\n\r\n")?;
    let ilk = yanit[..bol].split(|b| *b == b'\r').next()?;
    if !ilk.ends_with(b" 200 OK") {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&yanit[bol + 4..]).ok()?;
    let metin = json.get("text")?.as_str()?;
    // Gürültüden "." gibi sözsüz metin çıkabilir.
    if !metin.contains(char::is_alphanumeric) {
        return Some(String::new());
    }
    Some(metin.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn wav_on_alti_kilohertze_iner() {
        let ornekler: Vec<f32> = (0..48_000)
            .map(|i| if i < 24_000 { 0.5 } else { -0.5 })
            .collect();
        let w = wav(&ornekler, 48_000);
        assert_eq!(w.len(), 44 + 16_000 * 2);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(&w[24..28], &16_000u32.to_le_bytes());
        assert_eq!(&w[40..44], &32_000u32.to_le_bytes());
        let ornek = |i: usize| i16::from_le_bytes([w[44 + i * 2], w[45 + i * 2]]);
        assert!((ornek(10) - 16_384).abs() < 3, "{}", ornek(10));
        assert!((ornek(15_990) + 16_384).abs() < 3, "{}", ornek(15_990));
        // 44,1 kHz tam bölünmez; 8 kHz'de hız artar. İkisi de taşmadan biter.
        assert_eq!(wav(&vec![0.1; 44_100], 44_100).len(), 44 + 32_000);
        assert_eq!(wav(&vec![0.1; 8_000], 8_000).len(), 44 + 32_000);
        assert_eq!(wav(&[], 48_000).len(), 44);
    }

    #[test]
    fn sessiz_kayit_soz_sayilmaz() {
        assert!(!ses_var_mi(&[0.0, 0.004, -0.006]));
        assert!(ses_var_mi(&[0.0, -0.05]));
    }

    #[test]
    fn yanit_metni_tek_satira_iner_hata_metin_sayilmaz() {
        let iyi = "HTTP/1.1 200 OK\r\nA: b\r\n\r\n{\"text\":\" Kilim'i aç,\\n  çöz.\\n\"}";
        assert_eq!(
            yaniti_coz(iyi.as_bytes()).as_deref(),
            Some("Kilim'i aç, çöz.")
        );
        let gurultu = b"HTTP/1.1 200 OK\r\n\r\n{\"text\":\" .\"}";
        assert_eq!(yaniti_coz(gurultu).as_deref(), Some(""));
        let kotu = b"HTTP/1.1 500 Internal Server Error\r\n\r\n{\"text\":\"x\"}";
        assert_eq!(yaniti_coz(kotu), None);
        assert_eq!(
            yaniti_coz(b"HTTP/1.1 200 OK\r\n\r\n{\"error\":\"x\"}"),
            None
        );
    }

    #[test]
    fn kurulu_degilse_eksik_dosya_soylenir() {
        let klasor = std::env::temp_dir().join("kilim-dikte-olmayan-klasor");
        let Err(DikteHatasi::KurulumYok(yol)) = sunucuyu_hazirla(&klasor) else {
            panic!("kurulum yokken sunucu başladı");
        };
        assert_eq!(yol, klasor.join("whisper-server.exe"));
    }

    #[test]
    fn istek_sunucuya_dil_ve_sesle_gider() {
        let dinleyici = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let kapi = dinleyici.local_addr().unwrap().port();
        let sunucu = std::thread::spawn(move || {
            let (mut akis, _) = dinleyici.accept().unwrap();
            let mut gelen = Vec::new();
            let mut parca = [0u8; 4096];
            while !gelen.ends_with(b"7d1f0c52--\r\n") {
                let n = akis.read(&mut parca).unwrap();
                gelen.extend_from_slice(&parca[..n]);
            }
            akis.write_all(b"HTTP/1.1 200 OK\r\n\r\n{\"text\":\"tamam\"}")
                .unwrap();
            gelen
        });
        let akis = TcpStream::connect((Ipv4Addr::LOCALHOST, kapi)).unwrap();
        assert_eq!(iste(akis, b"RIFFxx", ArayuzDili::Tr).unwrap(), "tamam");
        let gelen = sunucu.join().unwrap();
        let metin = String::from_utf8_lossy(&gelen);
        let (baslik, govde) = metin.split_once("\r\n\r\n").unwrap();
        assert!(
            baslik.contains(&format!("Content-Length: {}", govde.len())),
            "{baslik}"
        );
        assert!(govde.contains("name=\"language\"\r\n\r\ntr\r\n"), "{govde}");
        assert!(govde.contains("RIFFxx"), "{govde}");
    }
}
