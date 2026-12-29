//! # kilim-pencere
//!
//! **Kilim Uçbirim**, **Nazar** ve **İbnünnedim** uygulamaları için ortak Windows pencere,
//! `wgpu` (DirectX 12) ve Kilim tasarım katmanı.

pub mod ayar;
pub mod birakma;
pub mod cerceve;
pub mod dugmeler;
pub mod tasarim;
pub mod tepsi;
pub mod wgpu_kur;
pub mod win32;

pub use ayar::{KapatmaKarari, PencereDugmeStili, PencereYapilandirma, WgpuArkaUc};
pub use birakma::{Birakilanlar, birakilanlari_al};
pub use cerceve::{KilimCerceve, KilimUygulama, PencereDenetimi};
pub use dugmeler::{
    BaslikTusuDurumu, DUGME_GENISLIK, DugmeBolgeleri, PencereTusu, baslik_dili_ingilizce,
};
pub use eframe;
pub use tasarim::{
    Agirlik, BORDER_WIDTH, BatmisKagit, GAP_LG, GAP_MD, GAP_SM, GAP_XS, INSET_LG, INSET_MD,
    INSET_SM, RADIUS_CARD, RADIUS_CONTROL, RADIUS_FULL, SIZE_BODY, SIZE_CAPTION, SIZE_DISPLAY,
    SIZE_SUBTITLE, SIZE_TITLE, TasarimPaleti, batmis_kagit, inter_yazilarini_ekle,
    inter_yazilarini_kur, kagit_kart, kart, piksele_yuvarla, yazi_tipi, zengin_metin,
};
pub use tepsi::{Tepsi, TepsiOlayi};
pub use wgpu_kur::{bagdastirici_ozeti, wgpu_yapilandirmasi};

use eframe::egui::ViewportBuilder;

/// Ortak Kilim penceresini `eframe` + `wgpu` (DirectX 12) üzerinde başlatır.
///
/// # Hatalar
/// Pencere sistemi veya `wgpu` bağlamı kurulamazsa `eframe::Error` döndürür.
pub fn calistir<A, F>(ayar: PencereYapilandirma, kurucu: F) -> eframe::Result
where
    A: KilimUygulama + 'static,
    F: FnOnce(&eframe::CreationContext<'_>, &PencereYapilandirma) -> A + 'static,
{
    let mut viewport = ViewportBuilder::default()
        .with_title(ayar.baslik.clone())
        .with_inner_size(ayar.baslangic_boyutu)
        .with_min_inner_size(ayar.min_boyut)
        .with_decorations(true)
        .with_resizable(true)
        .with_taskbar(ayar.gorev_cubugunda)
        .with_transparent(false);
    // Bırakılan dosyaları `win32` alır (bkz. `birakma`).
    if cfg!(windows) {
        viewport = viewport.with_drag_and_drop(false);
    }

    if let Some(max_b) = ayar.max_boyut {
        viewport = viewport.with_max_inner_size(max_b);
    }
    if ayar.her_zaman_ustte {
        viewport = viewport.with_always_on_top();
    }
    if let Some(simge) = &ayar.simge {
        viewport = viewport.with_icon(simge.clone());
    }

    let secenekler = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: wgpu_yapilandirmasi(ayar.wgpu_arka_uc),
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        // Uçbirimde düz Ctrl+C/Ctrl+V kabuğa gider; pano kısayolları uygulama
        // düzeyinde Ctrl+Shift+C/V ile çözümlenir (Alacritty varsayılanı).
        clipboard_shortcuts: false,
        viewport,
        ..Default::default()
    };

    let app_id = ayar.uygulama_id.clone();
    eframe::run_native(
        &app_id,
        secenekler,
        Box::new(move |cc| {
            // Önce ortak varsayılan (Inter); uygulama kurucusu kendi yazılarını üstüne kurabilir.
            inter_yazilarini_kur(&cc.egui_ctx);
            let uygulama = kurucu(cc, &ayar);
            Ok(Box::new(KilimCerceve::yeni(cc, uygulama, ayar)))
        }),
    )
}
