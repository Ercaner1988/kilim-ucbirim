//! Uçbirim çıktısını okunabilir metne çevirir.
//!
//! Kabuklar ve satır düzenleyicileri (PowerShell/PSReadLine, ilerleme çubukları)
//! satırı yeniden çizerken `\r` ve imleç konumlandırma dizilerini (`ESC[<n>G`,
//! `ESC[K`, `ESC[<n>D`) kullanır. Bu dizileri yalnız atamak, yeniden çizilen her
//! parçayı biriktirip `echo MERHABecho MERHABA…` gibi çıktı üretir.
//!
//! Bu yüzden burada küçük bir **satır düzenleyici** kurulur: geçerli satır ve imleç
//! sütunu izlenir, yazılan karakter imlecin üzerine yazılır. Sonuç, ekranda son
//! görünen metindir. Tam bir terminal öykünücüsü değildir: satırlar arası imleç
//! hareketi, kaydırma bölgeleri ve renkler yok sayılır; amaç çıktıyı okunabilir
//! kılmaktır.
//!
//! UTF-8 baytları bozulmaz: yazılabilir bayt dizileri karakterlere çözülüp
//! sütunlara yerleştirilir.

/// Kaçış dizilerini ve satır yeniden çizimlerini uygulayıp okunabilir metin döndürür.
///
/// - `\n` yeni satır, `\r` imleci satır başına alır (satırı silmez; sonraki metin
///   üzerine yazar), `\x08` imleci bir geri alır.
/// - CSI `G`/`H`/`f` imleci sütuna taşır, `C`/`D` ileri/geri götürür, `K`/`J`
///   satırı temizler. Renk/biçim (`m`) ve kip (`h`/`l`) dizileri atılır.
/// - OSC başlık dizileri (BEL ya da `ESC \` ile biter) atılır.
/// - `\t` korunur; diğer C0 denetimleri ve `DEL` atılır.
pub fn ansi_temizle(gelen: &[u8]) -> String {
    let mut tamamlanan: Vec<char> = Vec::with_capacity(gelen.len());
    let mut satir = Satir::default();
    let mut i = 0usize;

    while i < gelen.len() {
        let b = gelen[i];
        match b {
            0x1b => {
                i = kacis_uygula(gelen, i, &mut satir);
            }
            b'\n' => {
                satir.satiri_bitir(&mut tamamlanan);
                i += 1;
            }
            b'\r' => {
                satir.sutun = 0;
                i += 1;
            }
            0x08 => {
                satir.sutun = satir.sutun.saturating_sub(1);
                i += 1;
            }
            0x09 => {
                satir.karakter_yaz('\t');
                i += 1;
            }
            0x00..=0x1f | 0x7f => {
                i += 1;
            }
            _ => {
                // Yazılabilir bayt dizisini toplayıp UTF-8 olarak çöz.
                let bas = i;
                while i < gelen.len() {
                    let x = gelen[i];
                    if x < 0x20 || x == 0x7f {
                        break;
                    }
                    i += 1;
                }
                for c in String::from_utf8_lossy(&gelen[bas..i]).chars() {
                    if !c.is_control() {
                        satir.karakter_yaz(c);
                    }
                }
            }
        }
    }

    // Son satır (satır sonu gelmemişse) de çıktıya katılır.
    if !satir.karakterler.is_empty() {
        satir.satiri_bitir(&mut tamamlanan);
    }
    tamamlanan.into_iter().collect()
}

/// Geçerli satır ve imleç sütunu.
#[derive(Default)]
struct Satir {
    karakterler: Vec<char>,
    sutun: usize,
}

impl Satir {
    fn karakter_yaz(&mut self, c: char) {
        if self.sutun < self.karakterler.len() {
            self.karakterler[self.sutun] = c;
        } else {
            while self.karakterler.len() < self.sutun {
                self.karakterler.push(' ');
            }
            self.karakterler.push(c);
        }
        self.sutun += 1;
    }

    fn satiri_bitir(&mut self, hedef: &mut Vec<char>) {
        hedef.append(&mut self.karakterler);
        hedef.push('\n');
        self.sutun = 0;
    }

