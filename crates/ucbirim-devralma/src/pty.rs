//! Devralınan ConPTY borularını `alacritty_terminal` PTY arayüzleriyle sarmalar.
//!
//! `alacritty_terminal::tty::Pty` hazır borulardan kurulamıyor (kurucusu özel); bu tür aynı
//! sözleşmeyi (`EventedReadWrite` + `EventedPty` + `OnResize`) kendi iş parçacıklarıyla sağlar.
//! Engelleyen okuma/yazma ayrı iş parçacıklarında yapılır, hazır olunca IOCP poller'ına
//! tamamlanma paketi gönderilir (alacritty'nin `blocking.rs` yaklaşımıyla aynı).

use alacritty_terminal::event::{OnResize, WindowSize};
use alacritty_terminal::tty::{
    ChildEvent, EventedPty, EventedReadWrite, PTY_CHILD_EVENT_TOKEN, PTY_READ_WRITE_TOKEN,
};
use parking_lot::Mutex;
use polling::os::iocp::{CompletionPacket, PollerIocpExt};
use polling::{Event, PollMode, Poller};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::io::{self, ErrorKind, Read, Write};
use std::os::windows::process::ExitStatusExt;
use std::process::ExitStatus;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{ReadFile, WriteFile};
use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForMultipleObjects};

/// ConPTY sinyal borusu: pencere boyutu değişti (`PTY_SIGNAL_RESIZE_WINDOW`).
const SINYAL_BOYUTLA: u16 = 8;

/// Sahipli Win32 tutamağı; düşünce kapanır. Tutamak değeri iş parçacıkları arasında taşınabilir.
pub(crate) struct Tutamak(isize);

// SAFETY: Win32 tutamakları süreç genelidir; iş parçacığına bağlı değildir.
unsafe impl Send for Tutamak {}
// SAFETY: yalnız değer okunur; eşzamanlı kapatma Drop ile tektir.
unsafe impl Sync for Tutamak {}

impl Tutamak {
    pub(crate) fn yeni(h: HANDLE) -> Self {
        Self(h.0 as isize)
    }

    fn h(&self) -> HANDLE {
        HANDLE(self.0 as *mut c_void)
    }
}

impl Drop for Tutamak {
    fn drop(&mut self) {
        if self.0 != 0 && self.0 != -1 {
            // SAFETY: tutamak bu türe aittir ve yalnız burada kapatılır.
            #[expect(
                clippy::let_underscore_must_use,
                reason = "Drop içinde kapatma hatası bildirilemez; tutamak zaten bırakılıyor"
            )]
            let _ = unsafe { CloseHandle(self.h()) };
        }
    }
}

/// Okuma iş parçacığı, yazma iş parçacığı ve izleyici arasındaki ortak durum.
#[derive(Default)]
struct Ortak {
    veri: Mutex<VecDeque<u8>>,
    okuma_bitti: Mutex<bool>,
    cikis: Mutex<Option<Option<ExitStatus>>>,
    ilgi: Mutex<Option<(Arc<Poller>, Event)>>,
}

impl Ortak {
    fn gonder(&self, anahtar: usize, okunur: bool, yazilir: bool) {
        if let Some((poller, ilgi)) = self.ilgi.lock().as_ref() {
            let mut e = *ilgi;
            e.key = anahtar;
            e.readable &= okunur;
            e.writable &= yazilir;
            if e.readable || e.writable || anahtar == PTY_CHILD_EVENT_TOKEN {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "poller yalnız döngü kapanırken düşer; o zaman uyandırılacak kimse yok"
                )]
                let _ = poller.post(CompletionPacket::new(e));
            }
        }
    }
}

pub struct Okuyucu(Arc<Ortak>);

