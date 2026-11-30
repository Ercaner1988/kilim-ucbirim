//! `kilim-kopru`: Kilim Uçbirim'in yerel komut köprüsüne bağlanan ince istemci.
//!
//! Köprü varsayılan olarak kapalıdır; `Ayarlar → Komut köprüsü` açık değilse
//! `kopru.json` bulunmaz ve bu istemci açıklayıcı bir hata verir.
//!
//! Kullanım:
//! ```text
//! kilim-kopru durum
//! kilim-kopru liste
//! kilim-kopru calistir <bolme> <buyruk...> [--zaman-asimi ms] [--sessizlik ms] [--en-cok-bayt n]
//! kilim-kopru yaz <bolme> <metin...>
//! kilim-kopru oku <bolme> [bas] [--en-cok-bayt n]
//! ```

use std::process::ExitCode;
use ucbirim_kopru::{Istek, Istemci, Sinirlar, Yanit};

const YARDIM: &str = "\
kilim-kopru — Kilim Uçbirim yerel komut köprüsü istemcisi

Kullanım:
  kilim-kopru durum
  kilim-kopru liste
  kilim-kopru calistir <bolme> <buyruk...> [--zaman-asimi ms] [--sessizlik ms] [--en-cok-bayt n]
  kilim-kopru yaz <bolme> <metin...>
  kilim-kopru oku <bolme> [bas] [--en-cok-bayt n]

Seçenekler:
  --zaman-asimi ms   Komutun toplam bekleme süresi (varsayılan 30000, en çok 120000)
  --sessizlik ms     Yeni çıktı gelmeyince bitmiş sayma süresi (varsayılan 350)
  --en-cok-bayt n    Döndürülecek en çok bayt (varsayılan 65536, en çok 262144)
  -h, --yardim       Bu metni yazdırır

Köprü yalnız Kilim Uçbirim'de Ayarlar → Komut köprüsü açıkken çalışır.";

fn main() -> ExitCode {
    let argumanlar: Vec<String> = std::env::args().skip(1).collect();
    if argumanlar.is_empty() || argumanlar.iter().any(|a| a == "-h" || a == "--yardim") {
        println!("{YARDIM}");
        return ExitCode::SUCCESS;
    }

    match calistir(&argumanlar) {
        Ok(kod) => kod,
        Err(mesaj) => {
            eprintln!("kilim-kopru: {mesaj}");
            ExitCode::from(2)
        }
    }
}

fn calistir(argumanlar: &[String]) -> Result<ExitCode, String> {
    let (komut, kalan) = argumanlar
        .split_first()
        .ok_or_else(|| "alt komut gerekli".to_string())?;

    // `durum` ve `liste` bağlantı bilgisi dışında argüman almaz.
    let mut istemci = Istemci::baglan().map_err(|e| e.to_string())?;

    match komut.as_str() {
        "durum" => {
            let yanit = istemci.istek(&Istek::Ping).map_err(|e| e.to_string())?;
            yanit_yazdir(&yanit)?;
            Ok(ExitCode::SUCCESS)
        }
        "liste" => {
            let yanit = istemci.istek(&Istek::Liste).map_err(|e| e.to_string())?;
            yanit_yazdir(&yanit)?;
            if yanit.tamam && yanit.oturumlar.is_empty() {
                println!("(açık bölme yok)");
            }
            for o in &yanit.oturumlar {
                let durum = if o.kapandi { "kapandı" } else { "açık" };
                println!("{}\t{}\t{}\t{}", o.bolme, durum, o.baslik, o.calisma_dizini);
            }
            Ok(ExitCode::SUCCESS)
        }
        "calistir" => {
            let (bolme, geri) = sayi_al(kalan, "bölme kimliği")?;
            let (buyruk, secenekler) = buyruk_ve_secenekler(geri)?;
            if buyruk.is_empty() {
                return Err("buyruk boş olamaz".into());
            }
            let sinirlar = sinirlar_coz(&secenekler)?;
            let yanit = istemci
                .istek(&Istek::Calistir {
                    bolme,
                    buyruk,
                    sinirlar,
                })
                .map_err(|e| e.to_string())?;
            if !yanit.tamam {
                return Err(yanit.hata.unwrap_or_else(|| "bilinmeyen hata".into()));
            }
            if let Some(c) = &yanit.cikti {
                print!("{c}");
                if !c.ends_with('\n') {
                    println!();
                }
            }
            if yanit.kesildi {
                eprintln!("kilim-kopru: zaman aşımı; çıktı eksik olabilir");
                return Ok(ExitCode::from(3));
            }
            Ok(ExitCode::SUCCESS)
        }
        "yaz" => {
            let (bolme, geri) = sayi_al(kalan, "bölme kimliği")?;
            let metin = geri.join(" ");
            if metin.is_empty() {
                return Err("metin boş olamaz".into());
            }
            let yanit = istemci
                .istek(&Istek::Yaz { bolme, metin })
                .map_err(|e| e.to_string())?;
            yanit_yazdir(&yanit)?;
            Ok(ExitCode::SUCCESS)
        }
        "oku" => {
            let (bolme, geri) = sayi_al(kalan, "bölme kimliği")?;
            let (bas, geri) = match geri.first().and_then(|s| s.parse::<u64>().ok()) {
                Some(b) => (b, &geri[1..]),
                None => (0, geri),
            };
            let secenekler = secenekleri_ayir(geri)?;
            let en_cok_bayt = (sayisal_secenek(&secenekler, "--en-cok-bayt")?.unwrap_or(64 * 1024)
                as usize)
                .clamp(1, Sinirlar::EN_COK_BAYT);
            let yanit = istemci
                .istek(&Istek::Oku {
                    bolme,
                    bas,
                    en_cok_bayt,
                })
                .map_err(|e| e.to_string())?;
            if !yanit.tamam {
                return Err(yanit.hata.unwrap_or_else(|| "bilinmeyen hata".into()));
            }
            if let Some(c) = &yanit.cikti {
                print!("{c}");
            }
            if let Some(b) = yanit.sonraki_bas {
                eprintln!("kilim-kopru: sonraki_bas={b}");
            }
            Ok(ExitCode::SUCCESS)
        }
        diger => Err(format!("bilinmeyen alt komut: {diger}")),
    }
}