    fn temizle(&mut self, kip: usize) {
        match kip {
            // İmleçten satır sonuna.
            0 => self
                .karakterler
                .truncate(self.sutun.min(self.karakterler.len())),
            // Satır başından imlece.
            1 => {
                let son = self.sutun.min(self.karakterler.len());
                self.karakterler[..son].fill(' ');
            }
            // Bütün satır.
            _ => self.karakterler.clear(),
        }
    }
}

/// `ESC` ile başlayan diziyi uygular ve bir sonraki okuma konumunu döndürür.
fn kacis_uygula(gelen: &[u8], bas: usize, satir: &mut Satir) -> usize {
    let mut i = bas + 1;
    let Some(&tur) = gelen.get(i) else {
        return i;
    };
    match tur {
        b'[' => {
            i += 1;
            // Parametre baytları (0x30..=0x3f), ara baytlar (0x20..=0x2f), son bayt.
            let parametre_bas = i;
            while let Some(&x) = gelen.get(i) {
                if (0x30..=0x3f).contains(&x) {
                    i += 1;
                } else {
                    break;
                }
            }
            let parametre = std::str::from_utf8(&gelen[parametre_bas..i]).unwrap_or("");
            while let Some(&x) = gelen.get(i) {
                if (0x20..=0x2f).contains(&x) {
                    i += 1;
                } else {
                    break;
                }
            }
            let Some(&son) = gelen.get(i) else {
                return i;
            };
            i += 1;
            let n = ilk_parametre(parametre).unwrap_or(0);
            match son {
                // CHA: sütun (1 tabanlı).
                b'G' => satir.sutun = n.max(1).saturating_sub(1),
                // CUP/HVP (`satır;sütun`): tek satır modelinde yalnız sütun uygulanır,
                // satır yok sayılır. PSReadLine satırı `ESC[<satır>;1H` ile başa alıp
                // yeniden çizer; bu dizi atlanırsa her çizim üste biner.
                b'H' | b'f' => {
                    satir.sutun = ikinci_parametre(parametre).unwrap_or(1).saturating_sub(1);
                }
                // CUF / CUB: ileri / geri.
                b'C' => satir.sutun += n.max(1),
                b'D' => satir.sutun = satir.sutun.saturating_sub(n.max(1)),
                // EL / ED: satır temizleme.
                b'K' => satir.temizle(n),
                b'J' => {
                    if n == 2 || n == 3 {
                        satir.karakterler.clear();
                        satir.sutun = 0;
                    } else {
                        satir.temizle(0);
                    }
                }
                _ => {}
            }
            i
        }
        // OSC: BEL ya da ST (`ESC \`) ile biter.
        b']' => {
            i += 1;
            while let Some(&x) = gelen.get(i) {
                if x == 0x07 {
                    return i + 1;
                }
                if x == 0x1b && gelen.get(i + 1) == Some(&b'\\') {
                    return i + 2;
                }
                i += 1;
            }
            i
        }
        // Karakter kümesi/veri tanımlayıcıları: bir bayt parametre alır.
        b'(' | b')' | b'*' | b'+' | b'#' | b'%' | b'-' | b'.' | b'/' => i + 2,
        // Diğer tek baytlık kaçışlar.
        _ => i + 1,
    }
}

fn ilk_parametre(parametre: &str) -> Option<usize> {
    parametre
        .split(';')
        .next()
        .and_then(|p| p.split(':').next())
        .filter(|p| !p.is_empty())
        .and_then(|p| p.parse::<usize>().ok())
}

fn ikinci_parametre(parametre: &str) -> Option<usize> {
    parametre
        .split(';')
        .nth(1)
        .and_then(|p| p.split(':').next())
        .filter(|p| !p.is_empty())
        .and_then(|p| p.parse::<usize>().ok())
}

#[cfg(test)]
mod sinama {
    use super::ansi_temizle;

    #[test]
    fn csi_renk_dizileri_atilir() {
        assert_eq!(ansi_temizle(b"\x1b[31mkirmizi\x1b[0m duz"), "kirmizi duz\n");
    }

    #[test]
    fn imlec_hareketi_ve_silme_atilir() {
        // CUP `satır;sütun`: satır yok sayılır, sütun uygulanır (1 = satır başı).
        assert_eq!(ansi_temizle(b"\x1b[2J\x1b[1;1Hbaslik\x1b[K"), "baslik\n");
        // Sütun 34'e atlama gerçek terminalde olduğu gibi boşlukla doldurur.
        assert_eq!(
            ansi_temizle(b"\x1b[1;34Hx"),
            format!("{}x\n", " ".repeat(33))
        );
    }

