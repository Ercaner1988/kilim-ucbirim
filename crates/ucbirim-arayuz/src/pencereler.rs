//! Çok satırlı yapıştırma onay kutusu, Buyruk Paleti, Ayarlar, Geçmişte Arama,
//! Sekme Yeniden Adlandırma ve Hakkında pencereleri (tümü duru Türkçe).

use egui::{
    Align, Context, Key, Layout, Response, RichText, Role, ScrollArea, TextEdit, WidgetInfo,
    Window, vec2,
};
use kilim_pencere::{Agirlik, TasarimPaleti, kart, zengin_metin};
use kilim_tema::{
    PencereDugmesi, Rol, RolVer, TemaTercihi, dugme, karsitlik_ayarla, pencere_dugmesi,
};
use ucbirim_ayar::{Ayarlar, Eylem, GpuArkaUcSecimi, SekmeKenarlikRengi};
use ucbirim_cekirdek::{KabukProfili, YapistirmaAnalizi};
use ucbirim_tuval::UcbirimRenkleri;

fn kart_basligi(ui: &mut egui::Ui, metin: &str, palet: &TasarimPaleti) {
    ui.label(zengin_metin(
        metin,
        14.0,
        Agirlik::YariKalin,
        palet.murekkep,
    ));
}

/// Pencere kapatma işlevi için Kilim'in kırmızı akik boncuğu.
pub fn kapatma_boncugu(ui: &mut egui::Ui, id: &'static str, etiket: &'static str) -> Response {
    ui.push_id(id, |ui| {
        let response = pencere_dugmesi(ui, PencereDugmesi::Gizle, 20.0);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), etiket));
        response.on_hover_text(etiket)
    })
    .inner
}

/// Modal başlık satırı: solda **kimlik boncuğu**, sağda kırmızı akik kapatma boncuğu.
///
/// Boncuk dili (temalarda tutarlı): kapatma → akik, yeni → firuze, menü → kehribar,
/// ayarlar → telkari, buyruk paleti → lapis, hakkında → sırma, arama → nazar.
fn pencere_basligi(
    ui: &mut egui::Ui,
    kimlik: kilim_tema::Boncuk,
    id: &'static str,
    etiket: &'static str,
) -> bool {
    // Satır yüksekliği AÇIKÇA sınırlanır: sınırsız bir düzen pencerenin tüm
    // yüksekliğini alır, boncuk dikeyde ortalanır ve altındaki `ScrollArea` sıfır
    // yükseklikle kalıp içerik görünmez olur.
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 22.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            let _ = kilim_tema::boncuk_dugme(ui, kimlik, "", 20.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                kapatma_boncugu(ui, id, etiket).clicked()
            })
            .inner
        },
    )
    .inner
}

#[derive(Clone, Debug)]
pub enum YapistirmaKarari {
    Iptal,
    OlduguGibi(String),
    TekSatir(String),
}

/// Çok satırlı veya birden fazla buyruk içeren pano yapıştırma onay penceresi.
pub fn yapistirma_onayi_ciz(
    ctx: &Context,
    analiz: &YapistirmaAnalizi,
    palet: &TasarimPaleti,
) -> Option<YapistirmaKarari> {
    let mut karar = None;
    Window::new("Yapıştırma Onayı")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .default_width(480.0)
        .rol(Rol::Pencere)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                let renk = karsitlik_ayarla(palet.uyari, palet.yuzey, 3.0, &kilim_tema::acik());
                ui.label(RichText::new("⚠").size(20.0).color(renk));
                let mesaj = format!(
                    "Panodaki metin {} satır içeriyor ve birden fazla buyruk çalıştırabilir.",
                    analiz.satir_sayisi
                );
                ui.label(zengin_metin(
                    mesaj,
                    13.5,
                    Agirlik::YariKalin,
                    palet.murekkep,
                ));
            });

            egui::Frame::new()
                .fill(palet.zem)
                .stroke(egui::Stroke::new(1.0, palet.cizgi))
                .corner_radius(4)
                .inner_margin(8)
                .show(ui, |ui| {
                    ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                        let onizleme = RichText::new(&analiz.onizleme)
                            .monospace()
                            .size(12.0)
                            .color(palet.murekkep);
                        ui.add(egui::Label::new(onizleme).wrap());
                    });
                });

            ui.horizontal(|ui| {
                if ui.add(dugme(ui, Rol::DugmeIkincil, "İptal")).clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    karar = Some(YapistirmaKarari::Iptal);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(dugme(ui, Rol::DugmeBirincil, "Olduğu Gibi Yapıştır"))
                        .clicked()
                    {
                        karar = Some(YapistirmaKarari::OlduguGibi(analiz.onizleme.clone()));
                    }
                    if ui
                        .add(dugme(ui, Rol::DugmeIkincil, "Tek Satır Olarak Yapıştır"))
                        .clicked()
                    {
                        karar = Some(YapistirmaKarari::TekSatir(analiz.tek_satir_hali.clone()));
                    }
                });
            });
        });
    karar
}

