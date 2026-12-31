//! `ucbirim-cekirdek`: `alacritty_terminal` + Windows ConPTY motoru, kabuk algılama,
//! OSC 7 / 9;9 dizin izleme ve güvenli pano/yapıştırma analizi.

mod is_takibi;
pub mod kabuk;
pub mod oneri;
pub mod osc;
pub mod pano;
pub mod powershell;
pub mod pty;
mod uyandirma;

pub use alacritty_terminal;
pub use is_takibi::BitenIs;
pub use kabuk::{KabukProfili, KabukTuru, kurulu_kabuklari_algila};
pub use oneri::soluk_oneri;
pub use pano::{YapistirmaAnalizi, koseli_yapistirma_metni, yapistirma_analiz_et, yolu_alintila};
pub use powershell::{powershell_ekleme_metni, powershell_isteminde_mi};
pub use pty::{
    BolmeOturumu, OturumYazici, UcbirimHatasi, gorunum_noktasi, nokta_sinirla, pencere_boyutu,
};
pub use uyandirma::uyandirma_hedefi_yaz;
