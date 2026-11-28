//! `wgpu` (DirectX 12 / isteğe bağlı Vulkan) yapılandırması. OpenGL (`glow`) kesinlikle kapalıdır.

use crate::ayar::WgpuArkaUc;
use eframe::egui_wgpu::{self, SurfaceConfig, WgpuConfiguration, WgpuSetup, wgpu};

/// Seçilen arka uca uygun `WgpuConfiguration` üretir.
pub fn wgpu_yapilandirmasi(arka_uc: WgpuArkaUc) -> WgpuConfiguration {
    let mut ayar = WgpuConfiguration {
        surface: SurfaceConfig::LOW_LATENCY,
        ..Default::default()
    };

    if let WgpuSetup::CreateNew(yeni) = &mut ayar.wgpu_setup {
        yeni.power_preference = wgpu::PowerPreference::HighPerformance;
        yeni.instance_descriptor.backends = secilen_arka_uc(arka_uc);

        #[cfg(target_os = "windows")]
        {
            // Çift ekran / çoklu GPU düzeninde birincil ekranı süren adaptörü tercih et
            // (`rune-gpu/src/pick.rs` ilkesiyle uyumlu düşük gecikmeli prezentasyon).
            let dx12_mi = matches!(arka_uc, WgpuArkaUc::DirectX12);
            if dx12_mi {
                yeni.instance_descriptor.backends = wgpu::Backends::DX12;
            }
        }
    }

    ayar
}

fn secilen_arka_uc(arka_uc: WgpuArkaUc) -> wgpu::Backends {
    #[cfg(target_os = "windows")]
    {
        match arka_uc {
            WgpuArkaUc::DirectX12 => wgpu::Backends::DX12,
            WgpuArkaUc::VulkanOnceDirectX12 => {
                if donanim_vulkan_var() {
                    wgpu::Backends::VULKAN
                } else {
                    wgpu::Backends::DX12
                }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = arka_uc;
        wgpu::Backends::PRIMARY
    }
}

#[cfg(target_os = "windows")]
fn donanim_vulkan_var() -> bool {
    let mut tanim = wgpu::InstanceDescriptor::new_without_display_handle();
    tanim.backends = wgpu::Backends::VULKAN;
    let ornek = wgpu::Instance::new(tanim);
    pollster::block_on(ornek.enumerate_adapters(wgpu::Backends::VULKAN))
        .iter()
        .any(|a| a.get_info().device_type != wgpu::DeviceType::Cpu)
}

/// Etkin `wgpu` bağdaştırıcı bilgisini kısa özet olarak döndürür (tanılama / Hakkında için).
pub fn bagdastirici_ozeti(rs: Option<&egui_wgpu::RenderState>) -> String {
    match rs {
        Some(rs) => {
            let info = rs.adapter.get_info();
            format!(
                "{:?} · {} ({:?})",
                info.backend, info.name, info.device_type
            )
        }
        None => "Bilinmiyor".to_string(),
    }
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn varsayilan_directx12_secilir() {
        let b = secilen_arka_uc(WgpuArkaUc::DirectX12);
        #[cfg(target_os = "windows")]
        assert_eq!(b, wgpu::Backends::DX12);
        #[cfg(not(target_os = "windows"))]
        assert_eq!(b, wgpu::Backends::PRIMARY);
    }
}
