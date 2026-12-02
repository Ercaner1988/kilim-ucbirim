//! OSC 7 (`file://...`) ve Windows ConPTY OSC 9;9 (`9;9;"..."`) akışından geçerli
//! çalışma dizini izleme; `alacritty_terminal::tty::Pty` okuyucusunu şeffaf sarar.

use egui::Context;
use parking_lot::Mutex;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TaramaDurumu {
    Normal,
    Esc,
    Osc,
    OscEsc,
}

/// PTY bayt akışını değiştirmeden okuyup OSC 7 / OSC 9;9 dizin bildirimlerini yakalar.
pub struct OscTarayici {
    durum: TaramaDurumu,
    tampon: Vec<u8>,
    en_cok_uzunluk: usize,
}

impl Default for OscTarayici {
    fn default() -> Self {
        Self {
            durum: TaramaDurumu::Normal,
            tampon: Vec::with_capacity(256),
            en_cok_uzunluk: 2048,
        }
    }
}

impl OscTarayici {
    /// Gelen bayt dilimini tarar ve yakalanan geçerli dizin yollarını döndürür.
    pub fn besle(&mut self, baytlar: &[u8]) -> Vec<PathBuf> {
        let mut bulunan = Vec::new();
        for &b in baytlar {
            match self.durum {
                TaramaDurumu::Normal => {
                    if b == 0x1B {
                        self.durum = TaramaDurumu::Esc;
                    }
                }
                TaramaDurumu::Esc => {
                    if b == b']' {
                        self.tampon.clear();
                        self.durum = TaramaDurumu::Osc;
                    } else if b == 0x1B {
                        self.durum = TaramaDurumu::Esc;
                    } else {
                        self.durum = TaramaDurumu::Normal;
                    }
                }
                TaramaDurumu::Osc => {
                    if b == 0x07 {
                        if let Some(p) = osc_dizin_coz(&self.tampon) {
                            bulunan.push(p);
                        }
                        self.tampon.clear();
                        self.durum = TaramaDurumu::Normal;
                    } else if b == 0x1B {
                        self.durum = TaramaDurumu::OscEsc;
                    } else if self.tampon.len() < self.en_cok_uzunluk {
                        self.tampon.push(b);
                    } else {
                        self.tampon.clear();
                        self.durum = TaramaDurumu::Normal;
                    }
                }
                TaramaDurumu::OscEsc => {
                    if b == b'\\' {
                        if let Some(p) = osc_dizin_coz(&self.tampon) {
                            bulunan.push(p);
                        }
                        self.tampon.clear();
                        self.durum = TaramaDurumu::Normal;
                    } else {
                        self.tampon.clear();
                        self.durum = if b == 0x1B {
                            TaramaDurumu::Esc
                        } else {
                            TaramaDurumu::Normal
                        };
                    }
                }
            }
        }
        bulunan
    }
}

/// `OSC 7;file://...` veya `OSC 9;9;"..."` dizin yolunu ayrıştırır.
pub fn osc_dizin_coz(ham: &[u8]) -> Option<PathBuf> {
    let metin = std::str::from_utf8(ham).ok()?.trim();
    if let Some(uri) = metin.strip_prefix("7;") {
        return file_uri_coz(uri);
    }
    if let Some(yol) = metin.strip_prefix("9;9;") {
        let temiz = yol.trim().trim_matches('"');
        if temiz.is_empty() {
            return None;
        }
        return Some(PathBuf::from(temiz));
    }
    None
}

fn file_uri_coz(uri: &str) -> Option<PathBuf> {
    let yol_kismi = {
        let rest = uri.strip_prefix("file://")?;
        let ilk_slash = rest.find('/')?;
        &rest[ilk_slash..]
    };

    let cozulmus = percent_decode(yol_kismi)?;
    #[cfg(windows)]
    {
        let duzeltilmis = if cozulmus.starts_with('/') && cozulmus.as_bytes().get(2) == Some(&b':')
        {
            &cozulmus[1..]
        } else {
            &cozulmus
        };
        let win_yol = duzeltilmis.replace('/', "\\");
        if win_yol.is_empty() {
            None
        } else {
            Some(PathBuf::from(win_yol))
        }
    }
    #[cfg(not(windows))]
    {
        if cozulmus.is_empty() {
            None
        } else {
            Some(PathBuf::from(cozulmus))
        }
    }
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16)?;
            let h2 = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((h1 << 4) | h2) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `alacritty_terminal::tty::Pty` okuyucusunu sarıp OSC dizin güncellemelerini aktarır.
