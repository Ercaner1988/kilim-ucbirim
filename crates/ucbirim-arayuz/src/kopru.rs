//! Yerel komut köprüsünün uygulama tarafı: bölme kaydı ve istek işleyici.
//!
//! Köprü istekleri kendi bağlantı iş parçacığında işlenir; `egui` arayüzüne
//! dokunulmaz. Arayüz her karede açık bölmelerin hafif tutamaçlarını (çıktı tamponu
//! ve yazma kanalı) [`Kayit`] içine yansıtır, köprü de yalnız bu tutamaçları kullanır.

use crate::sekme_cubugu::Sekme;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use ucbirim_cekirdek::OturumYazici;
use ucbirim_kopru::{
    CiktiTamponu, Isleyici, Istek, OturumBilgisi, Sinirlar, Sunucu, Yanit, ansi_temizle,
};

/// Köprüye görünen tek bölme.
#[derive(Clone)]
pub struct Tanitici {
    pub bolme: u64,
    pub baslik: String,
    pub calisma_dizini: String,
    pub kapandi: bool,
    pub cikti: Arc<Mutex<CiktiTamponu>>,
    pub yazici: OturumYazici,
}

/// Arayüz ile köprü iş parçacıkları arasında paylaşılan bölme kaydı.
#[derive(Clone, Default)]
pub struct Kayit(Arc<Mutex<HashMap<u64, Tanitici>>>);

impl Kayit {
    /// Arayüzden çağrılır: kaydı açık bölmelerin güncel listesiyle değiştirir.
    pub fn yenile(&self, taniticilar: Vec<Tanitici>) {
        let mut kilit = self.0.lock();
        kilit.clear();
        for t in taniticilar {
            kilit.insert(t.bolme, t);
        }
    }

    pub fn bosalt(&self) {
        self.0.lock().clear();
    }

    fn bul(&self, bolme: u64) -> Option<Tanitici> {
        self.0.lock().get(&bolme).cloned()
    }
}

/// Çalışan köprü: sunucu ve paylaşılan kayıt.
pub struct KopruDurumu {
    sunucu: Sunucu,
    kayit: Kayit,
}

impl KopruDurumu {
    pub fn baslat() -> std::io::Result<Self> {
        let kayit = Kayit::default();
        let isleyici = Arc::new(KopruIsleyici {
            kayit: kayit.clone(),
        });
        let sunucu = Sunucu::baslat(isleyici).map_err(std::io::Error::other)?;
        Ok(Self { sunucu, kayit })
    }

    pub fn port(&self) -> u16 {
        self.sunucu.port()
    }

    pub fn kayit(&self) -> &Kayit {
        &self.kayit
    }
}

struct KopruIsleyici {
    kayit: Kayit,
}

impl Isleyici for KopruIsleyici {
    fn isle(&self, istek: &Istek) -> Yanit {
        match istek {
            Istek::Ping => Yanit::tamam(),
            Istek::Liste => {
                let kilit = self.kayit.0.lock();
                let mut oturumlar: Vec<OturumBilgisi> = kilit
                    .values()
                    .map(|t| OturumBilgisi {
                        bolme: t.bolme,
                        baslik: t.baslik.clone(),
                        calisma_dizini: t.calisma_dizini.clone(),
                        kapandi: t.kapandi,
                    })
                    .collect();
                oturumlar.sort_by_key(|o| o.bolme);
                let mut yanit = Yanit::tamam();
                yanit.oturumlar = oturumlar;
                yanit
            }
            Istek::Yaz { bolme, metin } => {
                let Some(t) = self.kayit.bul(*bolme) else {
                    return Yanit::hata(format!("bölme yok: {bolme}"));
                };
                t.yazici.yaz(metin.clone().into_bytes());
                Yanit::tamam()
            }
            Istek::Oku {
                bolme,
                bas,
                en_cok_bayt,
            } => {
                let Some(t) = self.kayit.bul(*bolme) else {
                    return Yanit::hata(format!("bölme yok: {bolme}"));
                };
                let (ham, sonraki) = {
                    let tampon = t.cikti.lock();
                    let ham = tampon.dilim(*bas);
                    let sonraki = tampon.toplam();
                    (ham, sonraki)
                };
                let ham = son_kirp(&ham, *en_cok_bayt);
                Yanit::tamam().ciktiyla(ansi_temizle(ham), sonraki)
            }
            Istek::Calistir {
                bolme,
                buyruk,
                sinirlar,
            } => calistir(&self.kayit, *bolme, buyruk, *sinirlar),
        }
    }
}