    #[test]
    fn cup_ile_satir_basina_donup_yeniden_cizim() {
        assert_eq!(
            ansi_temizle(b"echo M\x1b[1;1Hecho ME\x1b[1;1Hecho MERHABA"),
            "echo MERHABA\n"
        );
    }

    #[test]
    fn osc_baslik_dizisi_bel_ile_biter() {
        assert_eq!(ansi_temizle(b"\x1b]0;pencere basligi\x07govde"), "govde\n");
    }

    #[test]
    fn osc_baslik_dizisi_st_ile_biter() {
        assert_eq!(ansi_temizle(b"\x1b]7;file:///C:/x\x1b\\sonuc"), "sonuc\n");
    }

    #[test]
    fn satir_basi_imleci_basa_alir_ve_uzerine_yazar() {
        assert_eq!(ansi_temizle(b"a\rb"), "b\n");
        assert_eq!(ansi_temizle(b"abc\rxy"), "xyc\n");
        assert_eq!(ansi_temizle(b"10%\r50%\r100%\n"), "100%\n");
        assert_eq!(ansi_temizle(b"ilk\nikinci\rIKINCI"), "ilk\nIKINCI\n");
    }

    #[test]
    fn cr_lf_tek_satir_sonu_uretir() {
        assert_eq!(ansi_temizle(b"a\r\nb\r\n"), "a\nb\n");
    }

    #[test]
    fn surekli_kacisla_yeniden_cizim_birikmez() {
        // PSReadLine kalıbı: CR + satır sonunu sil + yeniden yaz.
        assert_eq!(
            ansi_temizle(b"echo M\r\x1b[Kecho ME\r\x1b[Kecho MERHABA-KOPRU"),
            "echo MERHABA-KOPRU\n"
        );
        // Yalnız imleç konumlandırma ile yeniden çizim.
        assert_eq!(
            ansi_temizle(b"echo M\x1b[1Gecho ME\x1b[1Gecho MERHABA"),
            "echo MERHABA\n"
        );
        // İmleci geri alıp üzerine yazma.
        assert_eq!(ansi_temizle(b"abcd\x1b[2DXY"), "abXY\n");
    }

    #[test]
    fn satir_temizleme_kipleri() {
        // İmleçten sonrası silinir (CHA 3 -> sütun 2).
        assert_eq!(ansi_temizle(b"abcdef\x1b[3G\x1b[K"), "ab\n");
        // Bütün satır silinir (geriye satır kalmaz).
        assert_eq!(ansi_temizle(b"abcdef\x1b[2K"), "");
    }

    #[test]
    fn sekme_ve_satir_sonu_korunur() {
        assert_eq!(ansi_temizle(b"a\tb\nc"), "a\tb\nc\n");
    }

    #[test]
    fn zil_atilir_geri_silme_imleci_geri_alir() {
        // `\x08` gerçek terminalde yalnız imleci geri alır, karakteri silmez.
        assert_eq!(ansi_temizle(b"abc\x08\x07"), "abc\n");
        // Silme deyimi: geri git, boşluk yaz, geri git.
        assert_eq!(ansi_temizle(b"abc\x08 \x08"), "ab \n");
    }

    #[test]
    fn turkce_utf8_bozulmaz() {
        let ham = "\x1b[32mĞ Ş İ ı ü ö ç\x1b[0m".as_bytes().to_vec();
        assert_eq!(ansi_temizle(&ham), "Ğ Ş İ ı ü ö ç\n");
    }

    #[test]
    fn turkce_metin_uzerine_yazma_karakter_bozar_maz() {
        // "ğ" iki bayt; geri alma sütun birimi karakterdir.
        assert_eq!(ansi_temizle("ağa\x1b[1Gx".as_bytes()), "xğa\n");
    }

    #[test]
    fn yarim_kacis_dizisi_panik_yapmaz() {
        assert_eq!(ansi_temizle(b"son\x1b"), "son\n");
        assert_eq!(ansi_temizle(b"son\x1b["), "son\n");
        assert_eq!(ansi_temizle(b"\x1b]0;yarim"), "");
    }
}
