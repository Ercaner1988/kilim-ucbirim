//! `ITerminalHandoff3` yerel COM sunucusu.
//!
//! Arayüz tanımı microsoft/terminal `src/host/proxy/ITerminalHandoff.idl` (MIT) dosyasındandır.
//! Süreçler arası sıralama (marshal) Windows Terminal paketindeki `OpenConsoleProxy.dll`
//! proxy/stub kaydıyla yapılır; bu yüzden düzen Windows Terminal'in kurulu olmasını gerektirir.

#![allow(
    non_snake_case,
    clippy::too_many_arguments,
    reason = "COM imzası IDL ile aynı kalmalı"
)]

use crate::DevralmaIstegi;
use crate::pty::{DevralmaPty, Tutamak};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::mpsc;
use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, E_POINTER, HANDLE, S_OK};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoInitializeEx, CoRegisterClassObject,
    CoRevokeClassObject, CoUninitialize, IClassFactory, IClassFactory_Impl, REGCLS_MULTIPLEUSE,
};
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows_core::{
    BOOL, GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, Ref, implement, interface,
};

/// Kilim Uçbirim'in devralma sınıfı. `DelegationTerminal` bu değeri gösterir.
pub const CLSID_KILIM_METIN: &str = "{BF8236FD-E100-494A-AD2A-C6A48F11FAF8}";
const CLSID_KILIM: GUID = GUID::from_u128(0xBF8236FD_E100_494A_AD2A_C6A48F11FAF8);

#[repr(C)]
struct TERMINAL_STARTUP_INFO {
    pszTitle: *const u16, // BSTR: sahibi çağıran
    pszIconPath: *const u16,
    iconIndex: i32,
    dwX: u32,
    dwY: u32,
    dwXSize: u32,
    dwYSize: u32,
    dwXCountChars: u32,
    dwYCountChars: u32,
    dwFillAttribute: u32,
    dwFlags: u32,
    wShowWindow: u16,
}

#[interface("6F23DA90-15C5-4203-9DB0-64E73F1B1B00")]
unsafe trait ITerminalHandoff3: IUnknown {
    unsafe fn EstablishPtyHandoff(
        &self,
        r#in: *mut HANDLE,
        out: *mut HANDLE,
        signal: HANDLE,
        reference: HANDLE,
        server: HANDLE,
        client: HANDLE,
        startup: *const TERMINAL_STARTUP_INFO,
    ) -> HRESULT;
}

/// Henüz okunmaya başlanmamış devir: tutamaklar başka bir Kilim sürecine aktarılabilir.
pub(crate) struct HamDevir {
    /// oku, yaz, sinyal, referans, sunucu, istemci
    pub(crate) tutamaklar: [Tutamak; 6],
    pub(crate) baslik: String,
    pub(crate) goster: bool,
}

type Uyandirici = Box<dyn Fn() + Send + Sync>;

static KUYRUK: Mutex<VecDeque<HamDevir>> = Mutex::new(VecDeque::new());
static UYANDIRICI: Mutex<Option<Uyandirici>> = Mutex::new(None);

/// Yeni istek geldiğinde çağrılacak işlevi kurar; öncekinin yerine geçer.
pub fn uyandirici_kur(f: Uyandirici) {
    *UYANDIRICI.lock() = Some(f);
}

pub(crate) fn uyandir() {
    if let Some(f) = UYANDIRICI.lock().as_ref() {
        f();
    }
}

pub(crate) fn kuyruga_ekle(devir: HamDevir) {
    KUYRUK.lock().push_back(devir);
    uyandir();
}

pub(crate) fn basa_koy(devir: HamDevir) {
    KUYRUK.lock().push_front(devir);
}

pub(crate) fn siradakini_al() -> Option<HamDevir> {
    KUYRUK.lock().pop_front()
}

/// Bekleyen devralma isteklerini kuyruktan alır.
pub fn bekleyenleri_al() -> Vec<DevralmaIstegi> {
    let bekleyen: Vec<_> = KUYRUK.lock().drain(..).collect();
    bekleyen
        .into_iter()
        .filter_map(|d| {
            let pty = DevralmaPty::yeni(d.tutamaklar)
                .inspect_err(|e| eprintln!("devralınan konsol okunamadı: {e}"))
                .ok()?;
            Some(DevralmaIstegi {
                pty,
                baslik: d.baslik,
                goster: d.goster,
            })
        })
        .collect()
}

