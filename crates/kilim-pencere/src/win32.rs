//! Win32 özel çerçeve alt-sınıflama katmanı (`rune` `platform/win32/frame.rs` modeli):
//! - `WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU` korunur.
//! - `WM_NCCALCSIZE` yerel başlık çubuğunu kaldırır, görünmez 4 kenar/köşe boyutlandırmayı
//!   ve `MONITORINFO.rcWork` maksimize sınırlarını korur.
//! - `WM_NCHITTEST` üst çubuk boşluklarını `HTCAPTION`, düğmeleri `HTMINBUTTON` / `HTMAXBUTTON` /
//!   `HTCLOSE` (Windows 11 Snap Layouts!) ve üst kenarı `HTTOP`/`HTTOPLEFT`/`HTTOPRIGHT` döndürür.
//! - `WM_GETMINMAXINFO`, `WM_GETDPISCALEDSIZE` ve `WM_DPICHANGED` çoklu ekran DPI sürüklemelerinde
//!   yükseklik kaymasını önler.

use crate::dugmeler::{BaslikTusuDurumu, DugmeBolgeleri, PencereTusu};
use egui::{Context, Pos2, Rect, ViewportId};

/// Üst çubuktaki etkileşim ve düğme bölgeleri (mantıksal px, pencere sol-üstüne göre).
#[derive(Clone, Debug, Default)]
pub struct BaslikHitBilgisi {
    /// Pencerenin üst çubuk yüksekliği (mantıksal px).
    pub baslik_yuksekligi: f32,
    /// Sağ üst pencere denetim düğmeleri (`HTMINBUTTON`, `HTMAXBUTTON`, `HTCLOSE`).
    pub dugmeler: DugmeBolgeleri,
    /// Başlık içinde `HTCAPTION` OLMAMASI gereken etkileşimli öğeler (sekmeler, `+`, `⌄` vb.).
    pub etkilesimli_alanlar: Vec<Rect>,
    /// Dış kenarlık kalınlığı (mantıksal px).
    pub kenarlik_kalinligi: f32,
    /// Pencere boyutlandırılabilir mi?
    pub boyutlanabilir: bool,
    /// WindowsKilim stilinde `HTMINBUTTON`/`HTMAXBUTTON`/`HTCLOSE` NC mesajları etkin mi?
    pub yerel_baslik_tuslari: bool,
}