fn yanit_yazdir(yanit: &Yanit) -> Result<(), String> {
    if !yanit.tamam {
        return Err(yanit
            .hata
            .clone()
            .unwrap_or_else(|| "bilinmeyen hata".into()));
    }
    if let Some(c) = &yanit.cikti {
        print!("{c}");
        if !c.ends_with('\n') {
            println!();
        }
    }
    Ok(())
}

fn sayi_al<'a>(kalan: &'a [String], ad: &str) -> Result<(u64, &'a [String]), String> {
    let (ilk, geri) = kalan.split_first().ok_or_else(|| format!("{ad} gerekli"))?;
    let sayi = ilk
        .parse::<u64>()
        .map_err(|_| format!("{ad} sayı olmalı: {ilk}"))?;
    Ok((sayi, geri))
}

/// Buyruğu ve `--` ile başlayan seçenekleri ayırır.
fn buyruk_ve_secenekler(kalan: &[String]) -> Result<(String, Vec<(String, String)>), String> {
    let ayrac = kalan.iter().position(|a| a.starts_with("--"));
    let (buyruk_kismi, secenek_kismi) = match ayrac {
        Some(i) => (&kalan[..i], &kalan[i..]),
        None => (kalan, &kalan[kalan.len()..]),
    };
    Ok((buyruk_kismi.join(" "), secenekleri_ayir(secenek_kismi)?))
}

fn secenekleri_ayir(kalan: &[String]) -> Result<Vec<(String, String)>, String> {
    let mut cikti = Vec::new();
    let mut i = 0;
    while i < kalan.len() {
        let ad = &kalan[i];
        if !ad.starts_with("--") {
            return Err(format!("beklenmeyen argüman: {ad}"));
        }
        let deger = kalan
            .get(i + 1)
            .ok_or_else(|| format!("{ad} için değer gerekli"))?;
        cikti.push((ad.clone(), deger.clone()));
        i += 2;
    }
    Ok(cikti)
}

fn sayisal_secenek(secenekler: &[(String, String)], ad: &str) -> Result<Option<u32>, String> {
    match secenekler.iter().find(|(a, _)| a == ad) {
        None => Ok(None),
        Some((_, d)) => d
            .parse::<u32>()
            .map(Some)
            .map_err(|_| format!("{ad} sayı olmalı: {d}")),
    }
}

fn sinirlar_coz(secenekler: &[(String, String)]) -> Result<Sinirlar, String> {
    let varsayilan = Sinirlar::default();
    let zaman_asimi_ms =
        sayisal_secenek(secenekler, "--zaman-asimi")?.unwrap_or(varsayilan.zaman_asimi_ms);
    let sessizlik_ms =
        sayisal_secenek(secenekler, "--sessizlik")?.unwrap_or(varsayilan.sessizlik_ms);
    let en_cok_bayt = sayisal_secenek(secenekler, "--en-cok-bayt")?
        .map(|v| v as usize)
        .unwrap_or(varsayilan.en_cok_bayt);
    Ok(Sinirlar {
        zaman_asimi_ms,
        en_cok_bayt,
        sessizlik_ms,
    }
    .sinirla())
}