#[derive(Clone, Debug)]
pub enum PaletSecimi {
    Eylem(Eylem),
    Kabuk(KabukProfili),
    YenidenAdlandir,
    Kapat,
}

/// Palet satırı üretir: (görünen ad, kısayol, eylem) üçlüsü.
macro_rules! eylem_satiri {
    ($ad:expr, $kisayol:expr, $eylem:expr) => {
        ($ad.into(), $kisayol, PaletSecimi::Eylem($eylem))
    };
}

/// `Ctrl+Shift+P` Buyruk Paleti.
pub fn buyruk_paleti_ciz(
    ctx: &Context,
    sorgu: &mut String,
    profiller: &[KabukProfili],
    palet: &TasarimPaleti,
) -> Option<PaletSecimi> {
    let mut secim = None;

    Window::new("Buyruk Paleti")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 64.0))
        .default_width(460.0)
        .rol(Rol::Pencere)
        .show(ctx, |ui| {
            if pencere_basligi(
                ui,
                kilim_tema::Boncuk::Lapis,
                "buyruk-palet-kapat",
                "Buyruk paletini kapat",
            ) {
                secim = Some(PaletSecimi::Kapat);
                return;
            }

            let r = ui.add(
                TextEdit::singleline(sorgu)
                    .hint_text("Buyruk veya kabuk ara…")
                    .desired_width(f32::INFINITY),
            );
            r.request_focus();

            if ui.input(|i| i.key_pressed(Key::Escape)) {
                secim = Some(PaletSecimi::Kapat);
            }

            let aranan = sorgu.trim().to_ascii_lowercase();
            let mut adaylar: Vec<(String, &'static str, PaletSecimi)> = vec![
                eylem_satiri!("Yeni Sekme (Varsayılan)", "Ctrl+Shift+T", Eylem::YeniSekme),
                eylem_satiri!(
                    "Sekmeyi veya Bölmeyi Kapat",
                    "Ctrl+Shift+W",
                    Eylem::SekmeVeyaBolmeKapat
                ),
                eylem_satiri!(
                    "Dizin Seçerek Yeni Sekme Aç",
                    "Ctrl+Shift+O",
                    Eylem::DizinSecerekYeniSekme
                ),
                eylem_satiri!("Yatay Böl", "Alt+Shift+-", Eylem::YatayBol),
                eylem_satiri!("Dikey Böl", "Alt+Shift++", Eylem::DikeyBol),
                eylem_satiri!("Akıllı Böl", "Alt+Shift+D", Eylem::AkilliBol),
                (
                    "Etkin Sekmeyi Yeniden Adlandır".into(),
                    "",
                    PaletSecimi::YenidenAdlandir,
                ),
                eylem_satiri!("Kopyala", "Ctrl+Shift+C", Eylem::Kopyala),
                eylem_satiri!("Yapıştır", "Ctrl+Shift+V / Shift+Insert", Eylem::Yapistir),
                eylem_satiri!("Geçmişte Ara", "Ctrl+Shift+F", Eylem::GecmisteAra),
                eylem_satiri!(
                    "Geçmişte Geriye Ara",
                    "Ctrl+Shift+B",
                    Eylem::GecmisteGeriAra
                ),
                eylem_satiri!("Ayarlar", "Ctrl+,", Eylem::Ayarlar),
                eylem_satiri!("Yazıyı Büyüt", "Ctrl+=/Ctrl++", Eylem::YaziBuyut),
                eylem_satiri!("Yazıyı Küçült", "Ctrl+-", Eylem::YaziKucult),
                eylem_satiri!("Yazı Boyutunu Sıfırla", "Ctrl+0", Eylem::YaziSifirla),
            ];
            for p in profiller {
                adaylar.push((
                    format!("Yeni Kabuk: {}", p.ad),
                    "",
                    PaletSecimi::Kabuk(p.clone()),
                ));
            }

            ui.add_space(6.0);
            ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                for (ad, kisayol, e) in adaylar {
                    if !aranan.is_empty() && !ad.to_ascii_lowercase().contains(&aranan) {
                        continue;
                    }
                    let satir = ui.horizontal(|ui| {
                        let b = ui.selectable_label(false, ad);
                        if !kisayol.is_empty() {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(zengin_metin(kisayol, 11.5, Agirlik::Normal, palet.soluk));
                            });
                        }
                        b
                    });
                    if satir.inner.clicked() {
                        secim = Some(e);
                    }
                }
            });
        });

    secim
}

