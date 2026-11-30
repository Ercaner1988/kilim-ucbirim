//! Kilim Uçbirim yerel komut köprüsü.
//!
//! Köprü **varsayılan olarak kapalıdır**. Açıldığında yalnız geri döngü adresinde
//! (`127.0.0.1`) dinler ve her bağlantıda `%APPDATA%\kilim-ucbirim\kopru.json`
//! dosyasındaki jetonu ister; jeton eşleşmezse bağlantı hiç istek almadan kapatılır.
//!
//! Bu katman ağır bağımlılık taşımaz: `alacritty_terminal`, `egui` veya `wgpu`
//! bilmez. Böylece ince CLI istemcisi GUI kütüphanelerini derlemek zorunda kalmaz.
//!
//! # Sınırlar
//! - Komut çıktısı [`CiktiTamponu`] ile son `N` bayta kırpılır.
//! - Her istek [`Sinirlar`] ile süre ve boyut olarak sınırlanır ve
//!   [`Sinirlar::sinirla`] üst sınırların üzerine çıkmayı engeller.
//! - Köprü yeni yetki vermez: bağlanan istemci kabukta kullanıcının kendi
//!   yetkileriyle çalışır. Bu yüzden jeton bir yetki sınırı değil, kaza
//!   önleyicidir.

pub mod ansi;
pub mod istemci;
mod jeton;
pub mod protokol;
pub mod sunucu;
pub mod tampon;

pub use ansi::ansi_temizle;
pub use istemci::{Istemci, IstemciHatasi};
pub use jeton::{jeton_uret, kopru_dosya_yolu, KopruDosyasi};
pub use protokol::{satir_oku, satir_yaz, Istek, OturumBilgisi, Sinirlar, Yanit};
pub use sunucu::{Isleyici, Sunucu, SunucuHatasi};
pub use tampon::CiktiTamponu;
