//! Çok satırlı yapıştırma güvenliği ve Windows/POSIX kabukları için sürükle-bırak yol alıntılama.

use crate::kabuk::KabukTuru;
use std::path::Path;

/// Panodan yapıştırılacak metnin tehlike / çoklu satır analizi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YapistirmaAnalizi {
    pub onay_gerekli: bool,
    pub satir_sayisi: usize,
    /// Yapıştırılacak metnin tamamı (satır sonları `\n`).
    pub metin: String,
    /// Onay kutusunda gösterilen ilk 1200 karakter; yapıştırmada kullanılmaz.
    pub onizleme: String,
    pub tek_satir_hali: String,
}

/// Yapıştırılacak metni çözümler. `\n` veya `\r` içeriyorsa onay ister.
pub fn yapistirma_analiz_et(metin: &str, onay_acik: bool) -> YapistirmaAnalizi {
    let normalize = metin.replace("\r\n", "\n").replace('\r', "\n");
    let satirlar: Vec<&str> = normalize.lines().collect();
    let cok_satirli = normalize.contains('\n') && satirlar.len() > 1;
    let tek_satir_hali = satirlar
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

    let onizleme: String = normalize.chars().take(1200).collect();

    YapistirmaAnalizi {
        onay_gerekli: onay_acik && cok_satirli,
        satir_sayisi: satirlar.len().max(1),
        metin: normalize,
        onizleme,
        tek_satir_hali,
    }
}

/// Uygulamanın köşeli yapıştırma (`ESC[200~`) içine alacağı metinden denetim karakterlerini atar:
/// metindeki bir `ESC[201~` yapıştırmayı erken bitirip kalanını buyruk gibi çalıştıramasın.
pub fn koseli_yapistirma_metni(metin: &str) -> String {
    metin
        .replace("\r\n", "\n")
        .chars()
        .filter(|c| !matches!(c, '\x1b' | '\x03' | '\u{9b}'))
        .collect()
}

/// Sürükle-bırak ile bırakılan dosya/klasör yolunu etkin kabuğa göre güvenli tırnak içine alır.
pub fn yolu_alintila(yol: &Path, tur: KabukTuru) -> String {
    let ham = yol.to_string_lossy();
    match tur {
        KabukTuru::PowerShell | KabukTuru::Pwsh | KabukTuru::VsDevPs => {
            if ham
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, '&' | '(' | ')' | '$' | '\'' | ';'))
            {
                format!("'{}'", ham.replace('\'', "''"))
            } else {
                ham.into_owned()
            }
        }
        KabukTuru::GitBash | KabukTuru::Wsl => {
            let posix = if matches!(tur, KabukTuru::Wsl) {
                windows_yolunu_wsl_yap(&ham)
            } else {
                ham.replace('\\', "/")
            };
            if posix
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, '\'' | '"' | '$' | '&' | '(' | ')' | ';'))
            {
                format!("'{}'", posix.replace('\'', "'\\''"))
            } else {
                posix
            }
        }
        KabukTuru::Cmd | KabukTuru::VsDevCmd | KabukTuru::Ozel => {
            if ham
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, '&' | '(' | ')' | '^'))
            {
                format!("\"{ham}\"")
            } else {
                ham.into_owned()
            }
        }
    }
}

fn windows_yolunu_wsl_yap(yol: &str) -> String {
    let b = yol.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
    {
        let surucu = (b[0] as char).to_ascii_lowercase();
        let kalan = yol[3..].replace('\\', "/");
        format!("/mnt/{surucu}/{kalan}")
    } else {
        yol.replace('\\', "/")
    }
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn tek_satir_yapistirma_onay_istemez_cok_satir_ister() {
        let tek = yapistirma_analiz_et("git status", true);
        assert!(!tek.onay_gerekli);

        let cok = yapistirma_analiz_et("echo 1\nrm -rf /tmp/test", true);
        assert!(cok.onay_gerekli);
        assert_eq!(cok.satir_sayisi, 2);
        assert_eq!(cok.tek_satir_hali, "echo 1 rm -rf /tmp/test");

        let kapali = yapistirma_analiz_et("echo 1\necho 2", false);
        assert!(!kapali.onay_gerekli);
    }

    #[test]
    fn uzun_metin_onizlemede_kisalir_ama_tamami_yapistirilir() {
        let uzun = "satır\n".repeat(1000);
        let analiz = yapistirma_analiz_et(&uzun, true);
        assert_eq!(analiz.onizleme.chars().count(), 1200);
        assert_eq!(analiz.metin, uzun);
    }

    #[test]
    fn koseli_yapistirma_erken_bitirilemez() {
        assert_eq!(
            koseli_yapistirma_metni("a\x1b[201~\r\nrm\x03\tş"),
            "a[201~\nrm\tş"
        );
    }

    #[test]
    fn bosluklu_yol_kabuga_gore_alintilanir() {
        let p = Path::new(r"C:\Users\kullanici\Yeni Klasör\belge.txt");
        assert_eq!(
            yolu_alintila(p, KabukTuru::PowerShell),
            r"'C:\Users\kullanici\Yeni Klasör\belge.txt'"
        );
        assert_eq!(
            yolu_alintila(p, KabukTuru::Cmd),
            r#""C:\Users\kullanici\Yeni Klasör\belge.txt""#
        );
        assert_eq!(
            yolu_alintila(p, KabukTuru::Wsl),
            "'/mnt/c/Users/kullanici/Yeni Klasör/belge.txt'"
        );
    }
}