/// İstemci pencereyi görünür mü istedi? (`STARTF_USESHOWWINDOW` + `SW_*`; simge/gizli değilse evet.)
pub(crate) fn gorunur_mu(bayraklar: u32, sw: u16) -> bool {
    const STARTF_USESHOWWINDOW: u32 = 0x1;
    // SW_HIDE, SW_SHOWMINIMIZED, SW_MINIMIZE, SW_SHOWMINNOACTIVE, SW_FORCEMINIMIZE
    bayraklar & STARTF_USESHOWWINDOW == 0 || !matches!(sw, 0 | 2 | 6 | 7 | 11)
}

/// `[in]` tutamakları çağrı dönünce COM tarafından kapatılır: sahipli kopya al.
fn cogalt(h: HANDLE) -> windows_core::Result<Tutamak> {
    let mut d = HANDLE::default();
    // SAFETY: `h` çağrı süresince geçerli; aynı süreç içinde çoğaltılır.
    unsafe {
        let p = GetCurrentProcess();
        DuplicateHandle(p, h, p, &mut d, 0, false, DUPLICATE_SAME_ACCESS)?;
    }
    Ok(Tutamak::yeni(d))
}

fn boru() -> windows_core::Result<(HANDLE, HANDLE)> {
    let sa = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: false.into(),
    };
    let (mut oku, mut yaz) = (HANDLE::default(), HANDLE::default());
    // SAFETY: çıktı işaretçileri yerel değişkenlerdir.
    unsafe { CreatePipe(&mut oku, &mut yaz, Some(&sa), 0)? };
    Ok((oku, yaz))
}

#[implement(ITerminalHandoff3)]
struct Devralma;

impl ITerminalHandoff3_Impl for Devralma_Impl {
    unsafe fn EstablishPtyHandoff(
        &self,
        r#in: *mut HANDLE,
        out: *mut HANDLE,
        signal: HANDLE,
        reference: HANDLE,
        server: HANDLE,
        client: HANDLE,
        startup: *const TERMINAL_STARTUP_INFO,
    ) -> HRESULT {
        if r#in.is_null() || out.is_null() {
            return E_POINTER;
        }
        // SAFETY: COM sözleşmesi: `startup` boş değilse çağrı boyunca geçerlidir; BSTR'yi yalnız okuruz.
        let baslik = unsafe { startup.as_ref() }
            .filter(|s| !s.pszTitle.is_null())
            // SAFETY: BSTR sıfır sonlu UTF-16'dır.
            .and_then(|s| unsafe { PCWSTR(s.pszTitle).to_string() }.ok())
            .unwrap_or_default();
        // SAFETY: yukarıdakiyle aynı işaretçi; yalnız iki alan okunur.
        let goster =
            unsafe { startup.as_ref() }.is_none_or(|s| gorunur_mu(s.dwFlags, s.wShowWindow));

        let kur = || -> windows_core::Result<([Tutamak; 6], HANDLE, HANDLE)> {
            // Girdi: biz yazarız, konsol okur. Çıktı: konsol yazar, biz okuruz.
            let (pty_girdi, biz_yaz) = boru()?;
            let (biz_oku, pty_cikti) = boru()?;
            let tutamaklar = [
                Tutamak::yeni(biz_oku),
                Tutamak::yeni(biz_yaz),
                cogalt(signal)?,
                cogalt(reference)?,
                cogalt(server)?,
                cogalt(client)?,
            ];
            Ok((tutamaklar, pty_girdi, pty_cikti))
        };
        match kur() {
            Ok((tutamaklar, pty_girdi, pty_cikti)) => {
                // SAFETY: işaretçiler boş değil (yukarıda denetlendi); [out] tutamaklar
                // COM tarafından çağırana aktarılır ve burada kapatılır.
                unsafe {
                    *r#in = pty_girdi;
                    *out = pty_cikti;
                }
                kuyruga_ekle(HamDevir {
                    tutamaklar,
                    baslik,
                    goster,
                });
                S_OK
            }
            Err(e) => e.code(),
        }
    }
}

#[implement(IClassFactory)]
struct Fabrika;