/// `Ctrl+,` Ayarlar penceresi.
pub fn ayarlar_penceresi_ciz(
    ctx: &Context,
    acik: &mut bool,
    ayar: &mut Ayarlar,
    tercih: &mut TemaTercihi,
    profiller: &[KabukProfili],
    palet: &TasarimPaleti,
    durum_mesaji: &mut Option<String>,
) -> bool {
    let mut degisti = false;
    Window::new("Ayarlar")
        .collapsible(false)
        .resizable(true)
        .default_size(vec2(520.0, 520.0))
        .rol(Rol::Pencere)
        .show(ctx, |ui| {
            if pencere_basligi(
                ui,
                kilim_tema::Boncuk::Telkari,
                "ayarlar-kapat",
                "Ayarları kapat",
            ) {
                *acik = false;
                return;
            }

            ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;

                kart(ui, palet, |ui| {
                    kart_basligi(ui, "Kilim Görünümü", palet);
                    ui.horizontal(|ui| {
                        if kilim_tema::tema_secici(ui, tercih) {
                            tercih.kaydet("kilim-ucbirim");
                            degisti = true;
                        }
                        ui.add_space(12.0);
                        ui.label("Dış kenarlık:");
                        degisti |= ui
                            .add(
                                egui::Slider::new(&mut ayar.kenarlik_kalinligi, 0.0..=32.0)
                                    .suffix(" px"),
                            )
                            .changed();
                    });
                    ui.horizontal(|ui| {
                        ui.label("Sekme kenarlığı:");
                        let secili = match ayar.sekme_kenarlik_rengi {
                            SekmeKenarlikRengi::Firuze => "Firuze (turkuaz)",
                            SekmeKenarlikRengi::Akik => "Akik (kırmızı)",
                        };
                        egui::ComboBox::from_id_salt("sekme-kenarlik-rengi")
                            .selected_text(secili)
                            .show_ui(ui, |ui| {
                                degisti |= ui
                                    .selectable_value(
                                        &mut ayar.sekme_kenarlik_rengi,
                                        SekmeKenarlikRengi::Firuze,
                                        "Firuze (turkuaz)",
                                    )
                                    .changed();
                                degisti |= ui
                                    .selectable_value(
                                        &mut ayar.sekme_kenarlik_rengi,
                                        SekmeKenarlikRengi::Akik,
                                        "Akik (kırmızı)",
                                    )
                                    .changed();
                            });
                    });
                });

                kart(ui, palet, |ui| {
                    kart_basligi(ui, "Yazı Tipi ve Görünüm", palet);
                    ui.horizontal(|ui| {
                        ui.label("Yazı tipi:");
                        degisti |= ui.text_edit_singleline(&mut ayar.yazi_tipi).changed();
                    });
                    ui.horizontal(|ui| {
                        ui.label("Boyut:");
                        degisti |= ui
                            .add(egui::Slider::new(&mut ayar.yazi_boyutu, 9.0..=28.0).suffix(" pt"))
                            .changed();
                    });
                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.yol_cubugu_goster,
                        "Alt çalışma dizini çubuğunu göster",
                    )
                    .changed();
                    degisti |=
                        kilim_tema::kutu(ui, &mut ayar.imlec_yanip_sonsun, "İmleç yanıp sönsün")
                            .changed();
                    ui.horizontal(|ui| {
                        ui.label("Çizim arka ucu (wgpu):");
                        let (dx12, vulkan) =
                            ("DirectX 12 (Varsayılan)", "Vulkan Öncelikli (DX12 Yedek)");
                        let secili_gpu = match ayar.gpu_arka_ucu {
                            GpuArkaUcSecimi::DirectX12 => dx12,
                            GpuArkaUcSecimi::VulkanOnceDirectX12 => vulkan,
                        };
                        egui::ComboBox::from_id_salt("gpu-arka-uc")
                            .selected_text(secili_gpu)
                            .show_ui(ui, |ui| {
                                degisti |= ui
                                    .selectable_value(
                                        &mut ayar.gpu_arka_ucu,
                                        GpuArkaUcSecimi::DirectX12,
                                        dx12,
                                    )
                                    .changed();
                                degisti |= ui
                                    .selectable_value(
                                        &mut ayar.gpu_arka_ucu,
                                        GpuArkaUcSecimi::VulkanOnceDirectX12,
                                        vulkan,
                                    )
                                    .changed();
                            });
                        ui.label(zengin_metin(
                            "Yeniden başlatmada geçerlidir",
                            11.0,
                            Agirlik::Normal,
                            palet.soluk,
                        ));
                    });
                });

                kart(ui, palet, |ui| {
                    kart_basligi(ui, "Uçbirim Zemini", palet);
                    ui.horizontal(|ui| {
                        ui.label("Zemin rengi:");
                        let mut renk = UcbirimRenkleri::kilimden(palet, ayar).arka_plan_opak;
                        if egui::color_picker::color_edit_button_srgba(
                            ui,
                            &mut renk,
                            egui::color_picker::Alpha::Opaque,
                        )
                        .changed()
                        {
                            let [r, g, b, _] = renk.to_srgba_unmultiplied();
                            ayar.terminal_zemin_rengi = Some([r, g, b]);
                            degisti = true;
                        }
                        if ayar.terminal_zemin_rengi.is_some()
                            && ui
                                .add(dugme(ui, Rol::DugmeIkincil, "Tema varsayılanı"))
                                .clicked()
                        {
                            ayar.terminal_zemin_rengi = None;
                            degisti = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Opaklık:");
                        degisti |= ui
                            .add(
                                egui::Slider::new(
                                    &mut ayar.terminal_zemin_opakligi,
                                    ucbirim_ayar::ZEMIN_OPAKLIGI_ENAZ
                                        ..=ucbirim_ayar::ZEMIN_OPAKLIGI_ENCOK,
                                )
                                .suffix("%"),
                            )
                            .changed();
                    });
                    ui.label(zengin_metin(
                        "Düşük opaklık, arkadaki parşömen dokusunu daha görünür yapar.",
                        11.5,
                        Agirlik::Normal,
                        palet.soluk,
                    ));
                });

                kart(ui, palet, |ui| {
                    kart_basligi(ui, "Kabuk, Dizin ve Güvenlik", palet);
                    ui.horizontal(|ui| {
                        ui.label("Varsayılan kabuk:");
                        let secili_ad = ayar
                            .varsayilan_kabuk
                            .as_deref()
                            .and_then(|id| profiller.iter().find(|p| p.id == id))
                            .map_or("Otomatik (İlk algılanan)", |p| p.ad.as_str());
                        egui::ComboBox::from_id_salt("varsayilan-kabuk")
                            .selected_text(secili_ad)
                            .show_ui(ui, |ui| {
                                for p in profiller {
                                    let secili =
                                        ayar.varsayilan_kabuk.as_deref() == Some(p.id.as_str());
                                    if ui.selectable_label(secili, &p.ad).clicked() {
                                        ayar.varsayilan_kabuk = Some(p.id.clone());
                                        degisti = true;
                                    }
                                }
                            });
                    });

                    ui.horizontal(|ui| {
                        ui.label("Başlangıç dizini:");
                        let mut d_str = ayar.varsayilan_dizin.clone().unwrap_or_default();
                        if ui
                            .add(
                                TextEdit::singleline(&mut d_str).hint_text("Varsayılan (Masaüstü)"),
                            )
                            .changed()
                        {
                            ayar.varsayilan_dizin = (!d_str.trim().is_empty()).then_some(d_str);
                            degisti = true;
                        }
                        if ui.add(dugme(ui, Rol::DugmeIkincil, "Seç…")).clicked()
                            && let Some(secilen) = rfd::FileDialog::new().pick_folder()
                        {
                            ayar.varsayilan_dizin = Some(secilen.to_string_lossy().into_owned());
                            degisti = true;
                        }
                    });

                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.cok_satirli_yapistirma_onayi,
                        "Çok satırlı yapıştırmada onay sor",
                    )
                    .changed();
                });

                kart(ui, palet, |ui| {
                    kart_basligi(ui, "Komut Köprüsü", palet);
                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.kopru_etkin,
                        "Yerel komut köprüsünü aç (127.0.0.1)",
                    )
                    .changed();
                    ui.label(zengin_metin(
                        "Açıkken `kilim-kopru` istemcisi açık bölmelerde buyruk çalıştırıp \
                         çıktıyı okuyabilir. Köprü yalnız geri döngüde dinler ve her bağlantıda \
                         jeton ister; kapalıyken hiçbir bağlantı kabul edilmez.",
                        11.5,
                        Agirlik::Normal,
                        palet.soluk,
                    ));
                });

                ui.horizontal(|ui| {
                    if ui
                        .add(dugme(ui, Rol::DugmeBirincil, "Ayarları Kaydet"))
                        .clicked()
                    {
                        *durum_mesaji = Some(match ayar.kaydet() {
                            Ok(()) => "Ayarlar ucbirim.toml dosyasına kaydedildi.".into(),
                            Err(e) => format!("Kaydedilemedi: {e}"),
                        });
                    }
                    if let Some(y) = Ayarlar::dosya_yolu() {
                        ui.label(zengin_metin(
                            y.display().to_string(),
                            11.0,
                            Agirlik::Normal,
                            palet.soluk,
                        ));
                    }
                });
                if let Some(m) = durum_mesaji {
                    ui.label(zengin_metin(m.as_str(), 12.0, Agirlik::Orta, palet.vurgu));
                }
            });
        });
    degisti
}

