//! Bildirim alanı (tepsi) simgesi: sol tık, sağ tık menüsü ve ipucu. Ek bağımlılık getirmez;
//! `Shell_NotifyIconW` doğrudan kullanılır. Windows dışında kurulamaz (`Err`).

/// Tepsiden gelen kullanıcı eylemi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TepsiOlayi {
    /// Simgeye sol tıklandı.
    Tik,
    /// Bildirime tıklandı.
    Balon,
    /// Menünün bu sıradaki öğesi seçildi.
    Oge(usize),
}

pub use imp::Tepsi;

#[cfg(not(windows))]
mod imp {
    use super::TepsiOlayi;

    pub struct Tepsi;

    impl Tepsi {
        /// # Hatalar
        /// Bu sistemde tepsi desteği yoktur; her zaman hata döner.
        pub fn kur(_ctx: &egui::Context, _png: &[u8], _ipucu: &str) -> Result<Self, String> {
            Err("tepsi yalnız Windows'ta destekleniyor".into())
        }

        pub fn ogeleri_yaz(&self, _ogeler: &[&str]) {}

        pub fn ipucu_yaz(&self, _ipucu: &str) {}

        pub fn balon(&self, _baslik: &str, _metin: &str) {}

        pub fn al(&self) -> Vec<TepsiOlayi> {
            Vec::new()
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::TepsiOlayi;
    use egui::Context;
    use std::cell::RefCell;
    use std::rc::Rc;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_RESPECT_QUIET_TIME, NIIF_USER, NIM_ADD,
        NIM_DELETE, NIM_MODIFY, NIN_BALLOONUSERCLICK, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const MESAJ: u32 = WM_APP + 0x4B;
    /// `CreateIconFromResourceEx`'in istediği simge biçimi sürümü.
    const SIMGE_SURUMU: u32 = 0x0003_0000;

    struct Durum {
        ctx: Context,
        simge: HICON,
        /// Gezgin yeniden başlayınca yayılan mesaj; simge o zaman yeniden eklenir.
        gorev_cubugu_kuruldu: u32,
        ipucu: RefCell<String>,
        ogeler: RefCell<Vec<String>>,
        olaylar: RefCell<Vec<TepsiOlayi>>,
    }

    pub struct Tepsi {
        hwnd: HWND,
        durum: Rc<Durum>,
    }

    fn genis(metin: &str) -> Vec<u16> {
        metin.encode_utf16().chain([0]).collect()
    }

    /// Metni Windows'un sabit boylu alanına, sonda sıfır kalacak ve çift birimli karakter bölünmeyecek
    /// biçimde sığdırır.
    fn sabit_alan<const N: usize>(metin: &str) -> [u16; N] {
        let mut alan = [0u16; N];
        let mut n = 0;
        for c in metin.chars() {
            if n + c.len_utf16() >= alan.len() {
                break;
            }
            n += c.encode_utf16(&mut alan[n..]).len();
        }
        alan
    }

    impl Durum {
        fn bildir(&self, hwnd: HWND, islem: u32, balon: Option<(&str, &str)>) -> bool {
            let (baslik, metin) = balon.unwrap_or_default();
            let bilgi = if balon.is_some() { NIF_INFO } else { 0 };
            let veri = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | bilgi,
                uCallbackMessage: MESAJ,
                hIcon: self.simge,
                szTip: sabit_alan(&self.ipucu.borrow()),
                szInfoTitle: sabit_alan(baslik),
                szInfo: sabit_alan(metin),
                dwInfoFlags: NIIF_USER | NIIF_RESPECT_QUIET_TIME,
                ..Default::default()
            };
            // SAFETY: `veri` çağrı boyunca canlıdır; `hwnd` ve `simge` bu nesneye aittir.
            unsafe { Shell_NotifyIconW(islem, &veri) != 0 }
        }

        fn olay(&self, olay: TepsiOlayi) {
            self.olaylar.borrow_mut().push(olay);
            self.ctx.request_repaint();
        }

        fn menuyu_ac(&self, hwnd: HWND) {
            let ogeler = self.ogeler.borrow().clone();
            // SAFETY: Menü burada kurulup burada yok edilir; dizgeler `AppendMenuW` boyunca yaşar.
            let secilen = unsafe {
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return;
                }
                for (i, ad) in ogeler.iter().enumerate() {
                    if ad.is_empty() {
                        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                    } else {
                        AppendMenuW(menu, MF_STRING, i + 1, genis(ad).as_ptr());
                    }
                }
                let mut nokta = POINT { x: 0, y: 0 };
                GetCursorPos(&mut nokta);
                // Öne alınmayan pencerenin menüsü dışarı tıklanınca kapanmaz (Win32 kuralı).
                SetForegroundWindow(hwnd);
                let secilen = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                    nokta.x,
                    nokta.y,
                    0,
                    hwnd,
                    std::ptr::null(),
                );
                PostMessageW(hwnd, WM_NULL, 0, 0);
                DestroyMenu(menu);
                secilen
            };
            if let Some(i) = usize::try_from(secilen).ok().and_then(|s| s.checked_sub(1)) {
                self.olay(TepsiOlayi::Oge(i));
            }
        }
    }

    impl Tepsi {
        /// Simgeyi PNG baytlarından kurar. Olay döngüsünü çalıştıran iş parçacığında çağrılmalıdır:
        /// mesajlar o döngüyle dağıtılır.
        ///
        /// # Hatalar
        /// Simge çözülemez, gizli pencere kurulamaz ya da Gezgin simgeyi kabul etmezse döner.
        pub fn kur(ctx: &Context, png: &[u8], ipucu: &str) -> Result<Self, String> {
            let hata = |ne: &str| format!("{ne}: {}", std::io::Error::last_os_error());
            let boy = u32::try_from(png.len()).map_err(|e| e.to_string())?;
            // SAFETY: `png` çağrı boyunca canlıdır ve uzunluğu doğrudur; Windows içeriği kopyalar.
            let simge =
                unsafe { CreateIconFromResourceEx(png.as_ptr(), boy, 1, SIMGE_SURUMU, 0, 0, 0) };
            if simge.is_null() {
                return Err(hata("tepsi simgesi çözülemedi"));
            }
            let sinif = genis("KilimPencereTepsi");
            // SAFETY: Dizgeler çağrılar boyunca yaşar. Sınıf ikinci kez kaydolamazsa var olan
            // aynı sınıf kullanılır. Pencere görünmez ve bu iş parçacığına aittir.
            let (hwnd, gorev_cubugu_kuruldu) = unsafe {
                let ornek = GetModuleHandleW(std::ptr::null());
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(isleyici),
                    hInstance: ornek,
                    lpszClassName: sinif.as_ptr(),
                    ..Default::default()
                });
                let hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    sinif.as_ptr(),
                    std::ptr::null(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    ornek,
                    std::ptr::null(),
                );
                (
                    hwnd,
                    RegisterWindowMessageW(genis("TaskbarCreated").as_ptr()),
                )
            };
            if hwnd.is_null() {
                let e = hata("tepsi penceresi kurulamadı");
                // SAFETY: Simge yukarıda oluşturuldu ve başka sahibi yok.
                unsafe { DestroyIcon(simge) };
                return Err(e);
            }
            let durum = Rc::new(Durum {
                ctx: ctx.clone(),
                simge,
                gorev_cubugu_kuruldu,
                ipucu: RefCell::new(ipucu.to_owned()),
                ogeler: RefCell::new(Vec::new()),
                olaylar: RefCell::new(Vec::new()),
            });
            // SAFETY: İşaretçi `Tepsi::drop` içinde pencere yok edilmeden sıfırlanır; `durum` o ana
            // kadar yaşar. Süzgeç, yönetici yetkili pencereye yetkisiz Gezgin'in mesajını açar.
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, Rc::as_ptr(&durum) as isize);
                for mesaj in [MESAJ, gorev_cubugu_kuruldu] {
                    ChangeWindowMessageFilterEx(hwnd, mesaj, MSGFLT_ALLOW, std::ptr::null_mut());
                }
            }
            let tepsi = Self { hwnd, durum };
            if tepsi.durum.bildir(hwnd, NIM_ADD, None) {
                Ok(tepsi)
            } else {
                Err(hata("simge tepsiye eklenemedi"))
            }
        }

        /// Sağ tık menüsünü değiştirir; boş dizge ayırıcı çizgidir (sırası yine sayılır).
        pub fn ogeleri_yaz(&self, ogeler: &[&str]) {
            *self.durum.ogeler.borrow_mut() = ogeler.iter().map(|s| (*s).to_owned()).collect();
        }

        /// Farenin üstünde beklerken görünen metin; değişmediyse Gezgin'e gidilmez.
        pub fn ipucu_yaz(&self, ipucu: &str) {
            if *self.durum.ipucu.borrow() != ipucu {
                *self.durum.ipucu.borrow_mut() = ipucu.to_owned();
                self.durum.bildir(self.hwnd, NIM_MODIFY, None);
            }
        }

        /// Windows bildirimi gösterir; tıklanırsa [`TepsiOlayi::Balon`] gelir.
        pub fn balon(&self, baslik: &str, metin: &str) {
            self.durum
                .bildir(self.hwnd, NIM_MODIFY, Some((baslik, metin)));
        }

        /// Bekleyen olayları alır. Yeni olay geldiğinde bağlam kendiliğinden uyandırılır.
        pub fn al(&self) -> Vec<TepsiOlayi> {
            std::mem::take(&mut *self.durum.olaylar.borrow_mut())
        }
    }

    impl Drop for Tepsi {
        fn drop(&mut self) {
            self.durum.bildir(self.hwnd, NIM_DELETE, None);
            // SAFETY: Pencere ve simge bu nesneye ait; işaretçi önce sıfırlandığından işleyici
            // yok edilmiş duruma bakmaz.
            unsafe {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                DestroyWindow(self.hwnd);
                DestroyIcon(self.durum.simge);
            }
        }
    }

    unsafe extern "system" fn isleyici(
        hwnd: HWND,
        mesaj: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // SAFETY: Değer ya sıfırdır ya da `Tepsi` yaşadığı sürece geçerli `Rc<Durum>` işaretçisidir;
        // sayaç artırılarak menü döngüsü boyunca da canlı tutulur.
        let durum = unsafe {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Durum;
            if ptr.is_null() {
                return DefWindowProcW(hwnd, mesaj, wparam, lparam);
            }
            Rc::increment_strong_count(ptr);
            Rc::from_raw(ptr)
        };
        if mesaj == MESAJ {
            match lparam as u32 {
                WM_LBUTTONUP => durum.olay(TepsiOlayi::Tik),
                NIN_BALLOONUSERCLICK => durum.olay(TepsiOlayi::Balon),
                WM_RBUTTONUP => durum.menuyu_ac(hwnd),
                _ => {}
            }
            return 0;
        }
        if mesaj == durum.gorev_cubugu_kuruldu {
            durum.bildir(hwnd, NIM_ADD, None);
            return 0;
        }
        // SAFETY: Mesaj olduğu gibi Windows'un öntanımlı işleyicisine geçer.
        unsafe { DefWindowProcW(hwnd, mesaj, wparam, lparam) }
    }

    #[cfg(test)]
    mod sinama {
        use super::*;

        #[test]
        fn uzun_ipucu_sifirla_biter_ve_karakter_bolunmez() {
            let alan: [u16; 128] = sabit_alan(&format!("{}😀", "ş".repeat(126)));
            assert_eq!(alan[125], u16::try_from('ş').unwrap());
            assert_eq!(&alan[126..], &[0, 0]);
            let kisa: [u16; 64] = sabit_alan("Kilim");
            assert_eq!(String::from_utf16_lossy(&kisa[..5]), "Kilim");
            assert_eq!(kisa[5], 0);
        }
    }
}
