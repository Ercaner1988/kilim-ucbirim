//! Tek pencere: ilk açılan Kilim yerel bir adlandırılmış boruyu dinler; sonraki açılışlar ve
//! COM'un başlattığı aracı, işi o pencereye verip çekilir.
//!
//! Yönetici yetkili pencere yetkisiz programların isteğini de alabildiğinden iki istek türü
//! vardır ve ikisi de **komut taşımaz**: "şu dizinde öntanımlı kabukla sekme aç" ve "şu hazır
//! konsolu devral". Devralınan konsolun programı kendi yetkisiyle çalışmayı sürdürür.
//!
//! Boru yalnız aynı kullanıcıya, orta ve üstü bütünlük düzeyine açıktır; yetkisiz süreç
//! yönetici borusuna bağlanabilir ama onun yeni bir örneğini (sahte sunucu) açamaz.

use crate::pty::Tutamak;
use crate::sunucu::{HamDevir, basa_koy, kuyruga_ekle, siradakini_al, uyandir, uyandirici_kur};
use parking_lot::Mutex;
use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use windows::Win32::Foundation::{
    DUPLICATE_SAME_ACCESS, DuplicateHandle, ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_ELEVATION, TOKEN_QUERY,
    TOKEN_USER, TokenElevation, TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_TYPE_PIPE, GetFileType, PIPE_ACCESS_DUPLEX,
    SECURITY_IDENTIFICATION,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,
    PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_WAIT,
    WaitNamedPipeW,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_DUP_HANDLE,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows_core::{HSTRING, PWSTR};

/// Okuma + yazma, ama `FILE_CREATE_PIPE_INSTANCE` (0x4) olmadan.
const BAGLANMA_HAKKI: u32 = 0x0012_019B;
const EN_COK_ILETI: usize = 80 * 1024;
const EN_COK_BAGLANTI: u32 = 16;
const TUR_SEKME: u8 = b'S';
const TUR_DEVIR: u8 = b'D';
/// Aracı bu süre boş kalınca kapanır; COM gerektiğinde yeniden başlatır.
const ARACI_BOSTA: Duration = Duration::from_secs(300);

static SEKME_ISTEKLERI: Mutex<Vec<Option<PathBuf>>> = Mutex::new(Vec::new());

/// Öteki Kilim açılışlarının istediği sekmeler; `None` ayardaki başlangıç dizinidir.
pub fn sekme_isteklerini_al() -> Vec<Option<PathBuf>> {
    std::mem::take(&mut *SEKME_ISTEKLERI.lock())
}

enum Istek {
    Sekme(Option<PathBuf>),
    Devir(HamDevir),
}

struct Kimlik {
    sid: String,
    yonetici: bool,
    oturum: u32,
}

impl Kimlik {
    fn oku() -> windows_core::Result<Self> {
        let mut belirtec = HANDLE::default();
        // SAFETY: çıktı işaretçisi yerel; belirteç `Tutamak` ile kapanır.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut belirtec)? };
        let _sahip = Tutamak::yeni(belirtec);

        let mut yukseltme = TOKEN_ELEVATION::default();
        let mut boy = 0u32;
        // u64 dizisi TOKEN_USER'ın hizasını sağlar; SID en çok 68 bayttır.
        let mut tampon = [0u64; 32];
        let mut oturum = 0u32;
        // SAFETY: tamponlar verilen boydadır; SID işaretçisi `tampon` yaşarken okunur ve
        // dizge `LocalFree` ile bırakılır.
        let sid = unsafe {
            GetTokenInformation(
                belirtec,
                TokenElevation,
                Some((&raw mut yukseltme).cast()),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut boy,
            )?;
            GetTokenInformation(
                belirtec,
                TokenUser,
                Some(tampon.as_mut_ptr().cast()),
                size_of_val(&tampon) as u32,
                &mut boy,
            )?;
            let kullanici = &*tampon.as_ptr().cast::<TOKEN_USER>();
            let mut metin = PWSTR::null();
            ConvertSidToStringSidW(kullanici.User.Sid, &mut metin)?;
            let sid = metin.to_string();
            LocalFree(Some(HLOCAL(metin.0.cast())));
            ProcessIdToSessionId(GetCurrentProcessId(), &mut oturum)?;
            sid
        };
        Ok(Self {
            sid: sid.map_err(|_| windows_core::Error::from(windows::Win32::Foundation::E_FAIL))?,
            yonetici: yukseltme.TokenIsElevated != 0,
            oturum,
        })
    }

    fn boru(&self, yonetici: bool) -> String {
        let ek = if yonetici { "yonetici" } else { "olagan" };
        format!(r"\\.\pipe\kilim-ucbirim-{}-{}-{ek}", self.sid, self.oturum)
    }

    /// Bağlanılacak borular, öncelik sırasıyla. Yönetici süreci yetkisiz pencereye iş vermez.
    fn hedefler(&self) -> Vec<String> {
        let mut h = vec![self.boru(true)];
        if !self.yonetici {
            h.push(self.boru(false));
        }
        h
    }

    fn sddl(&self) -> String {
        let sid = &self.sid;
        if self.yonetici {
            format!("D:P(A;;GA;;;BA)(A;;{BAGLANMA_HAKKI:#x};;;{sid})S:(ML;;NW;;;ME)")
        } else {
            format!("D:P(A;;GA;;;{sid})S:(ML;;NW;;;ME)")
        }
    }
}

// ── İletiler ─────────────────────────────────────────────────────────────────────────────────

fn genis_ekle(ileti: &mut Vec<u8>, metin: &OsStr) {
    ileti.extend(metin.encode_wide().flat_map(u16::to_le_bytes));
}

fn genis_oku(b: &[u8]) -> Option<OsString> {
    let (ciftler, artan) = b.as_chunks::<2>();
    let g: Vec<u16> = ciftler.iter().map(|c| u16::from_le_bytes(*c)).collect();
    artan.is_empty().then(|| OsString::from_wide(&g))
}

fn sekme_iletisi(dizin: Option<&Path>) -> Vec<u8> {
    let mut ileti = vec![TUR_SEKME];
    if let Some(d) = dizin {
        genis_ekle(&mut ileti, d.as_os_str());
    }
    ileti
}

fn devir_iletisi(devir: &HamDevir) -> Vec<u8> {
    let mut ileti = vec![TUR_DEVIR, u8::from(devir.goster)];
    for t in &devir.tutamaklar {
        ileti.extend((t.deger() as i64).to_le_bytes());
    }
    let baslik: String = devir.baslik.chars().take(1024).collect();
    genis_ekle(&mut ileti, OsStr::new(&baslik));
    ileti
}

/// Yalnız yerel sürücüdeki var olan dizin: ağ yolu yönetici kimliğini ağa taşırdı.
fn dizin_uygun_mu(d: &Path) -> bool {
    let yerel = matches!(
        d.components().next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_))
    );
    yerel && d.is_absolute() && d.is_dir()
}

