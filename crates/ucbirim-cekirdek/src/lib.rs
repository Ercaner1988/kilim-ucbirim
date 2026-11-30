//! `ucbirim-cekirdek`: `alacritty_terminal` + Windows ConPTY motoru, kabuk algılama,
//! OSC 7 / 9;9 dizin izleme ve güvenli pano/yapıştırma analizi.

pub mod kabuk;
pub mod osc;
pub mod pano;
pub mod pty;

pub use alacritty_terminal;
pub use kabuk::{KabukProfili, KabukTuru, kurulu_kabuklari_algila};
pub use pano::{YapistirmaAnalizi, yapistirma_analiz_et, yolu_alintila};
pub use pty::{
    BolmeOturumu, OturumYazici, UcbirimHatasi, gorunum_noktasi, nokta_sinirla, pencere_boyutu,
};
