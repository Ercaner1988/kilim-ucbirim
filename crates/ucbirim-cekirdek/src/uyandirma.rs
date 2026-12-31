//! Kabuk çıktısı gelince hangi pencerenin uyandırılacağı.
//!
//! Görünmeyen pencerenin yeniden çizim istekleri eframe'de 100 ms'ye seyreltilir. Ana pencere gizliyken
//! açık duran ek pencerede yazı gecikmesin diye istek görünen bir pencereye yöneltilir.

use egui::{Context, Id, ViewportId};

fn kimlik() -> Id {
    Id::unique("ucbirim-uyandirilacak-pencere")
}

/// Görünen bir pencere seçer; ana pencere görünüyorsa odur.
pub fn uyandirma_hedefi_yaz(ctx: &Context, pencere: ViewportId) {
    ctx.data_mut(|d| d.insert_temp(kimlik(), pencere));
}

pub(crate) fn uyandir(ctx: &Context) {
    let hedef = ctx.data(|d| d.get_temp(kimlik()));
    ctx.request_repaint_of(hedef.unwrap_or(ViewportId::ROOT));
}