fn iletiyi_coz(ileti: &[u8], istemci: impl FnOnce() -> io::Result<u32>) -> io::Result<Istek> {
    let bozuk = || io::Error::from(io::ErrorKind::InvalidData);
    match ileti.split_first() {
        Some((&TUR_SEKME, [])) => Ok(Istek::Sekme(None)),
        Some((&TUR_SEKME, govde)) => {
            let d = PathBuf::from(genis_oku(govde).ok_or_else(bozuk)?);
            if dizin_uygun_mu(&d) {
                Ok(Istek::Sekme(Some(d)))
            } else {
                Err(bozuk())
            }
        }
        Some((&TUR_DEVIR, [goster, govde @ ..])) if govde.len() >= 48 => {
            let (degerler, baslik) = govde.split_at(48);
            let baslik = genis_oku(baslik).ok_or_else(bozuk)?;
            let mut d = [0isize; 6];
            for (h, b) in d.iter_mut().zip(degerler.as_chunks::<8>().0) {
                let deger = i64::from_le_bytes(*b);
                // Sıfır ve eksi değerler gerçek tutamak değil, süreç/iş parçacığı takma adıdır.
                *h = isize::try_from(deger)
                    .ok()
                    .filter(|v| *v > 0)
                    .ok_or_else(bozuk)?;
            }
            Ok(Istek::Devir(HamDevir {
                tutamaklar: tutamaklari_al(istemci()?, d)?,
                baslik: baslik.to_string_lossy().into_owned(),
                goster: *goster != 0,
            }))
        }
        _ => Err(bozuk()),
    }
}

