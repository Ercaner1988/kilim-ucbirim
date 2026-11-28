//! Pencere yapılandırma türleri, arka uç seçimi ve kapatma sözleşmesi.

use egui::IconData;
use kilim_tema::Varyant;
use std::sync::Arc;

/// `wgpu` grafik arka ucu seçimi. `glow` (OpenGL) Windows 11 + AMD tümleşik GPU'larda
/// kararma yaptığı için hiçbir koşulda etkinleştirilmez.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WgpuArkaUc {
    /// Varsayılan: DirectX 12 (`Backends::DX12`).
    #[default]
    DirectX12,
    /// Önce donanım Vulkan bağdaştırıcısını dener, yoksa DirectX 12'ye düşer.
    VulkanOnceDirectX12,
}

/// Sağ üst köşedeki pencere denetim düğmelerinin görünüm biçemi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PencereDugmeStili {
    /// Windows 11 ölçünlerine uygun Kilim temalı Simge (`—`), Büyüt/Önceki Boyut (`☐`/`❐`), Kapat (`×`).
    #[default]
    WindowsKilim,
    /// Nazar'ın klasik boncuk pencere düğmeleri (`Taşı`, `Büyüt`/`Geri Al`, `Gizle`).
    Boncuk,
}

/// Kapatma isteği (`×`, `Alt+F4` veya sistem menüsü) geldiğinde uygulamanın kararı.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KapatmaKarari {
    /// Pencereyi ve uygulamayı kapat.
    Kapat,
    /// Pencereyi gizle (Nazar tepsi kipi).
    TepsiyeGizle,
    /// Kapatmayı iptal et (ör. kullanıcı onayı bekleniyorsa).
    IptalEt,
}

/// Uygulamaların ortak pencere katmanına verdiği başlangıç yapılandırması.
#[derive(Clone)]
pub struct PencereYapilandirma {
    pub uygulama_id: String,
    pub baslik: String,
    pub baslangic_boyutu: [f32; 2],
    pub min_boyut: [f32; 2],
    pub max_boyut: Option<[f32; 2]>,
    /// Dış Kilim kenarlığı kalınlığı (px): tam Kilim `32.0`, Nazar `12.0`, kompakt uçbirim `6.0`.
    pub kenarlik_kalinligi: f32,
    /// Üst başlık / sekme şeridi yüksekliği (mantıksal px).
    pub baslik_yuksekligi: f32,
    /// Görev çubuğunda simge gösterilsin mi (`false`: Nazar açılır pencere kipi).
    pub gorev_cubugunda: bool,
    /// Pencere her zaman üstte kalsın mı (`true`: Nazar).
    pub her_zaman_ustte: bool,
    /// Varsayılan Kilim kenarlık varyantı (kayıtlı tercih yoksa).
    pub varsayilan_varyant: Varyant,
    pub wgpu_arka_uc: WgpuArkaUc,
    pub dugme_stili: PencereDugmeStili,
    pub simge: Option<Arc<IconData>>,
}

impl Default for PencereYapilandirma {
    fn default() -> Self {
        Self {
            uygulama_id: "kilim-uygulama".into(),
            baslik: "Kilim Uygulaması".into(),
            baslangic_boyutu: [1080.0, 680.0],
            min_boyut: [480.0, 320.0],
            max_boyut: None,
            kenarlik_kalinligi: 8.0,
            baslik_yuksekligi: 36.0,
            gorev_cubugunda: true,
            her_zaman_ustte: false,
            varsayilan_varyant: Varyant::CamGobegiAltin,
            wgpu_arka_uc: WgpuArkaUc::DirectX12,
            dugme_stili: PencereDugmeStili::WindowsKilim,
            simge: None,
        }
    }
}
