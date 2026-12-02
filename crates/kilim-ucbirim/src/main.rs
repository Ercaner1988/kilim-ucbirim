//! Kilim Uçbirim — `alacritty_terminal` + `egui`/`wgpu` (DirectX 12) + `kilim-pencere`.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use kilim_pencere::{PencereDugmeStili, PencereYapilandirma, WgpuArkaUc};
use kilim_tema::Varyant;
use ucbirim_arayuz::{TEMA_ADI, UcbirimUygulamasi};
use ucbirim_ayar::{Ayarlar, GpuArkaUcSecimi};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Windows varsayılan uçbirim devri: COM `-Embedding` ile başlattıysa sınıf kaydı hemen
    // yapılmalı. Normal açılışta da kaydolur; böylece yeni konsollar çalışan pencereye sekme olur.
    let _devralma = ucbirim_devralma::dinlemeye_basla()
        .inspect_err(|e| eprintln!("devralma dinleyicisi başlatılamadı: {e}"))
        .ok();
    let ayar = Ayarlar::yukle();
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

    kilim_pencere::calistir(pencere_ayari, |cc, _| UcbirimUygulamasi::yeni(cc))?;
    Ok(())
}