/// Hakkında penceresi (`wgpu` adaptör bilgisi dahil).
pub fn hakkinda_penceresi_ciz(
    ctx: &Context,
    acik: &mut bool,
    gpu_ozet: &str,
    palet: &TasarimPaleti,
) {
    Window::new("Hakkında — Kilim Uçbirim")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .default_width(400.0)
        .rol(Rol::Pencere)
        .show(ctx, |ui| {
            if pencere_basligi(
                ui,
                kilim_tema::Boncuk::Sirma,
                "hakkinda-kapat",
                "Hakkında penceresini kapat",
            ) {
                *acik = false;
                return;
            }
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(zengin_metin(
                "Kilim Uçbirim v0.1.0",
                16.0,
                Agirlik::YariKalin,
                palet.murekkep,
            ));
            ui.label("alacritty_terminal + Windows ConPTY + egui/wgpu (DirectX 12) + kilim-tema");
            ui.separator();
            ui.label(zengin_metin(
                format!("Çizim Bağdaştırıcısı: {gpu_ozet}"),
                12.0,
                Agirlik::Normal,
                palet.soluk,
            ));
            ui.label(zengin_metin(
                "Ortak pencere katmanı: kilim-pencere (Uçbirim · Nazar · İbnünnedim)",
                12.0,
                Agirlik::Normal,
                palet.soluk,
            ));
        });
}