/// Buyruğu bölmeye yazar, çıktı durulana dek bekler ve okunabilir metni döndürür.
///
/// "Bitti" ölçütü sessizliktir: yeni bayt gelmeyince komut bitmiş sayılır. Bu yüzden
/// arka planda çıktı üretmeye devam eden komutlarda çıktı eksik olabilir; `kesildi`
/// alanı yalnız zaman aşımını bildirir.
fn calistir(kayit: &Kayit, bolme: u64, buyruk: &str, sinirlar: Sinirlar) -> Yanit {
    let Some(t) = kayit.bul(bolme) else {
        return Yanit::hata(format!("bölme yok: {bolme}"));
    };
    let sinir = sinirlar.sinirla();

    let bas = t.cikti.lock().toplam();
    let mut giris = String::with_capacity(buyruk.len() + 1);
    giris.push_str(buyruk);
    giris.push('\r');
    t.yazici.yaz(giris.into_bytes());

    let baslangic = Instant::now();
    let mut son_toplam = bas;
    let mut son_degisim = baslangic;
    let mut cikti_geldi = false;
    let mut kesildi = false;

    loop {
        std::thread::sleep(Duration::from_millis(40));
        let simdi = Instant::now();
        let toplam = t.cikti.lock().toplam();
        if toplam != son_toplam {
            son_toplam = toplam;
            son_degisim = simdi;
            cikti_geldi = true;
        }

        let gecen = simdi.duration_since(baslangic);
        if gecen.as_millis() >= u128::from(sinir.zaman_asimi_ms) {
            kesildi = true;
            break;
        }

        let sessiz = simdi.duration_since(son_degisim);
        if cikti_geldi {
            if sessiz.as_millis() >= u128::from(sinir.sessizlik_ms) {
                break;
            }
        } else if gecen.as_millis() >= 1_000 {
            // Hiç çıktı gelmedi (ör. `cd`): ilk baytı sonsuza dek beklemeyelim.
            break;
        }
    }

    let (ham, sonraki) = {
        let tampon = t.cikti.lock();
        let ham = tampon.dilim(bas);
        let sonraki = tampon.toplam();
        (ham, sonraki)
    };
    let ham = son_kirp(&ham, sinir.en_cok_bayt);
    let mut yanit = Yanit::tamam().ciktiyla(ansi_temizle(ham), sonraki);
    yanit.kesildi = kesildi;
    yanit
}

/// Son `en_cok` baytı UTF-8 sınırına hizalayarak döndürür.
fn son_kirp(ham: &[u8], en_cok: usize) -> &[u8] {
    if ham.len() <= en_cok {
        return ham;
    }
    let mut bas = ham.len() - en_cok;
    // Kesim noktası çok baytlı bir karakterin ortasına düşmesin.
    while bas < ham.len() && !ham[bas].is_ascii() && (ham[bas] & 0b1100_0000) == 0b1000_0000 {
        bas += 1;
    }
    &ham[bas..]
}

