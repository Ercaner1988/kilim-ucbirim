//! Kullanıcı veya Alacritty kabuk profili tanımı.

use serde::{Deserialize, Serialize};

/// Kullanıcının `ucbirim.toml` içinde tanımlayabileceği ek/özel kabuk kalıbı.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OzelKabuk {
    pub id: String,
    pub ad: String,
    pub program: String,
    #[serde(default)]
    pub argumanlar: Vec<String>,
    #[serde(default)]
    pub baslangic_dizini: Option<String>,
}
