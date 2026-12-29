//! Kilim Uçbirim — `alacritty_terminal` + `egui`/`wgpu` (DirectX 12) + `kilim-pencere`.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use kilim_pencere::{PencereDugmeStili, PencereYapilandirma, WgpuArkaUc};
use kilim_tema::Varyant;
use ucbirim_arayuz::{TEMA_ADI, UcbirimUygulamasi, komut_satiri_dizini};
use ucbirim_ayar::{Ayarlar, GpuArkaUcSecimi};
use ucbirim_devralma::tekil;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ayar = Ayarlar::yukle();
    let gomulu = ucbirim_devralma::gomulu_baslatma_mi(std::env::args_os());
    let ayri_pencere = std::env::args_os().any(|a| a == "--yeni-pencere");
    let tek_pencere = ayar.tek_pencere && !ayri_pencere;
    let sekme_iste = || tekil::sekme_iste(komut_satiri_dizini().as_deref());
    if tek_pencere && !gomulu && sekme_iste() {
        return Ok(()); // Açık pencere sekmeyi üstlendi.
    }
    // Windows varsayılan uçbirim devri: COM `-Embedding` ile başlattıysa sınıf kaydı hemen
    // yapılmalı. Normal açılışta da kaydolur; böylece yeni konsollar çalışan pencereye sekme olur.
    let mut devralma = ucbirim_devralma::dinlemeye_basla()
        .inspect_err(|e| eprintln!("devralma dinleyicisi başlatılamadı: {e}"))
        .ok();
    if tek_pencere {
        if gomulu && tekil::aracilik_et(|| drop(devralma.take())) {
            return Ok(()); // Gelen konsollar açık pencereye aktarıldı.
        }
        if let Err(e) = tekil::sahiplen() {
            // Aynı anda açılan başka bir Kilim sahipliği almış olabilir.
            if !gomulu && sekme_iste() {
                return Ok(());
            }
            eprintln!("tek pencere kurulamadı: {e}");
        }
    }
    let wgpu_arka_uc = match ayar.gpu_arka_ucu {
        GpuArkaUcSecimi::DirectX12 => WgpuArkaUc::DirectX12,
        GpuArkaUcSecimi::VulkanOnceDirectX12 => WgpuArkaUc::VulkanOnceDirectX12,
    };
    let pencere_ayari = PencereYapilandirma {
        uygulama_id: TEMA_ADI.into(),
        baslik: "Kilim Uçbirim".into(),
        baslangic_boyutu: [1120.0, 700.0],
        min_boyut: [520.0, 340.0],
        max_boyut: None,
        kenarlik_kalinligi: ayar.kenarlik_kalinligi,
        baslik_yuksekligi: 36.0,
        gorev_cubugunda: true,
        her_zaman_ustte: false,
        varsayilan_varyant: Varyant::CamGobegiAltin,
        wgpu_arka_uc,
        dugme_stili: PencereDugmeStili::Boncuk,
        simge: kilim_pencere::eframe::icon_data::from_png_bytes(include_bytes!(
            "../../../assets/kilim-ucbirim-icon.png"
        ))
        .ok()
        .map(std::sync::Arc::new),
    };

    kilim_pencere::calistir(pencere_ayari, move |cc, _| {
        if ayri_pencere {
            UcbirimUygulamasi::yeni(cc)
        } else {
            UcbirimUygulamasi::hatirlayan(cc)
        }
    })?;
    Ok(())
}