impl Read for Okuyucu {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut veri = self.0.veri.lock();
        if veri.is_empty() {
            return if *self.0.okuma_bitti.lock() {
                Ok(0)
            } else {
                Err(ErrorKind::WouldBlock.into())
            };
        }
        let n = buf.len().min(veri.len());
        for (hedef, kaynak) in buf.iter_mut().zip(veri.drain(..n)) {
            *hedef = kaynak;
        }
        Ok(n)
    }
}

pub struct Yazici(Sender<Vec<u8>>);

impl Write for Yazici {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0
            .send(buf.to_vec())
            .map(|()| buf.len())
            .map_err(|_| io::Error::from(ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Devralınan konsol oturumu.
pub struct DevralmaPty {
    ortak: Arc<Ortak>,
    okuyucu: Okuyucu,
    yazici: Yazici,
    sinyal: Tutamak,
    /// Konsol sürücüsü oturum referansı: tutulduğu sürece oturum yaşar.
    _referans: Tutamak,
}

impl DevralmaPty {
    /// `oku`: konsol çıktısını okuduğumuz uç, `yaz`: girdi yazdığımız uç. Diğerleri
    /// `EstablishPtyHandoff`'tan çoğaltılmış sahipli tutamaklardır.
    pub(crate) fn yeni(
        oku: Tutamak,
        yaz: Tutamak,
        sinyal: Tutamak,
        referans: Tutamak,
        sunucu: Tutamak,
        istemci: Tutamak,
    ) -> io::Result<Self> {
        let ortak = Arc::new(Ortak::default());

        let o = ortak.clone();
        std::thread::Builder::new()
            .name("kilim-devralma-oku".into())
            .spawn(move || okuma_dongusu(&oku, &o))?;

        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        std::thread::Builder::new()
            .name("kilim-devralma-yaz".into())
            .spawn(move || {
                for parca in rx {
                    if !tumunu_yaz(yaz.h(), &parca) {
                        break;
                    }
                }
            })?;

        let o = ortak.clone();
        std::thread::Builder::new()
            .name("kilim-devralma-izle".into())
            .spawn(move || cikisi_izle(&istemci, &sunucu, &o))?;

        Ok(Self {
            okuyucu: Okuyucu(ortak.clone()),
            yazici: Yazici(tx),
            ortak,
            sinyal,
            _referans: referans,
        })
    }
}

fn okuma_dongusu(oku: &Tutamak, ortak: &Ortak) {
    let mut tampon = vec![0u8; 0x10_000];
    loop {
        let mut n = 0u32;
        // SAFETY: `oku` bu iş parçacığına ait açık bir boru ucudur.
        let sonuc = unsafe { ReadFile(oku.h(), Some(&mut tampon), Some(&mut n), None) };
        if sonuc.is_err() || n == 0 {
            break;
        }
        ortak.veri.lock().extend(&tampon[..n as usize]);
        ortak.gonder(PTY_READ_WRITE_TOKEN, true, false);
    }
    *ortak.okuma_bitti.lock() = true;
    ortak.gonder(PTY_READ_WRITE_TOKEN, true, false);
}

fn tumunu_yaz(h: HANDLE, mut veri: &[u8]) -> bool {
    while !veri.is_empty() {
        let mut n = 0u32;
        // SAFETY: `h` yazma iş parçacığına ait açık bir boru ucudur.
        if unsafe { WriteFile(h, Some(veri), Some(&mut n), None) }.is_err() || n == 0 {
            return false;
        }
        veri = &veri[n as usize..];
    }
    true
}

fn cikisi_izle(istemci: &Tutamak, sunucu: &Tutamak, ortak: &Ortak) {
    let tutamaklar = [istemci.h(), sunucu.h()];
    // SAFETY: iki tutamak da açık süreç tutamağıdır ve bu iş parçacığına aittir.
    let sonuc = unsafe { WaitForMultipleObjects(&tutamaklar, false, INFINITE) };
    let durum = (sonuc == WAIT_OBJECT_0).then(|| {
        let mut kod = 0u32;
        // SAFETY: istemci süreç tutamağı açık ve sinyallenmiş.
        unsafe { GetExitCodeProcess(istemci.h(), &mut kod) }
            .ok()
            .map(|()| ExitStatus::from_raw(kod))
    });
    *ortak.cikis.lock() = Some(durum.flatten());
    ortak.gonder(PTY_CHILD_EVENT_TOKEN, true, true);
}

impl EventedReadWrite for DevralmaPty {
    type Reader = Okuyucu;
    type Writer = Yazici;

    unsafe fn register(&mut self, poll: &Arc<Poller>, ilgi: Event, _: PollMode) -> io::Result<()> {
        self.reregister(poll, ilgi, PollMode::Level)
    }

    fn reregister(&mut self, poll: &Arc<Poller>, ilgi: Event, _: PollMode) -> io::Result<()> {
        *self.ortak.ilgi.lock() = Some((poll.clone(), ilgi));
        // Düzey kipi: hazır olan her şey için hemen paket gönder.
        if !self.ortak.veri.lock().is_empty() || *self.ortak.okuma_bitti.lock() {
            self.ortak.gonder(PTY_READ_WRITE_TOKEN, true, false);
        }
        if ilgi.writable {
            // Yazma kanala gider, hiç bloklamaz.
            self.ortak.gonder(PTY_READ_WRITE_TOKEN, false, true);
        }
        if self.ortak.cikis.lock().is_some() {
            self.ortak.gonder(PTY_CHILD_EVENT_TOKEN, true, true);
        }
        Ok(())
    }

    fn deregister(&mut self, _: &Arc<Poller>) -> io::Result<()> {
        *self.ortak.ilgi.lock() = None;
        Ok(())
    }

    fn reader(&mut self) -> &mut Okuyucu {
        &mut self.okuyucu
    }

    fn writer(&mut self) -> &mut Yazici {
        &mut self.yazici
    }
}

impl EventedPty for DevralmaPty {
    fn next_child_event(&mut self) -> Option<ChildEvent> {
        self.ortak.cikis.lock().take().map(ChildEvent::Exited)
    }
}

/// ConPTY sinyal iletisi: `u16 kod, u16 sütun, u16 satır` (küçük uçlu).
pub(crate) fn boyut_iletisi(sutun: u16, satir: u16) -> [u8; 6] {
    let mut b = [0u8; 6];
    b[..2].copy_from_slice(&SINYAL_BOYUTLA.to_le_bytes());
    b[2..4].copy_from_slice(&sutun.to_le_bytes());
    b[4..].copy_from_slice(&satir.to_le_bytes());
    b
}

impl OnResize for DevralmaPty {
    fn on_resize(&mut self, boyut: WindowSize) {
        let ileti = boyut_iletisi(boyut.num_cols.max(1), boyut.num_lines.max(1));
        // Sinyal borusu kırıksa konsol kapanmıştır; çıkış olayı ayrıca gelir.
        let _ = tumunu_yaz(self.sinyal.h(), &ileti);
    }
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn boyut_iletisi_kucuk_uclu() {
        assert_eq!(boyut_iletisi(120, 30), [8, 0, 120, 0, 30, 0]);
    }

    #[test]
    fn bos_okuyucu_bekletir_kapaninca_sifir_doner() {
        let ortak = Arc::new(Ortak::default());
        let mut o = Okuyucu(ortak.clone());
        let mut b = [0u8; 4];
        assert_eq!(
            o.read(&mut b).map_err(|e| e.kind()),
            Err(ErrorKind::WouldBlock)
        );
        ortak.veri.lock().extend(b"abcdef");
        assert_eq!(o.read(&mut b).ok(), Some(4));
        assert_eq!(&b, b"abcd");
        *ortak.okuma_bitti.lock() = true;
        assert_eq!(o.read(&mut b).ok(), Some(2));
        assert_eq!(o.read(&mut b).ok(), Some(0));
    }
}
