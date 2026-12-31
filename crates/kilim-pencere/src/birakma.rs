//! Gezgin'den pencereye bırakılan dosyalar.
//!
//! winit'in OLE hedefi yönetici penceresinde çalışmaz: Windows, normal yetkili Gezgin'den gelen
//! OLE bırakmasını engeller. Bu yüzden Windows'ta OLE kapalıdır, `WM_DROPFILES` dinlenir
//! (bkz. `win32`); öteki sistemlerde egui'nin kendi listesi okunur.

use eframe::egui::{Context, Id, Pos2, ViewportId, pos2};
use std::path::PathBuf;

/// Bırakılan yollar ve bırakma noktası (mantıksal px; bilinmiyorsa `None`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Birakilanlar {
    pub yollar: Vec<PathBuf>,
    pub nokta: Option<Pos2>,
}

fn kimlik(pencere: ViewportId) -> Id {
    Id::unique(("kilim-birakilan-dosyalar", pencere))
}

/// Pencere işleyicisinden gelen dosyaları `pencere`nin sonraki karesine bırakır; `piksel` istemci
/// konumudur.
pub fn dosyalari_birak(
    ctx: &Context,
    pencere: ViewportId,
    yollar: Vec<PathBuf>,
    piksel: (i32, i32),
) {
    let ppp = ctx.input_for(pencere, |i| i.pixels_per_point);
    ctx.data_mut(|d| {
        let kuyruk = d.get_temp_mut_or_default::<Birakilanlar>(kimlik(pencere));
        kuyruk.yollar.extend(yollar);
        kuyruk.nokta = Some(pos2(piksel.0 as f32 / ppp, piksel.1 as f32 / ppp));
    });
    ctx.request_repaint();
}

/// Çizilen pencerede bekleyen dosyaları alır ve kuyruğu boşaltır.
pub fn birakilanlari_al(ctx: &Context) -> Birakilanlar {
    let kimlik = kimlik(ctx.viewport_id());
    let mut b = ctx
        .data_mut(|d| d.remove_temp::<Birakilanlar>(kimlik))
        .unwrap_or_default();
    ctx.input(|i| {
        b.yollar
            .extend(i.raw.dropped_files.iter().map(|d| d.path().to_path_buf()));
        b.nokta = b.nokta.or(i.pointer.latest_pos());
    });
    b
}

#[cfg(test)]
mod sinama {
    use super::*;

    #[test]
    fn birakilanlar_birikir_ve_bir_kez_alinir() {
        let ctx = Context::default();
        let (ana, ek) = (ViewportId::ROOT, ViewportId::from_hash_of("ek"));
        dosyalari_birak(&ctx, ana, vec!["a.png".into()], (1, 2));
        dosyalari_birak(&ctx, ek, vec!["baska-pencereye.png".into()], (5, 5));
        dosyalari_birak(&ctx, ana, vec!["b.mp4".into()], (30, 40));
        let b = birakilanlari_al(&ctx);
        assert_eq!(b.yollar, [PathBuf::from("a.png"), PathBuf::from("b.mp4")]);
        assert_eq!(b.nokta, Some(pos2(30.0, 40.0)));
        assert!(birakilanlari_al(&ctx).yollar.is_empty());
    }
}