/// Sekme yeniden adlandırma iletişim kutusu.
pub fn yeniden_adlandir_penceresi_ciz(
    ctx: &Context,
    ad_tamponu: &mut String,
    palet: &TasarimPaleti,
) -> Option<Option<String>> {
    let mut sonuc = None;
    Window::new("Sekmeyi Yeniden Adlandır")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .default_width(340.0)
        .rol(Rol::Pencere)
        .show(ctx, |ui| {
            let _ = palet;
            let r = ui.add(TextEdit::singleline(ad_tamponu).desired_width(f32::INFINITY));
            r.request_focus();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(dugme(ui, Rol::DugmeIkincil, "İptal")).clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    sonuc = Some(None);
                }
                if ui.add(dugme(ui, Rol::DugmeBirincil, "Uygula")).clicked()
                    || ui.input(|i| i.key_pressed(Key::Enter))
                {
                    sonuc = Some(Some(ad_tamponu.clone()));
                }
            });
        });
    sonuc
}

#[cfg(test)]
mod sinama {
    use super::pencere_basligi;

    /// Kapatma boncuğu satırı pencerenin tüm yüksekliğini almamalı: alırsa boncuk
    /// dikeyde ortalanır ve altındaki içerik (ayarların `ScrollArea`'sı) sıfır
    /// yükseklikle görünmez olur.
    #[test]
    fn kapatma_satiri_yuksekligi_sinirlidir() {
        let ctx = egui::Context::default();
        let mut satir = 0.0_f32;
        let mut kalan = 0.0_f32;
        let mut cikti = ctx.run_ui(egui::RawInput::default(), |ui| {
            let ust = ui.cursor().top();
            let _ = pencere_basligi(ui, kilim_tema::Boncuk::Tesbih, "sinama-kapat", "Kapat");
            satir = ui.cursor().top() - ust;
            kalan = ui.available_height();
        });
        // Başsız bağlamda doku güncellemelerini uygulayacak bir çizici yok.
        cikti.textures_delta.clear();
        assert!(satir <= 30.0, "kapatma satırı çok yüksek: {satir} px");
        assert!(kalan > 100.0, "içeriğe yer kalmadı: {kalan} px");
    }
}