/// İstemcinin tutamaklarını bu sürece çoğaltır; ilk üçü (oku, yaz, sinyal) boru olmalıdır.
fn tutamaklari_al(pid: u32, degerler: [isize; 6]) -> io::Result<[Tutamak; 6]> {
    // SAFETY: dönen süreç tutamağı `Tutamak` ile kapanır.
    let surec = Tutamak::yeni(unsafe { OpenProcess(PROCESS_DUP_HANDLE, false, pid)? });
    let mut alinan = Vec::with_capacity(6);
    for (i, d) in degerler.into_iter().enumerate() {
        let mut yeni = HANDLE::default();
        // SAFETY: kaynak süreç açık; geçersiz değer hata döndürür. Kopya hemen sahiplenilir.
        let tur = unsafe {
            DuplicateHandle(
                surec.h(),
                HANDLE(d as *mut _),
                GetCurrentProcess(),
                &mut yeni,
                0,
                false,
                DUPLICATE_SAME_ACCESS,
            )?;
            alinan.push(Tutamak::yeni(yeni));
            GetFileType(yeni)
        };
        if i < 3 && tur != FILE_TYPE_PIPE {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    alinan
        .try_into()
        .map_err(|_| io::ErrorKind::InvalidData.into())
}

// ── İstemci ──────────────────────────────────────────────────────────────────────────────────

fn boru_var_mi(ad: &str) -> bool {
    // SAFETY: ad çağrı boyunca yaşar.
    unsafe { WaitNamedPipeW(&HSTRING::from(ad), 1) }.as_bool()
        || io::Error::last_os_error().raw_os_error() != Some(ERROR_FILE_NOT_FOUND.0 as i32)
}

fn baglan(ad: &str) -> io::Result<File> {
    let mut ayar = OpenOptions::new();
    // Kimlik düzeyi: sahte bir sunucu bizim yetkimizle iş yapamaz.
    ayar.access_mode(BAGLANMA_HAKKI)
        .security_qos_flags(SECURITY_IDENTIFICATION.0);
    for _ in 0..4 {
        match ayar.open(ad) {
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) => {
                // SAFETY: ad çağrı boyunca yaşar. Süre dolarsa döngü yeniden dener.
                if !unsafe { WaitNamedPipeW(&HSTRING::from(ad), 500) }.as_bool() {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
            sonuc => return sonuc,
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}

/// İletiyi gönderir; sunucu işi üstlendiyse `Ok`.
fn gonder(ad: &str, ileti: &[u8], one_gecsin: bool) -> io::Result<()> {
    let mut boru = baglan(ad)?;
    if one_gecsin {
        let mut pid = 0u32;
        // SAFETY: boru açık. Öne geçme hakkı verilemezse pencere yalnız görev çubuğunda parlar.
        unsafe {
            if GetNamedPipeServerProcessId(HANDLE(boru.as_raw_handle()), &mut pid).is_ok()
                && let Err(e) = AllowSetForegroundWindow(pid)
            {
                eprintln!("açık pencereye öne geçme hakkı verilemedi: {e}");
            }
        }
    }
    boru.write_all(ileti)?;
    let mut yanit = [0u8; 1];
    boru.read_exact(&mut yanit)?;
    if yanit[0] == 1 {
        Ok(())
    } else {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

/// Çalışan pencereden sekme ister. `true` dönerse bu süreç pencere açmadan çıkmalıdır.
pub fn sekme_iste(dizin: Option<&Path>) -> bool {
    let dizin = dizin.and_then(|d| std::path::absolute(d).ok());
    let ileti = sekme_iletisi(dizin.as_deref());
    Kimlik::oku().is_ok_and(|k| k.hedefler().iter().any(|h| gonder(h, &ileti, true).is_ok()))
}

/// COM'un `-Embedding` ile başlattığı süreç: açık pencere varsa gelen konsolları ona aktarır.
/// `true` dönerse iş bitti, süreç çıkmalı; `false` dönerse pencereyi bu süreç açmalıdır ve
/// aktarılamayan konsol kuyrukta bekler. `birak` COM kaydını geri alır.
pub fn aracilik_et(birak: impl FnOnce()) -> bool {
    let Ok(kimlik) = Kimlik::oku() else {
        return false;
    };
    let hedefler = kimlik.hedefler();
    if !hedefler.iter().any(|h| boru_var_mi(h)) {
        return false;
    }
    let (tx, rx) = mpsc::channel::<()>();
    uyandirici_kur(Box::new(move || {
        // Alıcı düşmüşse aracılık bitmiştir; istek kuyrukta kalır.
        if tx.send(()).is_err() {
            eprintln!("aracılık bitti; yeni konsol kuyrukta bekliyor");
        }
    }));
    let bosalt = || {
        while let Some(devir) = siradakini_al() {
            let ileti = devir_iletisi(&devir);
            if !hedefler.iter().any(|h| gonder(h, &ileti, false).is_ok()) {
                basa_koy(devir);
                return false;
            }
        }
        true
    };
    loop {
        if !bosalt() {
            return false;
        }
        if rx.recv_timeout(ARACI_BOSTA) == Err(RecvTimeoutError::Timeout) {
            birak();
            return bosalt();
        }
    }
}

// ── Sunucu ───────────────────────────────────────────────────────────────────────────────────

/// Bu süreci tek pencerenin sahibi yapar. Aynı yetkide başka sahip varsa hata döner.
///
/// # Hatalar
/// Kimlik okunamaz, boru kurulamaz ya da iş parçacığı başlatılamazsa döner.
pub fn sahiplen() -> io::Result<()> {
    let kimlik = Kimlik::oku()?;
    dinle(
        kimlik.boru(kimlik.yonetici),
        &kimlik.sddl(),
        |istek| match istek {
            Istek::Sekme(d) => {
                SEKME_ISTEKLERI.lock().push(d);
                uyandir();
            }
            Istek::Devir(d) => kuyruga_ekle(d),
        },
    )
}

struct Tanim(PSECURITY_DESCRIPTOR);

// SAFETY: tanım `LocalAlloc` belleğidir, değişmez ve iş parçacığına bağlı değildir.
unsafe impl Send for Tanim {}

impl Drop for Tanim {
    fn drop(&mut self) {
        // SAFETY: bellek `ConvertString…` tarafından ayrıldı ve yalnız burada bırakılır.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

fn ornek_ac(ad: &HSTRING, tanim: &Tanim, ilk: bool) -> io::Result<File> {
    let oz = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: tanim.0.0,
        bInheritHandle: false.into(),
    };
    let mut kip = PIPE_ACCESS_DUPLEX;
    if ilk {
        kip |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    // SAFETY: ad ve güvenlik tanımı çağrı boyunca yaşar; dönen tutamak `File`'a geçer.
    unsafe {
        let h = CreateNamedPipeW(
            ad,
            kip,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            EN_COK_BAGLANTI,
            64,
            EN_COK_ILETI as u32,
            0,
            Some(&oz),
        );
        if h.is_invalid() {
            return Err(io::Error::last_os_error());
        }
        Ok(File::from_raw_handle(h.0))
    }
}

fn dinle(ad: String, sddl: &str, alici: impl Fn(Istek) + Clone + Send + 'static) -> io::Result<()> {
    let ad = HSTRING::from(ad);
    let mut tanim = Tanim(PSECURITY_DESCRIPTOR::default());
    // SAFETY: çıktı işaretçisi yerel; bellek `Tanim` ile bırakılır.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(sddl),
            SDDL_REVISION_1,
            &mut tanim.0,
            None,
        )?;
    }
    let mut sonraki = Some(ornek_ac(&ad, &tanim, true)?);
    std::thread::Builder::new()
        .name("kilim-tek-pencere".into())
        .spawn(move || {
            loop {
                let Some(boru) = sonraki.take().or_else(|| ornek_ac(&ad, &tanim, false).ok())
                else {
                    // Bütün örnekler dolu: biri boşalınca sürer.
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                };
                // SAFETY: boru açık ve eşzamanlı kipte.
                let bagli = unsafe { ConnectNamedPipe(HANDLE(boru.as_raw_handle()), None) };
                if bagli.is_err_and(|e| e.code() != ERROR_PIPE_CONNECTED.to_hresult()) {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                }
                // Sıradaki istemci boruyu yok sanmasın diye yeni örnek hemen açılır; susan bir
                // istemci de ötekileri bekletmesin diye her bağlantı kendi iş parçacığındadır.
                sonraki = ornek_ac(&ad, &tanim, false).ok();
                let alici = alici.clone();
                // Açılamazsa boru kapanır, istemci kendi penceresini açar.
                if let Err(e) = std::thread::Builder::new()
                    .name("kilim-tek-istek".into())
                    .spawn(move || baglantiyi_isle(boru, &alici))
                {
                    eprintln!("tek pencere isteği işlenemedi: {e}");
                }
            }
        })?;
    Ok(())
}

fn baglantiyi_isle(mut boru: File, alici: &impl Fn(Istek)) {
    let mut tampon = vec![0u8; EN_COK_ILETI];
    let h = HANDLE(boru.as_raw_handle());
    let istek = boru.read(&mut tampon).and_then(|n| {
        iletiyi_coz(&tampon[..n], || {
            let mut pid = 0u32;
            // SAFETY: boru bu işlev boyunca açık.
            unsafe { GetNamedPipeClientProcessId(h, &mut pid)? };
            Ok(pid)
        })
    });
    let yanit = match istek {
        Ok(istek) => {
            alici(istek);
            1u8
        }
        Err(e) => {
            eprintln!("tek pencere isteği geri çevrildi: {e}");
            0
        }
    };
    // İstemci yanıtı okuyunca kendi ucunu kapatır; o zaman bu okuma döner ve boru kapanır.
    let son = boru
        .write_all(&[yanit])
        .and_then(|()| boru.read_exact(&mut [0u8; 1]));
    if let Err(e) = son
        && !matches!(
            e.kind(),
            io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe
        )
    {
        eprintln!("tek pencere yanıtı iletilemedi: {e}");
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use windows::Win32::System::Pipes::CreatePipe;

    fn sunucu(ek: &str) -> (String, mpsc::Receiver<Istek>) {
        let k = Kimlik::oku().unwrap();
        let ad = format!("{}-sinama-{}-{ek}", k.boru(k.yonetici), std::process::id());
        let (tx, rx) = mpsc::channel();
        dinle(ad.clone(), &k.sddl(), move |i| tx.send(i).unwrap()).unwrap();
        (ad, rx)
    }

    #[test]
    fn sekme_istegi_yalniz_yerel_dizin_tasir() {
        let (ad, rx) = sunucu("sekme");
        let bekle = || rx.recv_timeout(Duration::from_secs(5)).unwrap();

        gonder(&ad, &sekme_iletisi(None), false).unwrap();
        assert!(matches!(bekle(), Istek::Sekme(None)));
        let d = std::env::temp_dir();
        gonder(&ad, &sekme_iletisi(Some(&d)), false).unwrap();
        assert!(matches!(bekle(), Istek::Sekme(Some(x)) if x == d));

        for kotu in [
            r"\\sunucu\pay",
            r"C:\olmayan\dizin",
            "goreli",
            r"\\?\C:\Windows",
        ] {
            assert!(
                gonder(&ad, &sekme_iletisi(Some(Path::new(kotu))), false).is_err(),
                "{kotu}"
            );
        }
        assert!(gonder(&ad, b"Xcmd /c calc", false).is_err());
        assert!(gonder(&ad, &[b'D', 1, 0, 0], false).is_err());
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn susan_istemci_otekileri_bekletmez_ve_ikinci_sahip_olmaz() {
        let (ad, rx) = sunucu("esik");
        let _susan = baglan(&ad).unwrap();
        gonder(&ad, &sekme_iletisi(None), false).unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());

        let sddl = Kimlik::oku().unwrap().sddl();
        assert!(dinle(ad, &sddl, |_| {}).is_err());
    }

    #[test]
    fn devir_tutamaklari_calisir_halde_gecer() {
        let (ad, rx) = sunucu("devir");
        let boru = || {
            let (mut o, mut y) = (HANDLE::default(), HANDLE::default());
            // SAFETY: çıktı işaretçileri yerel.
            unsafe { CreatePipe(&mut o, &mut y, None, 0).unwrap() };
            (Tutamak::yeni(o), Tutamak::yeni(y))
        };
        let ((o1, y1), (o2, y2), (o3, y3)) = (boru(), boru(), boru());
        let devir = HamDevir {
            tutamaklar: [o1, y2, y3, o3, y1, o2],
            baslik: "çalışan.exe".into(),
            goster: false,
        };
        gonder(&ad, &devir_iletisi(&devir), false).unwrap();
        // Gönderenin kopyaları kapansa da alınanlar yaşar.
        drop(devir);
        let Ok(Istek::Devir(d)) = rx.recv_timeout(Duration::from_secs(5)) else {
            panic!("devir gelmedi");
        };
        assert_eq!(d.baslik, "çalışan.exe");
        assert!(!d.goster);
        let [oku, _, _, _, yaz, _] = d.tutamaklar;
        // SAFETY: tutamaklar sahipli; `File` kopyaları `forget` ile çift kapanmaz.
        unsafe {
            let mut y = std::mem::ManuallyDrop::new(File::from_raw_handle(yaz.h().0));
            let mut o = std::mem::ManuallyDrop::new(File::from_raw_handle(oku.h().0));
            y.write_all(b"selam").unwrap();
            let mut b = [0u8; 5];
            o.read_exact(&mut b).unwrap();
            assert_eq!(&b, b"selam");
        }
    }

    #[test]
    fn boru_olmayan_tutamak_reddedilir() {
        let (ad, _rx) = sunucu("tur");
        let mut ileti = vec![TUR_DEVIR, 1];
        // SAFETY: yalnız kendi sürecimiz açılır.
        let surec = Tutamak::yeni(
            unsafe { OpenProcess(PROCESS_DUP_HANDLE, false, std::process::id()) }.unwrap(),
        );
        for _ in 0..6 {
            ileti.extend((surec.deger() as i64).to_le_bytes());
        }
        assert!(gonder(&ad, &ileti, false).is_err());
    }

    #[test]
    fn yonetici_borusu_yetkisize_ornek_actirmaz() {
        let k = |yonetici| Kimlik {
            sid: "S-1-5-21-1".into(),
            yonetici,
            oturum: 1,
        };
        assert_eq!(
            k(true).sddl(),
            "D:P(A;;GA;;;BA)(A;;0x12019b;;;S-1-5-21-1)S:(ML;;NW;;;ME)"
        );
        assert_eq!(BAGLANMA_HAKKI & 0x4, 0);
        assert_eq!(k(true).hedefler().len(), 1);
        assert_eq!(k(false).hedefler().len(), 2);
    }
}
