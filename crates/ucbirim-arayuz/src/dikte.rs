//! Yazma satırına sesle yazma. Mikrofon burada dinlenir; söz bu bilgisayarda çalışan whisper.cpp
//! sunucusunda yazıya çevrilir. Ses diske yazılmaz ve bilgisayardan çıkmaz.
//!
//! Motor ve model Kilim'le gelmez: `%LOCALAPPDATA%\kilim-ucbirim\dikte` içinde
//! `whisper-server.exe` ve `model.bin` aranır.

use parking_lot::Mutex;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use ucbirim_ayar::ArayuzDili;

/// Whisper'ın beklediği örnekleme hızı; Windows mikrofonu buna kendisi çevirir.
const HIZ: u32 = 16_000;
/// Unutulan mikrofon sonsuza dek dinlemesin.
const EN_UZUN: Duration = Duration::from_secs(5 * 60);
const EN_KISA: Duration = Duration::from_millis(400);
/// Bundan sessiz kayıtta söz yoktur; whisper sessizliğe metin uydurabilir.
const SESSIZLIK: u16 = 330;
/// Model belleği tutar (yaklaşık 0,8 GB); bu kadar kullanılmazsa sunucu kapanır.
const BOSTA_KAPAT: Duration = Duration::from_secs(6 * 60);
const ACILIS_SINIRI: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub(crate) enum DikteHatasi {
    KurulumYok(PathBuf),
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
            Self::Mikrofon(e) => format!(
                "{}: {e}",
                dil.metin(
                    "Mikrofon kullanılamıyor (bağlı mı, Windows gizlilik ayarı açık mı?)",
                    "Microphone unavailable (connected? allowed in Windows privacy settings?)"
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
    ornekler: Vec<i16>,
    hata: Option<String>,
}

/// Dinleyen iş parçacığı; düşürülünce mikrofon kapanır.
struct Mikrofon {
    dur: Arc<AtomicBool>,
}

impl Drop for Mikrofon {
    fn drop(&mut self) {
        self.dur.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
enum Durum {
    #[default]
    Bos,
    Dinliyor {
        mikrofon: Mikrofon,
        kayit: Arc<Mutex<Kayit>>,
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
                mikrofon,
                kayit,
                bas,
            } => {
                drop(mikrofon);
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
                    let sonuc = yaziya_cevir(&kayit.ornekler, dil);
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
    let kayit = Arc::new(Mutex::new(Kayit::default()));
    let mikrofon = Mikrofon {
        dur: Arc::new(AtomicBool::new(false)),
    };
    let (acildi, bekle) = channel();
    let (yazilan, dur) = (Arc::clone(&kayit), Arc::clone(&mikrofon.dur));
    std::thread::spawn(move || {
        if let Err(e) = mikrofonu_oku(&yazilan, &dur, &acildi) {
            // Açılırken olduysa hatayı bekleyen gösterir, sonra olduysa kayıt taşır.
            if let Err(e) = acildi.send(Err(e)) {
                yazilan.lock().hata = e.0.err();
            }
        }
    });
    match bekle.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Err(DikteHatasi::Mikrofon(e)),
        Err(e) => return Err(DikteHatasi::Mikrofon(e.to_string())),
    }
    Ok(Durum::Dinliyor {
        mikrofon,
        kayit,
        bas: Instant::now(),
    })
}

#[cfg(not(windows))]
fn mikrofonu_oku(
    _kayit: &Mutex<Kayit>,
    _dur: &AtomicBool,
    _acildi: &Sender<Result<(), String>>,
) -> Result<(), String> {
    Err("yalnız Windows".into())
}

/// Varsayılan mikrofonu `dur` denene dek 16 kHz tek kanal olarak `kayit`a yazar.
#[cfg(windows)]
fn mikrofonu_oku(
    kayit: &Mutex<Kayit>,
    dur: &AtomicBool,
    acildi: &Sender<Result<(), String>>,
) -> Result<(), String> {
    use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};
    const TAMPON_100NS: i64 = 2_000_000;
    const BEKLEME_MS: u32 = 500;
    /// Bu kadar ses gelmezse mikrofon gitmiştir.
    const YANITSIZ: Duration = Duration::from_secs(3);

    let hata = |e: wasapi::WasapiError| e.to_string();
    wasapi::initialize_mta().ok().map_err(|e| e.to_string())?;
    let aygit = DeviceEnumerator::new()
        .and_then(|l| l.get_default_device(&Direction::Capture))
        .map_err(hata)?;
    let mut istemci = aygit.get_iaudioclient().map_err(hata)?;
    let bicim = WaveFormat::new(16, 16, &SampleType::Int, HIZ as usize, 1, None);
    let kip = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: TAMPON_100NS,
    };
    istemci
        .initialize_client(&bicim, &Direction::Capture, &kip)
        .map_err(hata)?;
    let olay = istemci.set_get_eventhandle().map_err(hata)?;
    let okuyucu = istemci.get_audiocaptureclient().map_err(hata)?;
    istemci.start_stream().map_err(hata)?;
    if acildi.send(Ok(())).is_err() {
        return Ok(());
    }

    let en_cok = HIZ as usize * EN_UZUN.as_secs() as usize;
    let mut baytlar = VecDeque::new();
    let mut son = Instant::now();
    while !dur.load(Ordering::Relaxed) {
        if olay.wait_for_event(BEKLEME_MS).is_err() {
            if son.elapsed() > YANITSIZ {
                return Err("ses gelmiyor".into());
            }
            continue;
        }
        son = Instant::now();
        while okuyucu
            .get_next_packet_size()
            .map_err(hata)?
            .is_some_and(|n| n > 0)
        {
            okuyucu
                .read_from_device_to_deque(&mut baytlar)
                .map_err(hata)?;
        }
        let mut k = kayit.lock();
        while baytlar.len() >= 2 {
            let ornek = [baytlar.pop_front(), baytlar.pop_front()].map(Option::unwrap_or_default);
            if k.ornekler.len() < en_cok {
                k.ornekler.push(i16::from_le_bytes(ornek));
            }
        }
    }
    istemci.stop_stream().map_err(hata)
}

fn ses_var_mi(ornekler: &[i16]) -> bool {
    ornekler.iter().any(|s| s.unsigned_abs() >= SESSIZLIK)
}

/// 16 kHz, tek kanallı, 16 bitlik WAV.
fn wav(ornekler: &[i16]) -> Vec<u8> {
    let boy = (ornekler.len() * 2) as u32;
    let mut cikti = Vec::with_capacity(44 + ornekler.len() * 2);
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
    cikti.extend(ornekler.iter().flat_map(|s| s.to_le_bytes()));
    cikti
}

/// Sunucuyu Kilim'in ömrüne bağlar: Kilim çökse bile Windows onu da kapatır.
#[cfg(windows)]
fn omrunu_bagla(cocuk: &Child) -> Result<(), DikteHatasi> {
    use std::os::windows::io::AsRawHandle;
    use win32job::{ExtendedLimitInfo, Job};
    let motor = |e: win32job::JobError| DikteHatasi::Motor(e.to_string());
    let mut sinir = ExtendedLimitInfo::new();
    sinir.limit_kill_on_job_close();
    let is = Job::create_with_limit_info(&sinir).map_err(motor)?;
    is.assign_process(cocuk.as_raw_handle() as isize)
        .map_err(motor)?;
    // Tutamaç bilerek açık kalır: Kilim bitince Windows kapatır, sunucu da o an kapanır.
    is.into_handle();
    Ok(())
}

#[cfg(not(windows))]
fn omrunu_bagla(_cocuk: &Child) -> Result<(), DikteHatasi> {
    Ok(())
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
        .args(["--beam-size", "1", "--threads", "6"])
        // Motor önceki tümcesini ipucu alınca ona takılıp yineleyebiliyor.
        .args(["--max-context", "0", "--suppress-nst", "--model"])
        .arg(&model)
        .current_dir(klasor)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Sessizlikte uydurmasın diye yalnız konuşulan yerler çevrilir.
    let konusma_modeli = klasor.join("vad.bin");
    if konusma_modeli.is_file() {
        // Varsayılan eşik kısık sesli ilk tümceyi de atabiliyor.
        komut
            .args(["--vad", "--vad-threshold", "0.3"])
            .args(["--vad-speech-pad-ms", "200", "--vad-model"])
            .arg(konusma_modeli);
    }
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
    omrunu_bagla(&yeni.cocuk)?;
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

fn yaziya_cevir(ornekler: &[i16], dil: ArayuzDili) -> Result<String, DikteHatasi> {
    let kapi = sunucuyu_hazirla(&dikte_klasoru())?;
    let akis = baglan(kapi)?;
    iste(akis, &wav(ornekler), dil).map_err(|e| DikteHatasi::Motor(e.to_string()))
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
    Some(yinelenenleri_at(
        &metin.split_whitespace().collect::<Vec<_>>(),
    ))
}

/// Motor bir tümceye takılırsa (art arda en az üç kez) tekini bırakır. Bir iki yineleme
/// konuşanın kendi sözü olabilir.
fn yinelenenleri_at(sozcukler: &[&str]) -> String {
    const EN_KISA: usize = 3;
    const EN_UZUN: usize = 60;
    let mut kalan: Vec<&str> = Vec::with_capacity(sozcukler.len());
    let mut i = 0;
    while let Some(geri) = sozcukler.get(i..).filter(|g| !g.is_empty()) {
        let takilan = (EN_KISA..=EN_UZUN.min(geri.len() / 3)).find_map(|n| {
            let kez = geri.chunks(n).take_while(|p| *p == &geri[..n]).count();
            (kez >= 3).then_some((n, kez))
        });
        let (al, atla) = takilan.map_or((1, 1), |(n, kez)| (n, n * kez));
        kalan.extend(&geri[..al]);
        i += atla;
    }
    kalan.join(" ")
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn wav_basligi_ve_ornekleri_dogru() {
        let w = wav(&[1, -2, 300]);
        assert_eq!(w.len(), 44 + 6);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(&w[4..8], &42u32.to_le_bytes());
        assert_eq!(&w[22..24], &1u16.to_le_bytes());
        assert_eq!(&w[24..28], &16_000u32.to_le_bytes());
        assert_eq!(&w[40..44], &6u32.to_le_bytes());
        assert_eq!(&w[46..48], &(-2i16).to_le_bytes());
        assert_eq!(wav(&[]).len(), 44);
    }

    #[test]
    fn motorun_takildigi_tumce_bir_kez_kalir() {
        let at = |m: &str| yinelenenleri_at(&m.split(' ').collect::<Vec<_>>());
        let takilan = format!(
            "Önce bunu yap. {}",
            "Sonra sınamaları çalıştır. ".repeat(20)
        );
        assert_eq!(
            at(takilan.trim()),
            "Önce bunu yap. Sonra sınamaları çalıştır."
        );
        assert_eq!(at("evet evet evet tamam"), "evet evet evet tamam");
        let iki = "Bunu bir dene. Bunu bir dene. Olmazsa sil.";
        assert_eq!(at(iki), iki);
        assert_eq!(at("bir"), "bir");
    }

    #[test]
    fn sessiz_kayit_soz_sayilmaz() {
        assert!(!ses_var_mi(&[0, 130, -200]));
        assert!(ses_var_mi(&[0, -1_600]));
        assert!(ses_var_mi(&[i16::MIN]));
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
