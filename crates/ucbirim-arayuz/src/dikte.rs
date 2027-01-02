//! Yazma satırına sesle yazma. Mikrofon burada dinlenir; söz bu bilgisayarda çalışan whisper.cpp
//! sunucusunda yazıya çevrilir. Ses diske yazılmaz ve bilgisayardan çıkmaz.
//!
//! Motor ve model Kilim'le gelmez: `%LOCALAPPDATA%\kilim-ucbirim\dikte` içinde
//! `whisper-server.exe` ile seçilen model (`model.bin` ya da `model-hizli.bin`) aranır.

use parking_lot::Mutex;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use ucbirim_ayar::{ArayuzDili, Ayarlar, DikteKipi, DikteModeli};

/// Whisper'ın beklediği örnekleme hızı; Windows mikrofonu buna kendisi çevirir.
const HIZ: u32 = 16_000;
/// Unutulan mikrofon sonsuza dek dinlemesin.
const EN_UZUN: Duration = Duration::from_secs(5 * 60);
const EN_KISA: Duration = Duration::from_millis(400);
/// Motor 30 saniyeye kadar her sese aynı süreyi harcar. Kısa parça bekleyişi azaltmaz, artırır;
/// parça bu yüzden bir pencereyi doldurmaya yakın seçilir.
const PARCA_EN_AZ: usize = 20 * HIZ as usize;
const PARCA_EN_COK: usize = 28 * HIZ as usize;
/// Söz akarken kesinleşen bölüm kısa olabilir: gecikmeyi ön yazı örter.
const CANLI_EN_AZ: usize = 8 * HIZ as usize;
const PARCA_BAKIS: Duration = Duration::from_millis(300);
/// Bundan sessiz kayıtta söz yoktur; whisper sessizliğe metin uydurabilir.
const SESSIZLIK: u16 = 330;
/// Model belleği tutar (yaklaşık 0,8 GB); bu kadar kullanılmazsa sunucu kapanır.
const BOSTA_KAPAT: Duration = Duration::from_secs(6 * 60);
const ACILIS_SINIRI: Duration = Duration::from_secs(60);

/// Kullanıcının sesle yazma ayarları.
#[derive(Clone, Copy)]
pub(crate) struct Secim {
    dil: ArayuzDili,
    kip: DikteKipi,
    model: DikteModeli,
}

impl From<&Ayarlar> for Secim {
    fn from(a: &Ayarlar) -> Self {
        Self {
            dil: a.arayuz_dili,
            kip: a.dikte_kipi,
            model: match a.dikte_kipi {
                // Ölçüldü: büyük model söze yetişemiyor, ikisi birlikte birbirini yavaşlatıyor.
                DikteKipi::Konusurken => DikteModeli::Hizli,
                _ => a.dikte_modeli,
            },
        }
    }
}

pub(crate) const KIPLER: [DikteKipi; 3] =
    [DikteKipi::Konusurken, DikteKipi::Parcali, DikteKipi::Toplu];
pub(crate) const MODELLER: [DikteModeli; 2] = [DikteModeli::Dogru, DikteModeli::Hizli];

pub(crate) fn kip_adi(kip: DikteKipi, dil: ArayuzDili) -> &'static str {
    match kip {
        DikteKipi::Konusurken => dil.metin("Konuşurken yaz", "Type while speaking"),
        DikteKipi::Parcali => dil.metin(
            "Uzun konuşmayı duraklamalarda çevir",
            "Transcribe long speech at pauses",
        ),
        DikteKipi::Toplu => dil.metin("Bitince toplu çevir", "Transcribe all at the end"),
    }
}

pub(crate) fn model_adi(model: DikteModeli, dil: ArayuzDili) -> &'static str {
    match model {
        DikteModeli::Dogru => dil.metin("Doğru", "Accurate"),
        DikteModeli::Hizli => dil.metin("Hızlı", "Fast"),
    }
}

