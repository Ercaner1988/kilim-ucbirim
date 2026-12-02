//! `ucbirim-devralma`: Kilim Uçbirim'in Windows varsayılan uçbirim olabilmesi için
//! `ITerminalHandoff3` COM sunucusu ve devralınan konsol oturumunu `alacritty_terminal`'in
//! PTY arayüzleriyle sarmalayan [`DevralmaPty`].
//!
//! Akış: bir konsol programı pencere açmak istediğinde gelen kutusu conhost,
//! `HKCU\Console\%%Startup\DelegationConsole` (Windows Terminal'in OpenConsole'u) bileşenine,
//! o da `DelegationTerminal` CLSID'ine ([`CLSID_KILIM`]) devreder. COM, Kilim'i `-Embedding`
//! ile başlatır ya da çalışan örneğin kayıtlı sınıf nesnesini kullanır. Gelen istekler bir
//! kuyrukta birikir; arayüz her karede [`bekleyenleri_al`] ile alır ve sekme açar.

#[cfg(windows)]
mod pty;
#[cfg(windows)]
mod sunucu;

#[cfg(windows)]
pub use pty::DevralmaPty;
#[cfg(windows)]
pub use sunucu::{CLSID_KILIM_METIN, Dinleyici, bekleyenleri_al, dinlemeye_basla, uyandirici_kur};

/// Devralınan bir konsol oturumu isteği.
#[cfg(windows)]
pub struct DevralmaIstegi {
    pub pty: DevralmaPty,
    /// Konsolun başlangıç başlığı (çoğunlukla çalıştırılan programın yolu).
    pub baslik: String,
}

/// COM'un yerel sunucu başlatırken verdiği argüman (`-Embedding` / `/Embedding`).
pub fn gomulu_baslatma_mi<I: IntoIterator<Item = S>, S: AsRef<std::ffi::OsStr>>(
    argumanlar: I,
) -> bool {
    argumanlar.into_iter().any(|a| {
        let a = a.as_ref().to_string_lossy();
        a.eq_ignore_ascii_case("-Embedding") || a.eq_ignore_ascii_case("/Embedding")
    })
}

#[cfg(test)]
mod sinama {
    use super::gomulu_baslatma_mi;

    #[test]
    fn embedding_argumani_taninir() {
        assert!(gomulu_baslatma_mi(["kilim-ucbirim.exe", "-Embedding"]));
        assert!(gomulu_baslatma_mi(["x", "/embedding"]));
        assert!(!gomulu_baslatma_mi(["x", "--dizin", "C:\\"]));
    }
}