/// Açık sekmelerdeki bütün bölmeleri köprü kaydına çevirir.
pub fn taniticilari_topla<'a>(sekmeler: impl IntoIterator<Item = &'a Sekme>) -> Vec<Tanitici> {
    let mut cikti = Vec::new();
    for sekme in sekmeler {
        let Some(kok) = &sekme.kok else { continue };
        let mut idler = Vec::new();
        kok.tum_id_ler(&mut idler);
        for id in idler {
            if let Some(o) = kok.bul(id) {
                cikti.push(Tanitici {
                    bolme: o.id,
                    baslik: o.baslik(),
                    calisma_dizini: o.calisma_dizini().to_string_lossy().into_owned(),
                    kapandi: o.cikti_mi(),
                    cikti: o.cikti_tamponu(),
                    yazici: o.yazici(),
                });
            }
        }
    }
    cikti
}

#[cfg(test)]
mod sinama {
    use super::son_kirp;

    #[test]
    fn kisa_cikti_kirpilmaz() {
        assert_eq!(son_kirp(b"abc", 8), b"abc");
    }

    #[test]
    fn uzun_cikti_sondan_kirpilir() {
        assert_eq!(son_kirp(b"0123456789", 4), b"6789");
    }

    #[test]
    fn cok_baytli_karakter_ortadan_kesilmez() {
        // "ğ" iki bayt: 0xC4 0x9F
        let ham = "ağ".as_bytes();
        let kirpik = son_kirp(ham, 2);
        assert_eq!(
            std::str::from_utf8(kirpik).expect("geçerli UTF-8 sınırında kesilmeli"),
            "ğ"
        );
    }

    /// Uçtan uca: gerçek ConPTY oturumunda buyruk çalışır, çıktı tampondan okunur.
    #[test]
    fn conpty_oturumunda_buyruk_calistirilir() {
        use super::{Kayit, Tanitici, calistir};
        use ucbirim_cekirdek::{BolmeOturumu, kurulu_kabuklari_algila, pencere_boyutu};
        use ucbirim_kopru::Sinirlar;

        let profiller = kurulu_kabuklari_algila(&[], Some("cmd"));
        let Some(cmd) = profiller.into_iter().find(|p| p.id == "cmd") else {
            return; // Windows dışında bu sınama atlanır.
        };

        let mut oturum = BolmeOturumu::yeni(
            99,
            cmd,
            std::env::temp_dir(),
            pencere_boyutu(80, 24, 8.0, 16.0),
            2000,
            egui::Context::default(),
        )
        .expect("ConPTY oturumu açılmalı");

        // İstem gelmeden yollanan buyrukta ConPTY'nin boş ilk ekranı ve cmd'nin açılış gecikmesi
        // "çıktı bitti" sessizliği sayılabiliyordu.
        let bas = std::time::Instant::now();
        let istem_var = || {
            oturum.tumunu_sec();
            oturum.secili_metin().is_some_and(|m| m.contains('>'))
        };
        while !istem_var() && bas.elapsed().as_secs() < 10 {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }

        let kayit = Kayit::default();
        kayit.yenile(vec![Tanitici {
            bolme: oturum.id,
            baslik: oturum.baslik(),
            calisma_dizini: oturum.calisma_dizini().to_string_lossy().into_owned(),
            kapandi: oturum.cikti_mi(),
            cikti: oturum.cikti_tamponu(),
            yazici: oturum.yazici(),
        }]);

        let yanit = calistir(
            &kayit,
            99,
            "echo KILIM_KOPRU",
            Sinirlar {
                zaman_asimi_ms: 8_000,
                en_cok_bayt: 64 * 1024,
                sessizlik_ms: 400,
            },
        );

        oturum.kapat();

        assert!(yanit.tamam, "köprü hata verdi: {:?}", yanit.hata);
        assert!(!yanit.kesildi, "zaman aşımına uğramamalı");
        let cikti = yanit.cikti.unwrap_or_default();
        assert!(cikti.contains("KILIM_KOPRU"), "çıktı bulunamadı: {cikti:?}");
        assert!(
            !cikti.contains('\u{1b}'),
            "ANSI kaçışı temizlenmemiş: {cikti:?}"
        );
    }
}