#[derive(Debug)]
pub(crate) enum DikteHatasi {
    KurulumYok(PathBuf),
    Mikrofon(String),
    SesYok,
    Motor(String),
    /// Son bölüm çevrilemedi; öncekilerin metni yitmesin diye taşınır.
    Yarim {
        metin: String,
        neden: String,
    },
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
            Self::Yarim { neden, .. } => format!(
                "{}: {neden}",
                dil.metin(
                    "Sözün son bölümü yazıya çevrilemedi, öncesi eklendi",
                    "Could not transcribe the last part; the rest was added"
                )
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

/// `bitir`e yazılınca kalan söz de çevrilir, düşürülünce iş bırakılır.
struct Parcali {
    bitir: Sender<()>,
    sonuc: Receiver<Result<String, DikteHatasi>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tur {
    /// Satıra girecek metin.
    Kesin,
    /// Söz sürerken gösterilip atılan ön yazı.
    On,
}

/// Söz sürerken akan yazı.
#[derive(Default)]
struct Canli {
    /// Kesinleşip satıra henüz eklenmemiş bölüm.
    kesin: String,
    /// Söz sürdükçe değişebilen ön yazı.
    on: String,
    /// Satıra bir bölüm verildi mi?
    verildi: bool,
}

#[derive(Default)]
enum Durum {
    #[default]
    Bos,
    Dinliyor {
        mikrofon: Mikrofon,
        kayit: Arc<Mutex<Kayit>>,
        bas: Instant,
        /// Konuşma sürerken çeviren iş parçacığı; toplu kipte yoktur.
        parcali: Option<Parcali>,
    },
    Yaziyor(Receiver<Result<String, DikteHatasi>>),
}

#[derive(Default)]
pub(crate) struct Dikte {
    durum: Durum,
    /// Yalnız `DikteKipi::Konusurken` kaydında vardır.
    canli: Option<Arc<Mutex<Canli>>>,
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

    /// Söz sürerken gösterilecek, daha kesinleşmemiş yazı.
    pub(crate) fn on_yazi(&self) -> Option<String> {
        let on = self.canli.as_ref()?.lock().on.clone();
        (!on.is_empty()).then_some(on)
    }

    #[cfg(test)]
    pub(crate) fn on_yazili(on: &str) -> Self {
        let canli = Canli {
            on: on.into(),
            ..Default::default()
        };
        Self {
            canli: Some(Arc::new(Mutex::new(canli))),
            ..Default::default()
        }
    }

    /// Boştaysa dinlemeye başlar, dinliyorsa bitirip yazıya çevirir. Çevirirken bir şey yapmaz.
    pub(crate) fn degistir(&mut self, secim: Secim) -> Result<(), DikteHatasi> {
        match std::mem::take(&mut self.durum) {
            Durum::Bos => {
                // Model konuşma sürerken yüklensin; bitince beklenmesin.
                sunucuyu_hazirla(&dikte_klasoru(), secim.model)?;
                self.canli = (secim.kip == DikteKipi::Konusurken).then(Arc::default);
                self.durum = dinle(secim, self.canli.clone())?;
            }
            Durum::Dinliyor {
                mikrofon,
                kayit,
                bas,
                parcali,
            } => {
                drop(mikrofon);
                // Çeviriye geçmeden biten kaydın ön yazısı ekranda kalmasın.
                let canli = self.canli.take();
                let sure = bas.elapsed();
                if let Some(e) = kayit.lock().hata.take() {
                    return Err(DikteHatasi::Mikrofon(e));
                }
                // Yanlışlıkla iki kez basıldı.
                if sure < EN_KISA {
                    return Ok(());
                }
                if !ses_var_mi(&kayit.lock().ornekler) {
                    return Err(DikteHatasi::SesYok);
                }
                if let Some(p) = parcali
                    && p.bitir.send(()).is_ok()
                {
                    self.canli = canli;
                    self.durum = Durum::Yaziyor(p.sonuc);
                    return Ok(());
                }
                let ornekler = std::mem::take(&mut kayit.lock().ornekler);
                let (gonder, al) = channel();
                std::thread::spawn(move || {
                    let sonuc = yaziya_cevir(&ornekler, secim, Tur::Kesin);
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
        self.canli = None;
        !matches!(std::mem::take(&mut self.durum), Durum::Bos)
    }

    /// Her karede çağrılır: süresi dolan kaydı bitirir, hazır metni bir kez verir. Söz akarken
    /// kesinleşen bölümleri de verir.
    pub(crate) fn sonuc(&mut self, secim: Secim) -> Option<Result<String, DikteHatasi>> {
        if let Some(c) = &self.canli {
            let kesin = std::mem::take(&mut c.lock().kesin);
            if !kesin.is_empty() {
                return Some(Ok(kesin));
            }
        }
        match &self.durum {
            Durum::Bos => None,
            Durum::Dinliyor { bas, kayit, .. } => {
                if bas.elapsed() < EN_UZUN && kayit.lock().hata.is_none() {
                    return None;
                }
                self.degistir(secim).err().map(Err)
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
                let verildi = self.canli.take().is_some_and(|c| c.lock().verildi);
                // Söz satıra zaten aktıysa sonda boş kalan bölüm "ses yok" demek değildir.
                (!verildi || !matches!(&sonuc, Ok(m) if m.is_empty())).then_some(sonuc)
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

fn dinle(secim: Secim, canli: Option<Arc<Mutex<Canli>>>) -> Result<Durum, DikteHatasi> {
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
    let parcali = (secim.kip != DikteKipi::Toplu).then(|| {
        let (bitir, bitti) = channel();
        let (gonder, sonuc) = channel();
        let kayit = Arc::clone(&kayit);
        std::thread::spawn(move || {
            let cevir = |ses: &[i16], tur| yaziya_cevir(ses, secim, tur);
            if let Some(s) = parca_parca(&kayit, &bitti, cevir, canli.as_deref()) {
                // Alıcı yoksa kullanıcı vazgeçmiştir; metin atılır.
                drop(gonder.send(s));
            }
        });
        Parcali { bitir, sonuc }
    });
    Ok(Durum::Dinliyor {
        mikrofon,
        kayit,
        bas: Instant::now(),
        parcali,
    })
}

/// Kayıt sürerken duraklamalardan böldüğü parçaları, `bitti` gelince de kalanı çevirir.
/// Kullanıcı vazgeçtiyse `None`. `canli` varsa biten parça beklemeden ona yazılır, sürmekte olan
/// söz de ön yazı olarak yeniden yeniden çevrilir.
fn parca_parca(
    kayit: &Mutex<Kayit>,
    bitti: &Receiver<()>,
    cevir: impl Fn(&[i16], Tur) -> Result<String, DikteHatasi>,
    canli: Option<&Mutex<Canli>>,
) -> Option<Result<String, DikteHatasi>> {
    let mut metinler: Vec<String> = Vec::new();
    let en_az = if canli.is_some() {
        CANLI_EN_AZ
    } else {
        PARCA_EN_AZ
    };
    let mut bas = 0;
    // Ön yazısı çevrilmiş örneklerin sonu.
    let mut on_son = 0;
    loop {
        let son = match bitti.recv_timeout(PARCA_BAKIS) {
            Ok(()) => true,
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => return None,
        };
        let parca = {
            let k = kayit.lock();
            let kalan = &k.ornekler[bas..];
            let boy = if son {
                kalan.len()
            } else {
                kesme_yeri(kalan, en_az).unwrap_or(0)
            };
            let yeni = k.ornekler.get(on_son..).unwrap_or_default();
            if let Some(c) = canli
                && boy == 0
                && !son
                && yeni.len() >= HIZ as usize
                && ses_var_mi(yeni)
            {
                let sozler = kalan.to_vec();
                on_son = k.ornekler.len();
                drop(k);
                // Ön yazı yitse de olur: aynı ses kesinleşirken yeniden çevrilir.
                if let Ok(on) = cevir(&sozler, Tur::On)
                    && !takildi_mi(&on, sozler.len())
                {
                    c.lock().on = on;
                }
                continue;
            }
            kalan[..boy].to_vec()
        };
        if let Some(c) = canli
            && son
        {
            // Satıra daha alınmamış bölüm sonuçla birlikte gitsin, sırası bozulmasın.
            let kesin = std::mem::take(&mut c.lock().kesin);
            metinler.extend((!kesin.is_empty()).then_some(kesin));
        }
        if ses_var_mi(&parca) {
            let mut yanit = cevir(&parca, Tur::Kesin);
            if son && yanit.is_err() {
                // Sonraki tur yok; geçici hata burada bir kez daha denenir.
                yanit = cevir(&parca, Tur::Kesin);
            }
            match yanit {
                Ok(m) if m.is_empty() => {}
                Ok(m) => match canli {
                    Some(c) if !son => {
                        let mut c = c.lock();
                        if !c.kesin.is_empty() {
                            c.kesin.push(' ');
                        }
                        c.kesin.push_str(&m);
                        c.on.clear();
                        c.verildi = true;
                    }
                    _ => metinler.push(m),
                },
                Err(DikteHatasi::Motor(neden))
                    if son && (!metinler.is_empty() || canli.is_some_and(|c| c.lock().verildi)) =>
                {
                    let metin = metinler.join(" ");
                    return Some(Err(DikteHatasi::Yarim { metin, neden }));
                }
                Err(e) if son => return Some(Err(e)),
                // Söz yitmesin: parça kayıtta durur, sonra yeniden denenir.
                Err(_) => continue,
            }
        }
        bas += parca.len();
        if son {
            return Some(Ok(metinler.join(" ")));
        }
    }
}

/// Konuşmanın bölünebileceği duraklamanın ortası: bir pencereye sığan son duraklama, yoksa
/// sonraki ilk duraklama. Eşik ortamın gürültüsüne göre seçilir.
fn kesme_yeri(ornekler: &[i16], en_az: usize) -> Option<usize> {
    const KARE: usize = HIZ as usize * 30 / 1000;
    /// 0,6 saniye: sözcük arası değil, tümce arası.
    const DURAKLAMA: usize = 20;
    if ornekler.len() < en_az {
        return None;
    }
    let guc: Vec<u64> = ornekler
        .chunks(KARE)
        .map(|k| {
            k.iter()
                .map(|s| u64::from(s.unsigned_abs()).pow(2))
                .sum::<u64>()
                / KARE as u64
        })
        .map(u64::isqrt)
        .collect();
    let mut sirali = guc.clone();
    sirali.sort_unstable();
    let (sessiz, gur) = (sirali[sirali.len() / 10], sirali[sirali.len() * 9 / 10]);
    let esik = (sessiz * 3).max(u64::from(SESSIZLIK) / 3).min(gur / 4);
    let mut secilen = None;
    let mut kare = 0;
    for dizi in guc.chunk_by(|a, b| (*a <= esik) == (*b <= esik)) {
        let orta = (kare + dizi.len() / 2) * KARE;
        kare += dizi.len();
        if dizi[0] > esik || dizi.len() < DURAKLAMA || orta < en_az {
            continue;
        }
        if orta > PARCA_EN_COK {
            return secilen.or(Some(orta));
        }
        secilen = Some(orta);
    }
    secilen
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

/// Sözcük ortasında kesilen seste motor bir heceye takılıp yineleyebilir; kimse saniyede 30 harf
/// söyleyemez.
fn takildi_mi(metin: &str, ornek: usize) -> bool {
    metin.chars().count() > 20 + ornek * 30 / HIZ as usize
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
    model: DikteModeli,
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

/// Sunucu seçilen modelle çalışmıyorsa başlatır; hazır olmasını beklemez.
fn sunucuyu_hazirla(klasor: &Path, secilen: DikteModeli) -> Result<u16, DikteHatasi> {
    let motor = |e: std::io::Error| DikteHatasi::Motor(e.to_string());
    let mut sunucu = SUNUCU.lock();
    if let Some(s) = sunucu.as_mut()
        && s.model == secilen
        && matches!(s.cocuk.try_wait(), Ok(None))
    {
        s.son = Instant::now();
        return Ok(s.kapi);
    }
    *sunucu = None;
    let dosya = match secilen {
        DikteModeli::Dogru => "model.bin",
        DikteModeli::Hizli => "model-hizli.bin",
    };
    let (program, model) = (klasor.join("whisper-server.exe"), klasor.join(dosya));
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
        model: secilen,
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

fn yaziya_cevir(ornekler: &[i16], secim: Secim, tur: Tur) -> Result<String, DikteHatasi> {
    let kapi = sunucuyu_hazirla(&dikte_klasoru(), secim.model)?;
    let akis = baglan(kapi)?;
    iste(akis, &wav(ornekler), secim.dil, tur).map_err(|e| DikteHatasi::Motor(e.to_string()))
}

fn iste(mut akis: TcpStream, wav: &[u8], dil: ArayuzDili, tur: Tur) -> std::io::Result<String> {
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
        // Motor takıldığında baştan dener; ölçüldü: 25 saniye sürebiliyor, ön yazı beklemesin.
        (
            "temperature_inc",
            if tur == Tur::On { "0.0" } else { "0.2" },
        ),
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
    fn mikrofon_kopunca_on_yazi_ekranda_kalmaz() {
        let secim = Secim::from(&Ayarlar::default());
        let mut d = Dikte::on_yazili("yarım");
        d.durum = Durum::Dinliyor {
            mikrofon: Mikrofon {
                dur: Arc::default(),
            },
            kayit: Arc::new(Mutex::new(Kayit {
                hata: Some("koptu".into()),
                ..Default::default()
            })),
            bas: Instant::now(),
            parcali: None,
        };
        assert!(matches!(
            d.sonuc(secim),
            Some(Err(DikteHatasi::Mikrofon(_)))
        ));
        assert_eq!(d.on_yazi(), None);
    }

    #[test]
    fn takilan_on_yazi_gosterilmez() {
        let sn = |s: f32| (s * HIZ as f32) as usize;
        let takilan = format!("Japonlar en büyüğü 7000{}", ".000".repeat(60));
        assert!(takildi_mi(&takilan, sn(5.6)));
        let hizli = "Japonlar en büyüğü Honshu olan 7000 civarında adaya sahiptir ki bu durum";
        assert!(!takildi_mi(hizli, sn(4.0)));
        assert!(!takildi_mi("Evet, tamam.", sn(0.5)));
    }

    #[test]
    fn sessiz_kayit_soz_sayilmaz() {
        assert!(!ses_var_mi(&[0, 130, -200]));
        assert!(ses_var_mi(&[0, -1_600]));
        assert!(ses_var_mi(&[i16::MIN]));
    }

    /// `(saniye, genlik)` parçalarından kare dalga.
    fn ses(parcalar: &[(f32, i16)]) -> Vec<i16> {
        let dalga = |(sn, g): &(f32, i16)| {
            let (n, g) = ((sn * HIZ as f32) as usize, *g);
            (0..n).map(move |i| if i / 40 % 2 == 0 { g } else { -g })
        };
        parcalar.iter().flat_map(dalga).collect()
    }

    #[test]
    fn uzun_konusma_yalniz_duraklamadan_bolunur() {
        let sn = |v: &[(f32, i16)]| kesme_yeri(&ses(v), PARCA_EN_AZ).map(|n| n as f32 / HIZ as f32);
        let yakin =
            |v: Option<f32>, b: f32| assert!(v.is_some_and(|v| (v - b).abs() < 0.1), "{v:?}");
        assert_eq!(sn(&[(10.0, 3000), (1.0, 20), (5.0, 3000)]), None, "kısa");
        assert_eq!(sn(&[(40.0, 3000)]), None, "duraklama yok");
        assert_eq!(
            sn(&[(21.0, 3000), (0.3, 20), (5.0, 3000)]),
            None,
            "sözcük arası"
        );
        yakin(sn(&[(21.0, 3000), (1.0, 20), (3.0, 3000)]), 21.5);
        // Gürültülü oda.
        yakin(sn(&[(21.0, 3000), (1.0, 400), (3.0, 3000)]), 21.5);
        // Pencereye sığan son duraklama; sığan yoksa sonraki ilk duraklama.
        let iki = [
            (21.0, 3000),
            (1.0, 20),
            (3.0, 3000),
            (1.0, 20),
            (9.0, 3000),
            (1.0, 20),
        ];
        yakin(sn(&iki), 25.5);
        yakin(sn(&[(31.0, 3000), (1.0, 20), (4.0, 3000), (1.0, 20)]), 31.5);
    }

    #[test]
    fn parcalar_sirayla_birlesir_ve_hata_soz_yitirmez() {
        let ornekler = ses(&[(21.0, 3000), (1.0, 20), (4.0, 3000)]);
        let toplam = ornekler.len();
        let kayit = Mutex::new(Kayit {
            ornekler,
            hata: None,
        });
        let (bitir, bitti) = channel();
        let boylar = Mutex::new(Vec::new());
        let sonuc = parca_parca(
            &kayit,
            &bitti,
            |ses, _| {
                let mut b = boylar.lock();
                b.push(ses.len());
                match b.len() {
                    1 => return Err(DikteHatasi::Motor("geçici".into())),
                    2 => bitir.send(()).unwrap(),
                    _ => {}
                }
                Ok(format!("p{}", b.len()))
            },
            None,
        );
        assert_eq!(sonuc.unwrap().unwrap(), "p2 p3");
        let boylar = boylar.into_inner();
        assert_eq!(boylar[0], boylar[1], "aynı parça yeniden denenir");
        assert_eq!(boylar[1] + boylar[2], toplam, "söz atlanmaz");

        let (bitir, bitti) = channel::<()>();
        drop(bitir);
        assert!(parca_parca(&kayit, &bitti, |_, _| unreachable!(), None).is_none());
    }

    #[test]
    fn son_parca_cevrilemezse_oncekiler_yitmez() {
        // `hatali`: kaçıncı çağrıların hata vereceği. İlk parça konuşurken, ikincisi bitince çevrilir.
        let dene = |hatali: &[usize]| {
            let kayit = Mutex::new(Kayit {
                ornekler: ses(&[(21.0, 3000), (1.0, 20), (4.0, 3000)]),
                hata: None,
            });
            let (bitir, bitti) = channel();
            let sira = std::cell::Cell::new(0);
            parca_parca(
                &kayit,
                &bitti,
                |_, _| {
                    sira.set(sira.get() + 1);
                    if sira.get() == 1 {
                        bitir.send(()).unwrap();
                    }
                    if hatali.contains(&sira.get()) {
                        return Err(DikteHatasi::Motor("koptu".into()));
                    }
                    Ok(format!("p{}", sira.get()))
                },
                None,
            )
            .unwrap()
        };
        assert_eq!(dene(&[2]).unwrap(), "p1 p3", "bir kez daha denenir");
        assert!(matches!(
            dene(&[2, 3]),
            Err(DikteHatasi::Yarim { metin, neden }) if metin == "p1" && neden == "koptu"
        ));
        // Hiç metin yoksa yarım sayılmaz.
        assert!(matches!(dene(&[1, 2, 3]), Err(DikteHatasi::Motor(_))));
    }

    #[test]
    fn konusurken_yazi_akar_bolum_duraklamada_kesinlesir() {
        let kayit = Mutex::new(Kayit {
            ornekler: ses(&[(5.0, 3000)]),
            hata: None,
        });
        let canli = Arc::new(Mutex::new(Canli::default()));
        let (bitir, bitti) = channel();
        let sira = std::cell::Cell::new(0);
        let boylar = Mutex::new(Vec::new());
        let cevir = |parca: &[i16], tur| {
            sira.set(sira.get() + 1);
            boylar.lock().push(parca.len());
            let beklenen = if matches!(sira.get(), 1 | 3) {
                Tur::On
            } else {
                Tur::Kesin
            };
            assert_eq!(tur, beklenen);
            match sira.get() {
                // Ön yazı çevrilirken söz sürer, sonra duraklar.
                1 => {
                    let ek = ses(&[(5.0, 3000), (1.0, 20), (2.0, 3000)]);
                    // Kilit çeviri sürerken boştadır, yoksa mikrofon ses yitirirdi.
                    kayit.try_lock().unwrap().ornekler.extend(ek);
                }
                2 => assert_eq!(canli.lock().on, "p1", "ön yazı görünür"),
                3 => {
                    let c = canli.lock();
                    assert_eq!((c.kesin.as_str(), c.on.as_str()), ("p2", ""));
                    bitir.send(()).unwrap();
                }
                _ => {}
            }
            Ok(format!("p{}", sira.get()))
        };
        let sonuc = parca_parca(&kayit, &bitti, cevir, Some(&canli));
        // Satıra alınmamış bölüm sonuçla birlikte, sırasıyla gelir; ön yazı metne karışmaz.
        assert_eq!(sonuc.unwrap().unwrap(), "p2 p4");
        let b = boylar.into_inner();
        assert_eq!(b[2], b[3], "ön yazı yalnız kesinleşmemiş sesten çevrilir");
        assert_eq!(b[1] + b[3], kayit.lock().ornekler.len(), "söz atlanmaz");
    }

    #[test]
    fn akan_bolumler_bir_kez_verilir_bos_son_ses_yok_sayilmaz() {
        let secim = Secim::from(&Ayarlar {
            dikte_kipi: DikteKipi::Konusurken,
            dikte_modeli: DikteModeli::Dogru,
            ..Default::default()
        });
        assert_eq!(secim.model, DikteModeli::Hizli);
        let (gonder, al) = channel();
        let canli = Canli {
            kesin: "ilk bölüm.".into(),
            on: "iki".into(),
            verildi: true,
        };
        let mut d = Dikte {
            durum: Durum::Yaziyor(al),
            canli: Some(Arc::new(Mutex::new(canli))),
        };
        assert_eq!(d.on_yazi().as_deref(), Some("iki"));
        assert_eq!(d.sonuc(secim).unwrap().unwrap(), "ilk bölüm.");
        assert!(d.sonuc(secim).is_none());
        assert_eq!(d.on_yazi().as_deref(), Some("iki"));
        gonder.send(Ok(String::new())).unwrap();
        assert!(d.sonuc(secim).is_none());
        assert_eq!(d.gorunum(), Gorunum::Bos);
        assert_eq!(d.on_yazi(), None);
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
        let yok = |k: &Path, m| match sunucuyu_hazirla(k, m) {
            Err(DikteHatasi::KurulumYok(yol)) => yol,
            _ => panic!("kurulum yokken sunucu başladı"),
        };
        let program = klasor.join("whisper-server.exe");
        assert_eq!(yok(&klasor, DikteModeli::Dogru), program);
        // Hızlı model ayrı dosyadır; yoksa sessizce büyüğüne düşülmez.
        let yarim = std::env::temp_dir().join(format!("kilim-dikte-yarim-{}", std::process::id()));
        std::fs::create_dir_all(&yarim).unwrap();
        for ad in ["whisper-server.exe", "model.bin"] {
            std::fs::write(yarim.join(ad), b"").unwrap();
        }
        let hizli = yok(&yarim, DikteModeli::Hizli);
        std::fs::remove_dir_all(&yarim).unwrap();
        assert_eq!(hizli, yarim.join("model-hizli.bin"));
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
        assert_eq!(
            iste(akis, b"RIFFxx", ArayuzDili::Tr, Tur::On).unwrap(),
            "tamam"
        );
        let gelen = sunucu.join().unwrap();
        let metin = String::from_utf8_lossy(&gelen);
        let (baslik, govde) = metin.split_once("\r\n\r\n").unwrap();
        assert!(
            baslik.contains(&format!("Content-Length: {}", govde.len())),
            "{baslik}"
        );
        assert!(govde.contains("name=\"language\"\r\n\r\ntr\r\n"), "{govde}");
        assert!(
            govde.contains("name=\"temperature_inc\"\r\n\r\n0.0\r\n"),
            "{govde}"
        );
        assert!(govde.contains("RIFFxx"), "{govde}");
    }
}