impl IClassFactory_Impl for Fabrika_Impl {
    fn CreateInstance(
        &self,
        dis: Ref<IUnknown>,
        iid: *const GUID,
        nesne: *mut *mut c_void,
    ) -> windows_core::Result<()> {
        if dis.is_some() {
            return Err(windows::Win32::Foundation::CLASS_E_NOAGGREGATION.into());
        }
        let u: IUnknown = Devralma.into();
        // SAFETY: `iid` ve `nesne` COM çağırana aittir ve geçerlidir.
        unsafe { u.query(iid, nesne).ok() }
    }

    fn LockServer(&self, _kilit: BOOL) -> windows_core::Result<()> {
        Ok(())
    }
}

/// Kayıtlı sınıf nesnesini canlı tutar; düşünce kaydı geri alır.
pub struct Dinleyici {
    dur: Option<mpsc::Sender<()>>,
    is: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Dinleyici {
    fn drop(&mut self) {
        self.dur.take();
        if let Some(h) = self.is.take() {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "COM iş parçacığı panikle bitse de dinleyici kapanıyor; bildirilecek yer yok"
            )]
            let _ = h.join();
        }
    }
}

/// Sınıf nesnesini ayrı bir MTA iş parçacığında kaydeder. COM `-Embedding` ile başlattıysa
/// bu, süreç başlar başlamaz çağrılmalıdır (COM kaydı sınırlı süre bekler).
pub fn dinlemeye_basla() -> std::io::Result<Dinleyici> {
    let (hazir_tx, hazir_rx) = mpsc::channel::<Result<(), String>>();
    let (dur_tx, dur_rx) = mpsc::channel::<()>();
    let is = std::thread::Builder::new()
        .name("kilim-devralma-com".into())
        .spawn(move || {
            // SAFETY: bu iş parçacığı yalnız COM kaydı içindir; aşağıda CoUninitialize ile eşlenir.
            if let Err(e) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok() {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "alıcı dinlemeye_basla içinde yanıtı bekliyor; düşmüşse haber verilecek kimse yok"
                )]
                let _ = hazir_tx.send(Err(e.to_string()));
                return;
            }
            let fabrika: IClassFactory = Fabrika.into();
            // SAFETY: fabrika nesnesi kayıt süresince canlıdır (bu iş parçacığında tutulur).
            match unsafe {
                CoRegisterClassObject(
                    &CLSID_KILIM,
                    &fabrika,
                    CLSCTX_LOCAL_SERVER,
                    REGCLS_MULTIPLEUSE,
                )
            } {
                Ok(cerez) => {
                    #[expect(
                        clippy::let_underscore_must_use,
                        reason = "alıcı dinlemeye_basla içinde yanıtı bekliyor; düşmüşse haber verilecek kimse yok"
                    )]
                    let _ = hazir_tx.send(Ok(()));
                    #[expect(
                        clippy::let_underscore_must_use,
                        reason = "Dinleyici düşünce gönderici de düşer; Err beklenen durdurma işaretidir"
                    )]
                    let _ = dur_rx.recv(); // Dinleyici düşene dek bekle.
                    // SAFETY: çerez yukarıdaki başarılı kayıttan gelir.
                    #[expect(
                        clippy::let_underscore_must_use,
                        reason = "süreç kapanırken kaydın geri alınamaması yapılacak bir şey bırakmaz"
                    )]
                    let _ = unsafe { CoRevokeClassObject(cerez) };
                }
                Err(e) => {
                    #[expect(
                        clippy::let_underscore_must_use,
                        reason = "alıcı dinlemeye_basla içinde yanıtı bekliyor; düşmüşse haber verilecek kimse yok"
                    )]
                    let _ = hazir_tx.send(Err(e.to_string()));
                }
            }
            drop(fabrika);
            // SAFETY: yukarıdaki başarılı CoInitializeEx ile eşlenir.
            unsafe { CoUninitialize() };
        })?;
    match hazir_rx.recv() {
        Ok(Ok(())) => Ok(Dinleyici {
            dur: Some(dur_tx),
            is: Some(is),
        }),
        Ok(Err(e)) => Err(std::io::Error::other(e)),
        Err(_) => Err(std::io::Error::other(
            "devralma iş parçacığı beklenmedik biçimde bitti",
        )),
    }
}