pub use imp::*;

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct Win32Cerceve;

    impl Win32Cerceve {
        pub fn kur(_cc: &eframe::CreationContext<'_>, _bilgi: BaslikHitBilgisi) -> Option<Self> {
            None
        }

        pub fn basliktan_kur(
            _ctx: &Context,
            _pencere: ViewportId,
            _baslik: &str,
            _bilgi: BaslikHitBilgisi,
        ) -> Option<Self> {
            None
        }

        pub fn guncelle(&self, _bilgi: BaslikHitBilgisi) {}

        pub fn dugme_durumu(&self) -> BaslikTusuDurumu {
            BaslikTusuDurumu::Bosta
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::birakma::dosyalari_birak;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::cell::{Cell, RefCell};
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt as _;
    use std::path::PathBuf;
    use std::rc::Rc;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmExtendFrameIntoClientArea,
        DwmSetWindowAttribute,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
        ScreenToClient,
    };
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Controls::MARGINS;
    use windows_sys::Win32::UI::HiDpi::{
        AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        ReleaseCapture, SetCapture, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
    };
    use windows_sys::Win32::UI::Shell::{
        ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETAUTOHIDEBAREX, APPBARDATA,
        DefSubclassProc, DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, HDROP,
        RemoveWindowSubclass, SHAppBarMessage, SetWindowSubclass,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const SUBCLASS_ID: usize = 0x4B4C_4D50; // "KLMP"
    const MK_LBUTTON: WPARAM = 0x0001;
    /// `WM_DROPFILES` içeriğini süreçler arasında taşıyan, başlıklarda adı olmayan mesaj.
    const WM_COPYGLOBALDATA: u32 = 0x0049;

    struct Durum {
        ctx: Context,
        pencere: ViewportId,
        hit: RefCell<BaslikHitBilgisi>,
        tus_durumu: Cell<BaslikTusuDurumu>,
        dpi_rect: Cell<Option<RECT>>,
    }

    pub struct Win32Cerceve {
        hwnd: HWND,
        durum: Rc<Durum>,
    }

    impl Win32Cerceve {
        /// `CreationContext` üzerinden `HWND`'yi alır, DWM köşe/gölge stillerini kurar
        /// ve `SetWindowSubclass` bağlar.
        pub fn kur(cc: &eframe::CreationContext<'_>, bilgi: BaslikHitBilgisi) -> Option<Self> {
            let handle = cc.window_handle().ok()?;
            let RawWindowHandle::Win32(win32) = handle.as_raw() else {
                return None;
            };
            let hwnd = win32.hwnd.get() as HWND;
            if hwnd.is_null() {
                return None;
            }
            Self::bagla(hwnd, cc.egui_ctx.clone(), ViewportId::ROOT, bilgi)
        }

        /// Ek pencereler için: eframe onların tutamacını vermez, pencere başlığından bulunur.
        /// Aynı başlıklı pencere başka bir Kilim'in olabilir; yalnız bu iş parçacığınınki alınır.
        pub fn basliktan_kur(
            ctx: &Context,
            pencere: ViewportId,
            baslik: &str,
            bilgi: BaslikHitBilgisi,
        ) -> Option<Self> {
            let genis: Vec<u16> = baslik.encode_utf16().chain([0]).collect();
            let mut hwnd: HWND = std::ptr::null_mut();
            // SAFETY: `genis` sıfırla biter ve çağrılar boyunca yaşar; süreç numarası istenmez.
            unsafe {
                loop {
                    hwnd =
                        FindWindowExW(std::ptr::null_mut(), hwnd, std::ptr::null(), genis.as_ptr());
                    if hwnd.is_null() {
                        return None;
                    }
                    if GetWindowThreadProcessId(hwnd, std::ptr::null_mut()) == GetCurrentThreadId()
                    {
                        break;
                    }
                }
            }
            Self::bagla(hwnd, ctx.clone(), pencere, bilgi)
        }

        fn bagla(
            hwnd: HWND,
            ctx: Context,
            pencere: ViewportId,
            bilgi: BaslikHitBilgisi,
        ) -> Option<Self> {
            // SAFETY: `hwnd` bu iş parçacığına ait canlı bir Win32 penceresidir.
            unsafe {
                let mut stil = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
                stil |= WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
                SetWindowLongPtrW(hwnd, GWL_STYLE, stil as isize);

                let tercih = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    &tercih as *const i32 as *const core::ffi::c_void,
                    size_of::<i32>() as u32,
                );
                let kenar = MARGINS {
                    cxLeftWidth: 0,
                    cxRightWidth: 0,
                    cyTopHeight: 1,
                    cyBottomHeight: 0,
                };
                let _ = DwmExtendFrameIntoClientArea(hwnd, &kenar);

                // Yönetici penceresi, normal yetkili Gezgin'in bıraktığı dosyayı ancak böyle alır.
                for mesaj in [WM_DROPFILES, WM_COPYDATA, WM_COPYGLOBALDATA] {
                    ChangeWindowMessageFilterEx(hwnd, mesaj, MSGFLT_ALLOW, std::ptr::null_mut());
                }
                DragAcceptFiles(hwnd, 1);
            }

            let durum = Rc::new(Durum {
                ctx,
                pencere,
                hit: RefCell::new(bilgi),
                tus_durumu: Cell::new(BaslikTusuDurumu::Bosta),
                dpi_rect: Cell::new(None),
            });
            let veri = Rc::into_raw(durum.clone());

            // SAFETY: `veri` yalnızca `WM_NCDESTROY` içinde alt sınıf kaldırılırken serbest bırakılır.
            if unsafe {
                SetWindowSubclass(hwnd, Some(alt_pencere_isleci), SUBCLASS_ID, veri as usize)
            } == 0
            {
                // SAFETY: Windows'a teslim edilemedi; sahipliği burada geri alıp düşürüyoruz.
                drop(unsafe { Rc::from_raw(veri) });
                return None;
            }

            // SAFETY: Canlı HWND üzerinde çerçeve yeniden hesabı tetiklenir.
            unsafe {
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }

            Some(Self { hwnd, durum })
        }

        pub fn guncelle(&self, bilgi: BaslikHitBilgisi) {
            *self.durum.hit.borrow_mut() = bilgi;
        }

        pub fn dugme_durumu(&self) -> BaslikTusuDurumu {
            self.durum.tus_durumu.get()
        }

        pub fn sistem_menusu_ac(&self, ekran_noktasi: Option<(i32, i32)>) {
            if let Some((x, y)) = ekran_noktasi {
                sistem_menusunu_goster(self.hwnd, x, y);
            }
        }
    }

    unsafe extern "system" fn alt_pencere_isleci(
        hwnd: HWND,
        mesaj: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        veri: usize,
    ) -> LRESULT {
        let ptr = veri as *const Durum;
        if mesaj == WM_NCDESTROY {
            // SAFETY: Alt sınıfı kaldırır ve kurulumdaki `Rc` referansını geri alır.
            unsafe {
                if RemoveWindowSubclass(hwnd, Some(alt_pencere_isleci), SUBCLASS_ID) != 0 {
                    drop(Rc::from_raw(ptr));
                }
                return DefSubclassProc(hwnd, mesaj, wparam, lparam);
            }
        }

        // SAFETY: `ptr`, `WM_NCDESTROY`'a kadar alt sınıf tarafından canlı tutulan `Rc<Durum>`'dur.
        let durum: Rc<Durum> = unsafe {
            Rc::increment_strong_count(ptr);
            Rc::from_raw(ptr)
        };

        // SAFETY: Her dal yalnızca Win32'nin belgelediği mesaj parametrelerini canlı HWND üzerinde okur.
        unsafe {
            match mesaj {
                WM_NCCALCSIZE if wparam != 0 => {
                    let params = &mut *(lparam as *mut NCCALCSIZE_PARAMS);
                    let dis = params.rgrc[0];
                    DefSubclassProc(hwnd, mesaj, wparam, lparam);
                    params.rgrc[0].top = dis.top;
                    if IsZoomed(hwnd) != 0 {
                        maksimize_sigdir(hwnd, &dis, &mut params.rgrc[0]);
                    }
                    return 0;
                }
                WM_NCHITTEST => {
                    let hit = DefSubclassProc(hwnd, mesaj, wparam, lparam);
                    if hit != HTCLIENT as LRESULT {
                        return hit;
                    }
                    let nokta = POINT {
                        x: lparam as i16 as i32,
                        y: (lparam >> 16) as i16 as i32,
                    };
                    return carpisma_testi(&durum, hwnd, nokta) as LRESULT;
                }
                WM_ERASEBKGND => return 1,
                WM_DROPFILES => {
                    let hdrop = wparam as HDROP;
                    let mut nokta = POINT { x: 0, y: 0 };
                    DragQueryPoint(hdrop, &mut nokta);
                    let adet = DragQueryFileW(hdrop, u32::MAX, std::ptr::null_mut(), 0);
                    let mut yollar = Vec::new();
                    for i in 0..adet {
                        let uzunluk = DragQueryFileW(hdrop, i, std::ptr::null_mut(), 0);
                        let mut tampon = vec![0u16; uzunluk as usize + 1];
                        let yazilan =
                            DragQueryFileW(hdrop, i, tampon.as_mut_ptr(), uzunluk + 1) as usize;
                        yollar.push(PathBuf::from(OsString::from_wide(&tampon[..yazilan])));
                    }
                    DragFinish(hdrop);
                    dosyalari_birak(&durum.ctx, durum.pencere, yollar, (nokta.x, nokta.y));
                    return 0;
                }
                WM_NCMOUSEMOVE => {
                    let tus = nc_baslik_tusu(&durum, hwnd, wparam, lparam);
                    if !matches!(durum.tus_durumu.get(), BaslikTusuDurumu::Basili { .. }) {
                        durum_ayarla(
                            &durum,
                            hwnd,
                            tus.map_or(BaslikTusuDurumu::Bosta, BaslikTusuDurumu::Uzerinde),
                        );
                    }
                    if tus.is_some() {
                        let mut track = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE | TME_NONCLIENT,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        TrackMouseEvent(&mut track);
                        return 0;
                    }
                }
                WM_NCMOUSELEAVE
                    if matches!(durum.tus_durumu.get(), BaslikTusuDurumu::Uzerinde(_)) =>
                {
                    durum_ayarla(&durum, hwnd, BaslikTusuDurumu::Bosta);
                }
                WM_MOUSEMOVE => {
                    if let BaslikTusuDurumu::Basili { tus, .. } = durum.tus_durumu.get() {
                        if wparam & MK_LBUTTON == 0 {
                            tusu_birak(&durum, hwnd, tus, false);
                        } else {
                            let p = istemci_noktasi(lparam);
                            let uzerinde = istemci_tusu(&durum, hwnd, p) == Some(tus);
                            durum_ayarla(&durum, hwnd, BaslikTusuDurumu::Basili { tus, uzerinde });
                        }
                        return 0;
                    }
                    if matches!(durum.tus_durumu.get(), BaslikTusuDurumu::Uzerinde(_)) {
                        durum_ayarla(&durum, hwnd, BaslikTusuDurumu::Bosta);
                    }
                }
                WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                    if let Some(tus) = nc_baslik_tusu(&durum, hwnd, wparam, lparam) {
                        durum_ayarla(
                            &durum,
                            hwnd,
                            BaslikTusuDurumu::Basili {
                                tus,
                                uzerinde: true,
                            },
                        );
                        SetCapture(hwnd);
                        return 0;
                    }
                }
                WM_LBUTTONUP => {
                    if let BaslikTusuDurumu::Basili { tus, .. } = durum.tus_durumu.get() {
                        let p = istemci_noktasi(lparam);
                        let uzerinde = istemci_tusu(&durum, hwnd, p) == Some(tus);
                        tusu_birak(&durum, hwnd, tus, uzerinde);
                        return 0;
                    }
                }
                WM_NCLBUTTONUP => {
                    if let BaslikTusuDurumu::Basili { tus, .. } = durum.tus_durumu.get() {
                        let uzerinde = nc_baslik_tusu(&durum, hwnd, wparam, lparam) == Some(tus);
                        tusu_birak(&durum, hwnd, tus, uzerinde);
                        return 0;
                    }
                    if nc_baslik_tusu(&durum, hwnd, wparam, lparam).is_some() {
                        return 0;
                    }
                }
                WM_CAPTURECHANGED | WM_CANCELMODE
                    if matches!(durum.tus_durumu.get(), BaslikTusuDurumu::Basili { .. }) =>
                {
                    durum_ayarla(&durum, hwnd, BaslikTusuDurumu::Bosta);
                    if mesaj == WM_CANCELMODE {
                        ReleaseCapture();
                    }
                }
                WM_NCRBUTTONDOWN | WM_NCRBUTTONDBLCLK
                    if nc_baslik_tusu(&durum, hwnd, wparam, lparam).is_some() =>
                {
                    return 0;
                }
                WM_NCRBUTTONUP => {
                    if nc_baslik_tusu(&durum, hwnd, wparam, lparam).is_some() {
                        return 0;
                    }
                    if wparam == HTCAPTION as WPARAM {
                        let p = istemci_noktasi(lparam);
                        sistem_menusunu_goster(hwnd, p.x, p.y);
                        return 0;
                    }
                }
                WM_NCACTIVATE => return DefSubclassProc(hwnd, mesaj, wparam, -1),
                WM_GETMINMAXINFO => {
                    let bilgi = &mut *(lparam as *mut MINMAXINFO);
                    let (once_min, once_max) = (bilgi.ptMinTrackSize.y, bilgi.ptMaxTrackSize.y);
                    let sonuc = DefSubclassProc(hwnd, mesaj, wparam, lparam);
                    let std_kenar = standart_kenarlar(hwnd, GetDpiForWindow(hwnd));
                    if bilgi.ptMinTrackSize.y != once_min {
                        bilgi.ptMinTrackSize.y = (bilgi.ptMinTrackSize.y - std_kenar.top).max(1);
                    }
                    if bilgi.ptMaxTrackSize.y != once_max {
                        bilgi.ptMaxTrackSize.y = (bilgi.ptMaxTrackSize.y - std_kenar.top).max(1);
                    }
                    return sonuc;
                }
                WM_GETDPISCALEDSIZE if IsZoomed(hwnd) == 0 => {
                    let yeni_dpi = wparam as u32;
                    let (w, h) = istemci_boyutu(hwnd);
                    let eski_dpi = GetDpiForWindow(hwnd).max(1);
                    let oran = f64::from(yeni_dpi) / f64::from(eski_dpi);
                    let kenar = standart_kenarlar(hwnd, yeni_dpi);
                    let cikti = &mut *(lparam as *mut SIZE);
                    cikti.cx = (f64::from(w) * oran).round() as i32 + kenar.left + kenar.right;
                    cikti.cy = (f64::from(h) * oran).round() as i32 + kenar.bottom;
                    return 1;
                }
                WM_DPICHANGED => {
                    if IsZoomed(hwnd) == 0 {
                        durum.dpi_rect.set(Some(*(lparam as *const RECT)));
                    }
                    let sonuc = DefSubclassProc(hwnd, mesaj, wparam, lparam);
                    durum.dpi_rect.set(None);
                    durum.ctx.request_repaint();
                    return sonuc;
                }
                WM_WINDOWPOSCHANGING => {
                    if let Some(r) = durum.dpi_rect.get() {
                        let pos = &mut *(lparam as *mut WINDOWPOS);
                        if pos.flags & SWP_NOMOVE == 0 {
                            (pos.x, pos.y) = (r.left, r.top);
                        }
                        if pos.flags & SWP_NOSIZE == 0 {
                            (pos.cx, pos.cy) = (r.right - r.left, r.bottom - r.top);
                        }
                    }
                }
                _ => {}
            }
            DefSubclassProc(hwnd, mesaj, wparam, lparam)
        }
    }

    fn durum_ayarla(durum: &Durum, hwnd: HWND, yeni: BaslikTusuDurumu) {
        if durum.tus_durumu.replace(yeni) != yeni {
            // SAFETY: Canlı HWND'yi geçersiz kılıp egui'yi yeniden çizime uyandır.
            unsafe {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            durum.ctx.request_repaint();
        }
    }

    fn tusu_birak(durum: &Durum, hwnd: HWND, tus: PencereTusu, uzerinde: bool) {
        durum_ayarla(durum, hwnd, BaslikTusuDurumu::Bosta);
        // SAFETY: Canlı HWND üzerinde fare yakalamayı bırakıp sistem komutunu iletir.
        unsafe {
            ReleaseCapture();
            if !uzerinde {
                return;
            }
            let komut = match tus {
                PencereTusu::Kucult => SC_MINIMIZE,
                PencereTusu::Buyut if IsZoomed(hwnd) != 0 => SC_RESTORE,
                PencereTusu::Buyut => SC_MAXIMIZE,
                PencereTusu::Kapat => SC_CLOSE,
            };
            PostMessageW(hwnd, WM_SYSCOMMAND, komut as WPARAM, 0);
        }
    }

    fn sistem_menusunu_goster(hwnd: HWND, x: i32, y: i32) {
        // SAFETY: Canlı HWND için sistem menüsü alınır ve kullanıcı seçimi `WM_SYSCOMMAND` ile iletilir.
        unsafe {
            let menu = GetSystemMenu(hwnd, 0);
            if menu.is_null() {
                return;
            }
            let buyuk = IsZoomed(hwnd) != 0;
            let stil = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            let ayarla = |oge: u32, etkin: bool| {
                EnableMenuItem(
                    menu,
                    oge,
                    MF_BYCOMMAND | if etkin { MF_ENABLED } else { MF_GRAYED },
                );
            };
            ayarla(SC_RESTORE, buyuk);
            ayarla(SC_MOVE, !buyuk);
            ayarla(SC_SIZE, !buyuk && stil & WS_THICKFRAME != 0);
            ayarla(SC_MINIMIZE, stil & WS_MINIMIZEBOX != 0);
            ayarla(SC_MAXIMIZE, !buyuk && stil & WS_MAXIMIZEBOX != 0);
            ayarla(SC_CLOSE, true);
            SetMenuDefaultItem(menu, SC_CLOSE, 0);
            let secilen = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                x,
                y,
                0,
                hwnd,
                std::ptr::null(),
            );
            if secilen != 0 && IsWindow(hwnd) != 0 {
                PostMessageW(hwnd, WM_SYSCOMMAND, secilen as WPARAM, 0);
            }
        }
    }

    fn carpisma_testi(durum: &Durum, hwnd: HWND, mut nokta: POINT) -> u32 {
        // SAFETY: Canlı HWND üzerinde ekran -> istemci koordinat dönüşümü ve pencere durumu.
        let (dpi, buyuk, (w, h)) = unsafe {
            ScreenToClient(hwnd, &mut nokta);
            (
                GetDpiForWindow(hwnd).max(96),
                IsZoomed(hwnd) != 0,
                istemci_boyutu(hwnd),
            )
        };
        let olcek = dpi as f32 / 96.0;
        let kenar = cerceve_kalinligi(dpi);
        let bilgi = durum.hit.borrow();

        // 4 kenar ve 4 köşe (maksimize değilken; yan/alt kenarlar DWM tarafından da yakalanır
        // ancak istemci içine taşan ilk birkaç pikselin de tutarlı yakalanması pürüzsüzlük sağlar).
        if !buyuk && bilgi.boyutlanabilir {
            let sol = nokta.x >= 0 && nokta.x < kenar;
            let sag = nokta.x >= w - kenar && nokta.x < w;
            let ust = nokta.y >= 0 && nokta.y < kenar;
            let alt = nokta.y >= h - kenar && nokta.y < h;
            match (sol, sag, ust, alt) {
                (true, _, true, _) => return HTTOPLEFT,
                (_, true, true, _) => return HTTOPRIGHT,
                (true, _, _, true) => return HTBOTTOMLEFT,
                (_, true, _, true) => return HTBOTTOMRIGHT,
                (_, _, true, _) => return HTTOP,
                (true, _, _, _) => return HTLEFT,
                (_, true, _, _) => return HTRIGHT,
                (_, _, _, true) => return HTBOTTOM,
                _ => {}
            }
        }

        let mantiksal = Pos2::new(nokta.x as f32 / olcek, nokta.y as f32 / olcek);

        if bilgi.yerel_baslik_tuslari {
            if bilgi.dugmeler.kucult.is_some_and(|r| r.contains(mantiksal)) {
                return HTMINBUTTON;
            }
            if bilgi.dugmeler.buyut.is_some_and(|r| r.contains(mantiksal)) {
                return HTMAXBUTTON;
            }
            if bilgi.dugmeler.kapat.is_some_and(|r| r.contains(mantiksal)) {
                return HTCLOSE;
            }
        }

        let baslik_alti = bilgi.kenarlik_kalinligi + bilgi.baslik_yuksekligi;
        if mantiksal.y >= bilgi.kenarlik_kalinligi && mantiksal.y <= baslik_alti {
            if bilgi
                .etkilesimli_alanlar
                .iter()
                .any(|r| r.contains(mantiksal))
            {
                return HTCLIENT;
            }
            if bilgi.dugmeler.kucult.is_some_and(|r| r.contains(mantiksal))
                || bilgi.dugmeler.buyut.is_some_and(|r| r.contains(mantiksal))
                || bilgi.dugmeler.kapat.is_some_and(|r| r.contains(mantiksal))
            {
                return HTCLIENT;
            }
            return HTCAPTION;
        }

        HTCLIENT
    }

    fn nc_baslik_tusu(
        durum: &Durum,
        hwnd: HWND,
        hit: WPARAM,
        lparam: LPARAM,
    ) -> Option<PencereTusu> {
        let beklenen = match hit as u32 {
            HTMINBUTTON => PencereTusu::Kucult,
            HTMAXBUTTON => PencereTusu::Buyut,
            HTCLOSE => PencereTusu::Kapat,
            _ => return None,
        };
        let mut p = istemci_noktasi(lparam);
        // SAFETY: Canlı HWND üzerinde ekran -> istemci koordinatı.
        unsafe {
            ScreenToClient(hwnd, &mut p);
        }
        (istemci_tusu(durum, hwnd, p) == Some(beklenen)).then_some(beklenen)
    }

    fn istemci_tusu(durum: &Durum, hwnd: HWND, nokta: POINT) -> Option<PencereTusu> {
        let bilgi = durum.hit.borrow();
        if !bilgi.yerel_baslik_tuslari {
            return None;
        }
        // SAFETY: Canlı HWND'nin DPI ölçeği.
        let dpi = unsafe { GetDpiForWindow(hwnd).max(96) };
        let olcek = dpi as f32 / 96.0;
        let mantiksal = Pos2::new(nokta.x as f32 / olcek, nokta.y as f32 / olcek);
        if bilgi.dugmeler.kucult.is_some_and(|r| r.contains(mantiksal)) {
            Some(PencereTusu::Kucult)
        } else if bilgi.dugmeler.buyut.is_some_and(|r| r.contains(mantiksal)) {
            Some(PencereTusu::Buyut)
        } else if bilgi.dugmeler.kapat.is_some_and(|r| r.contains(mantiksal)) {
            Some(PencereTusu::Kapat)
        } else {
            None
        }
    }

    fn istemci_noktasi(lparam: LPARAM) -> POINT {
        POINT {
            x: lparam as i16 as i32,
            y: (lparam >> 16) as i16 as i32,
        }
    }

    fn cerceve_kalinligi(dpi: u32) -> i32 {
        // SAFETY: Sistem metriklerini okur.
        unsafe {
            GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
        }
    }

    fn standart_kenarlar(hwnd: HWND, dpi: u32) -> RECT {
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: Canlı HWND stillerini okuyup geçici `r` dikdörtgenini doldurur.
        unsafe {
            let stil = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            AdjustWindowRectExForDpi(&mut r, stil, 0, ex, dpi);
        }
        RECT {
            left: -r.left,
            top: -r.top,
            right: r.right,
            bottom: r.bottom,
        }
    }

    fn maksimize_sigdir(hwnd: HWND, dis: &RECT, istemci: &mut RECT) {
        // SAFETY: Canlı HWND için monitör çalışma alanı ve otomatik gizlenen görev çubuğu denetimi.
        unsafe {
            istemci.top += cerceve_kalinligi(GetDpiForWindow(hwnd));
            let monitor = MonitorFromRect(dis, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return;
            }
            for kenar in [ABE_TOP, ABE_LEFT, ABE_BOTTOM, ABE_RIGHT] {
                let mut bar: APPBARDATA = std::mem::zeroed();
                bar.cbSize = size_of::<APPBARDATA>() as u32;
                bar.uEdge = kenar;
                bar.rc = info.rcMonitor;
                let bulunan = SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut bar) as HWND;
                if bulunan.is_null() || IsWindow(bulunan) == 0 {
                    continue;
                }
                match kenar {
                    ABE_TOP => istemci.top += 1,
                    ABE_LEFT => istemci.left += 1,
                    ABE_BOTTOM => istemci.bottom -= 1,
                    _ => istemci.right -= 1,
                }
            }
        }
    }

    fn istemci_boyutu(hwnd: HWND) -> (i32, i32) {
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: Canlı HWND'nin istemci dikdörtgenini doldurur.
        unsafe {
            GetClientRect(hwnd, &mut r);
        }
        (r.right - r.left, r.bottom - r.top)
    }
}
