//! Uçbirim çıktısından VT/ANSI kaçış dizilerini temizler.
//!
//! Köprü ham bayt yerine okunabilir metin döndürür: istemci (ajan ya da insan)
//! çıktıyı doğrudan okuyabilsin. Yalnız ASCII denetim/kaçış baytları atılır;
//! `0x80` ve üzeri baytlar dokunulmadan geçer, böylece UTF-8 (Türkçe karakterler
//! dahil) bozulmaz.

/// Kaçış dizilerini ve satır başı denetimlerini temizleyip okunabilir metin döndürür.
///
/// - CSI (`ESC [ … son`) ve OSC (`ESC ] … BEL` ya da `ESC \`) dizileri atılır.
/// - `ESC` ile başlayan diğer iki/üç baytlık diziler atılır.
/// - `\r\n` tek `\n` olur, tek başına `\r` de `\n` sayılır (ilerleme çubukları
///   satır satır görünür).
/// - `\n` ve `\t` korunur; diğer C0 denetimleri (zil, geri silme) atılır.
pub fn ansi_temizle(gelen: &[u8]) -> String {
    let mut cikti: Vec<u8> = Vec::with_capacity(gelen.len());
    let mut i = 0usize;
    while i < gelen.len() {
        let b = gelen[i];
        match b {
            0x1b => {
                i += 1;
                let Some(&tur) = gelen.get(i) else { break };
                match tur {
                    // CSI: son bayt 0x40..=0x7E aralığında.
                    b'[' => {
                        i += 1;
                        while let Some(&x) = gelen.get(i) {
                            i += 1;
                            if (0x40..=0x7e).contains(&x) {
                                break;
                            }
                        }
                    }
                    // OSC: BEL ya da ST (`ESC \`) ile biter.
                    b']' => {
                        i += 1;
                        while let Some(&x) = gelen.get(i) {
                            if x == 0x07 {
                                i += 1;
                                break;
                            }
                            if x == 0x1b && gelen.get(i + 1) == Some(&b'\\') {
                                i += 2;
                                break;
                            }
                            i += 1;
                        }
                    }
                    // Karakter kümesi/veri tanımlayıcıları: bir bayt parametre alır.
                    b'(' | b')' | b'*' | b'+' | b'#' | b'%' | b'-' | b'.' | b'/' => {
                        i += 2;
                    }
                    // Diğer tek baytlık kaçışlar.
                    _ => {
                        i += 1;
                    }
                }
            }
            b'\r' => {
                // Sondaki `\n` yutulmaz, yalnız `\r\n` ikilisi tek satır sonuna iner.
                cikti.push(b'\n');
                if gelen.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                i += 1;
            }
            0x08 => {
                // Geri silme: son baytı at (çok baytlı UTF-8'in ortasını kesmemek için
                // yalnız ASCII harf/sayı ise).
                if cikti.last().is_some_and(|x| x.is_ascii_graphic()) {
                    cikti.pop();
                }
                i += 1;
            }
            b'\n' | b'\t' => {
                cikti.push(b);
                i += 1;
            }
            0x00..=0x1f | 0x7f => {
                i += 1;
            }
            _ => {
                cikti.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&cikti).into_owned()
}

#[cfg(test)]
mod sinama {
    use super::ansi_temizle;

    #[test]
    fn csi_renk_dizileri_atilir() {
        let ham = b"\x1b[31mkirmizi\x1b[0m duz";
        assert_eq!(ansi_temizle(ham), "kirmizi duz");
    }

    #[test]
    fn imlec_hareketi_ve_silme_atilir() {
        let ham = b"\x1b[2J\x1b[1;34Hbaslik\x1b[K";
        assert_eq!(ansi_temizle(ham), "baslik");
    }

    #[test]
    fn osc_baslik_dizisi_bel_ile_biter() {
        let ham = b"\x1b]0;pencere basligi\x07govde";
        assert_eq!(ansi_temizle(ham), "govde");
    }

    #[test]
    fn osc_baslik_dizisi_st_ile_biter() {
        let ham = b"\x1b]7;file:///C:/x\x1b\\sonuc";
        assert_eq!(ansi_temizle(ham), "sonuc");
    }

    #[test]
    fn satir_basi_tek_satira_iner() {
        assert_eq!(ansi_temizle(b"a\r\nb"), "a\nb");
        assert_eq!(ansi_temizle(b"a\rb"), "a\nb");
        assert_eq!(ansi_temizle(b"ilerleme\r%d"), "ilerleme\n%d");
    }

    #[test]
    fn sekme_ve_satir_sonu_korunur() {
        assert_eq!(ansi_temizle(b"a\tb\nc"), "a\tb\nc");
    }

    #[test]
    fn zil_ve_geri_silme_temizlenir() {
        assert_eq!(ansi_temizle(b"abc\x08\x07"), "ab");
    }

    #[test]
    fn turkce_utf8_bozulmaz() {
        let ham = "\x1b[32mĞ Ş İ ı ü ö ç\x1b[0m".as_bytes().to_vec();
        assert_eq!(ansi_temizle(&ham), "Ğ Ş İ ı ü ö ç");
    }

    #[test]
    fn yarim_kacis_dizisi_panik_yapmaz() {
        assert_eq!(ansi_temizle(b"son\x1b"), "son");
        assert_eq!(ansi_temizle(b"son\x1b["), "son");
        assert_eq!(ansi_temizle(b"\x1b]0;yarim"), "");
    }
}