pub struct OscOkuyucu<R: Read> {
    ic: R,
    tarayici: OscTarayici,
    dizin: Arc<Mutex<PathBuf>>,
    ctx: Context,
}

impl<R: Read> OscOkuyucu<R> {
    pub fn yeni(ic: R, dizin: Arc<Mutex<PathBuf>>, ctx: Context) -> Self {
        Self {
            ic,
            tarayici: OscTarayici::default(),
            dizin,
            ctx,
        }
    }
}

impl<R: Read> Read for OscOkuyucu<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.ic.read(buf)?;
        if n > 0 {
            let bulunan = self.tarayici.besle(&buf[..n]);
            if let Some(son) = bulunan.into_iter().rev().find(|p| p.is_dir()) {
                let mut kilit = self.dizin.lock();
                if *kilit != son {
                    *kilit = son;
                    self.ctx.request_repaint();
                }
            }
        }
        Ok(n)
    }
}

/// Başlık dizgesi geçerli bir yerel dizin yoluysa döndürür (ör. bazı Windows kabukları).
pub fn basliktan_dizin_cikar(baslik: &str) -> Option<PathBuf> {
    let t = baslik.trim().trim_matches('"');
    if t.len() >= 3 && t.as_bytes().get(1) == Some(&b':') {
        let p = Path::new(t);
        if p.is_dir() {
            return Some(p.to_path_buf());
        }
    }
    None
}

/// Başlıktaki program yolunu adına kısaltır: `C:\WINDOWS\system32\cmd.exe - ping` → `cmd - ping`.
/// Windows konsolları başlığı çalışan programın tam yoluyla değiştirir; sekmede yalnız ad yeter.
pub fn baslik_kisalt(baslik: &str) -> String {
    // ASCII küçültme bayt konumlarını korur; dilimler asıl dizgede de geçerlidir.
    let kucuk = baslik.to_ascii_lowercase();
    let Some(son) = [".exe", ".com", ".bat", ".cmd"]
        .iter()
        .filter_map(|uz| kucuk.find(uz).map(|i| i + uz.len()))
        .min()
    else {
        return baslik.to_string();
    };
    // Yolun başı: uzantıdan önceki son `X:\` (ASCII sürücü harfi).
    let bas = baslik[..son]
        .rfind(":\\")
        .and_then(|i| i.checked_sub(1))
        .filter(|&b| baslik.as_bytes()[b].is_ascii_alphabetic());
    let Some(bas) = bas else {
        return baslik.to_string();
    };
    let Some(ad) = Path::new(&baslik[bas..son]).file_stem() else {
        return baslik.to_string();
    };
    let once = baslik[..bas].trim_end_matches('"');
    let sonra = baslik[son..].trim_start_matches('"');
    format!("{once}{}{sonra}", ad.to_string_lossy())
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn baslik_program_yolu_kisalir() {
        assert_eq!(baslik_kisalt(r"C:\WINDOWS\system32\cmd.exe"), "cmd");
        assert_eq!(
            baslik_kisalt(r"C:\WINDOWS\system32\CMD.EXE - ping"),
            "CMD - ping"
        );
        assert_eq!(
            baslik_kisalt(r#"Yönetici: "C:\Program Files\Git\bin\bash.exe""#),
            "Yönetici: bash"
        );
        assert_eq!(baslik_kisalt(r"C:\Users\ali"), r"C:\Users\ali");
        assert_eq!(baslik_kisalt("vim notlar.txt"), "vim notlar.txt");
        assert_eq!(baslik_kisalt("ş:\\a.exe"), "ş:\\a.exe");
    }

    #[test]
    fn osc7_ve_osc9_ayristirilir_ve_parcali_okumaya_dayanir() {
        let mut tar = OscTarayici::default();
        let parca1 = b"merhaba \x1b]7;file://LAPTOP/C:/Users/kulla";
        let parca2 = b"nici/Masa%20ustu\x07devam \x1b]9;9;\"D:\\Projeler\\test\"\x1b\\son";
        assert!(tar.besle(parca1).is_empty());
        let sonuc = tar.besle(parca2);
        assert_eq!(sonuc.len(), 2);
        #[cfg(windows)]
        assert_eq!(sonuc[0], PathBuf::from(r"C:\Users\kullanici\Masa ustu"));
        assert_eq!(sonuc[1], PathBuf::from(r"D:\Projeler\test"));
    }
}
