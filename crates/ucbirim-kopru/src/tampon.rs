//! PTY çıktısının sınırlı son-kopya tamponu.
//!
//! Köprü, oturumun yalnız son `en_cok` baytını tutar; eski baytlar düşer. Düşen
//! baytlar kaybolsa da global ofset (`toplam`) monoton artmaya devam eder, böylece
//! istemci "şu andan sonrasını ver" diyebilir ve iki istek arasında veri kaçmaz.

use std::collections::VecDeque;

/// Son `en_cok` baytı tutan, global ofset sayan tampon.
#[derive(Debug)]
pub struct CiktiTamponu {
    veri: VecDeque<u8>,
    en_cok: usize,
    toplam: u64,
}

impl CiktiTamponu {
    /// `en_cok` sıfır verilirse en az 1 bayt tutulur.
    pub fn yeni(en_cok: usize) -> Self {
        let en_cok = en_cok.max(1);
        Self {
            // Ön kapasite en çok 64 KiB: ayar çok büyük olsa da boşuna yer ayırmayalım.
            veri: VecDeque::with_capacity(en_cok.min(64 * 1024)),
            en_cok,
            toplam: 0,
        }
    }

    /// Gelen baytları ekler ve tutulan en eski baytları düşürür.
    pub fn ekle(&mut self, gelen: &[u8]) {
        if gelen.is_empty() {
            return;
        }
        self.toplam = self.toplam.saturating_add(gelen.len() as u64);

        if gelen.len() >= self.en_cok {
            self.veri.clear();
            let bas = gelen.len() - self.en_cok;
            self.veri.extend(gelen[bas..].iter().copied());
            return;
        }
        let fazla = (self.veri.len() + gelen.len()).saturating_sub(self.en_cok);
        self.veri.drain(..fazla);
        self.veri.extend(gelen.iter().copied());
    }

    /// Şimdiye dek eklenmiş toplam bayt (monoton, düşen baytlar dahil).
    pub fn toplam(&self) -> u64 {
        self.toplam
    }

    /// Hâlâ tutulan bayt sayısı.
    pub fn uzunluk(&self) -> usize {
        self.veri.len()
    }

    /// Tampondan düşmüş bayt sayısı.
    pub fn kayip(&self) -> u64 {
        self.toplam.saturating_sub(self.veri.len() as u64)
    }

    /// Global `bas` ofsetinden sonrasını döndürür. `bas` düşmüş baytların içindeyse
    /// tutulan en eski bayttan başlar (yani kayıp kırpılır, hata değildir).
    pub fn dilim(&self, bas: u64) -> Vec<u8> {
        let kayip = self.kayip();
        let etkin = bas.max(kayip);
        if etkin >= self.toplam {
            return Vec::new();
        }
        let bas_idx = (etkin - kayip) as usize;
        let uzunluk = self.veri.len();
        if bas_idx >= uzunluk {
            return Vec::new();
        }
        self.veri.range(bas_idx..uzunluk).copied().collect()
    }

    /// Tutulan baytları boşaltır; global ofset korunur.
    pub fn temizle(&mut self) {
        self.veri.clear();
    }
}

#[cfg(test)]
mod sinama {
    use super::CiktiTamponu;

    #[test]
    fn kucuk_eklemeler_birikir_ve_toplam_artar() {
        let mut t = CiktiTamponu::yeni(16);
        t.ekle(b"abc");
        t.ekle(b"de");
        assert_eq!(t.dilim(0), b"abcde");
        assert_eq!(t.toplam(), 5);
        assert_eq!(t.kayip(), 0);
        assert_eq!(t.uzunluk(), 5);
    }

    #[test]
    fn tasan_baytlar_duser_ve_ofset_korunur() {
        let mut t = CiktiTamponu::yeni(8);
        t.ekle(b"0123456789");
        assert_eq!(t.kayip(), 2);
        assert_eq!(t.dilim(0), b"23456789");
        // Düşmüş ofset istenirse tutulan en eski bayttan başlanır.
        assert_eq!(t.dilim(1), b"23456789");
        // Tutulan aralık içinden okunabilir.
        assert_eq!(t.dilim(4), b"456789");
        // Sondan sonrası boş.
        assert_eq!(t.dilim(10), b"");
        assert_eq!(t.dilim(99), b"");
    }

    #[test]
    fn tek_parca_tampondan_buyuk_ekleme_son_kismi_tutar() {
        let mut t = CiktiTamponu::yeni(4);
        t.ekle(b"abcdefgh");
        assert_eq!(t.uzunluk(), 4);
        assert_eq!(t.dilim(0), b"efgh");
        assert_eq!(t.toplam(), 8);
    }

    #[test]
    fn iki_istek_arasi_veri_kacmaz() {
        let mut t = CiktiTamponu::yeni(1024);
        t.ekle(b"birinci");
        let son = t.toplam();
        t.ekle(b"ikinci");
        assert_eq!(t.dilim(son), b"ikinci");
    }

    #[test]
    fn temizle_ofseti_sifirlamaz() {
        let mut t = CiktiTamponu::yeni(64);
        t.ekle(b"veri");
        t.temizle();
        assert_eq!(t.uzunluk(), 0);
        assert_eq!(t.toplam(), 4);
        assert_eq!(t.dilim(0), b"");
    }

    #[test]
    fn turkce_baytlar_bozulmadan_gecer() {
        let mut t = CiktiTamponu::yeni(64);
        let metin = "Şiğ ıİü".as_bytes();
        t.ekle(metin);
        assert_eq!(t.dilim(0), metin);
    }
}
