//! Panodaki ekran görüntüsünü PNG dosyası yapar; CLI'ya dosyanın yolu yapıştırılır. Uçbirim
//! girdisi yalnız metin taşır, Claude Code gibi CLI'lar yapıştırılan görsel yolunu ek sayar.

use egui::ColorImage;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder as _};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ON_EK: &str = "ekran-";
/// Bu süreden eski yapıştırma görselleri yeni kayıt sırasında silinir.
const SAKLAMA: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// `%LOCALAPPDATA%\kilim-ucbirim\yapistirilan`; değişken yoksa geçici dizin.
pub(crate) fn gorsel_dizini() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("kilim-ucbirim")
        .join("yapistirilan")
}

/// Görseli `dizin` altına yazar ve yolunu döndürür.
pub(crate) fn kaydet(gorsel: &ColorImage, dizin: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dizin)?;
    eskileri_sil(dizin);
    let an = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let [en, boy] = gorsel.size;
    let baytlar: Vec<u8> = gorsel
        .pixels
        .iter()
        .flat_map(|p| p.to_srgba_unmultiplied())
        .collect();
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive)
        .write_image(&baytlar, en as u32, boy as u32, ExtendedColorType::Rgba8)
        .map_err(io::Error::other)?;
    let yol = bos_ad_ayir(dizin, an)?;
    ucbirim_ayar::atomik_yaz(&yol, &png)?;
    Ok(yol)
}

/// Boş dosya açarak adı ayırır: aynı milisaniyedeki ikinci görsel ilkinin üstüne yazılmasın.
fn bos_ad_ayir(dizin: &Path, mut an: u128) -> io::Result<PathBuf> {
    loop {
        let yol = dizin.join(format!("{ON_EK}{an}.png"));
        match std::fs::File::create_new(&yol) {
            Ok(_) => return Ok(yol),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => an += 1,
            Err(e) => return Err(e),
        }
    }
}

/// Yalnız bu modülün yazdığı adları (`ekran-*.png`) ve yalnız süresi dolanları siler.
fn eskileri_sil(dizin: &Path) {
    let Ok(girdiler) = std::fs::read_dir(dizin) else {
        return;
    };
    for girdi in girdiler.flatten() {
        let ad = girdi.file_name().to_string_lossy().into_owned();
        let eski = girdi
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|g| g > SAKLAMA);
        if eski
            && ad.starts_with(ON_EK)
            && ad.ends_with(".png")
            && let Err(e) = std::fs::remove_file(girdi.path())
        {
            eprintln!("eski yapıştırma görseli silinemedi: {e}");
        }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use egui::Color32;

    #[test]
    fn gorsel_png_olur_eski_gorsel_silinir_baska_dosya_kalir() {
        let dizin = std::env::temp_dir().join(format!("kilim-gorsel-{}", std::process::id()));
        std::fs::create_dir_all(&dizin).unwrap();
        let cok_eski = SystemTime::now() - SAKLAMA - Duration::from_secs(60);
        for ad in ["ekran-1.png", "baska.png"] {
            let d = std::fs::File::create(dizin.join(ad)).unwrap();
            d.set_modified(cok_eski).unwrap();
        }
        let gorsel = ColorImage::new([2, 1], vec![Color32::RED, Color32::BLUE]);
        let yol = kaydet(&gorsel, &dizin).unwrap();
        let okunan = image::open(&yol).unwrap().to_rgba8();
        assert_eq!(okunan.dimensions(), (2, 1));
        assert_eq!(okunan.get_pixel(1, 0).0, [0, 0, 255, 255]);
        assert!(!dizin.join("ekran-1.png").exists());
        assert!(dizin.join("baska.png").exists());
        let (a, b) = (bos_ad_ayir(&dizin, 7), bos_ad_ayir(&dizin, 7));
        assert_ne!(a.unwrap(), b.unwrap());
        std::fs::remove_dir_all(&dizin).unwrap();
    }
}
