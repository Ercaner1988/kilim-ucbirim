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
use ucbirim_ayar::{Ayarlar, Eylem, GpuArkaUcSecimi, KisayolAyarlari, SekmeKenarlikRengi};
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
                    || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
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
                if ui
                    .add(dugme(ui, Rol::DugmeIkincil, "İptal"))
                    .on_hover_text("İptal (Esc)")
                    .clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    karar = Some(YapistirmaKarari::Iptal);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(dugme(ui, Rol::DugmeBirincil, "Olduğu Gibi Yapıştır"))
                        .on_hover_text("Olduğu Gibi Yapıştır (Ctrl+Enter)")
                        .clicked()
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::Enter))
                    {
                        karar = Some(YapistirmaKarari::OlduguGibi(analiz.onizleme.clone()));
                    }
                    if ui
                        .add(dugme(ui, Rol::DugmeIkincil, "Tek Satır Olarak Yapıştır"))
                        .on_hover_text("Tek Satır Olarak Yapıştır (Alt+T)")
                        .clicked()
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, Key::T))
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
    Kapat,
}

/// `Ctrl+Shift+P` Buyruk Paleti.
pub fn buyruk_paleti_ciz(
    ctx: &Context,
    sorgu: &mut String,
    profiller: &[KabukProfili],
    palet: &TasarimPaleti,
    kisayollar: &KisayolAyarlari,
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
                "Buyruk paletini kapat (Esc)",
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
            let satir = |ad: &str, e| (ad.to_owned(), kisayollar.etiket(e), PaletSecimi::Eylem(e));
            let mut adaylar = vec![
                satir("Yeni Sekme (Varsayılan)", Eylem::YeniSekme),
                satir("Sekmeyi veya Bölmeyi Kapat", Eylem::SekmeVeyaBolmeKapat),
                satir("Dizin Seçerek Yeni Sekme Aç", Eylem::DizinSecerekYeniSekme),
                satir("Yatay Böl", Eylem::YatayBol),
                satir("Dikey Böl", Eylem::DikeyBol),
                satir("Akıllı Böl", Eylem::AkilliBol),
                satir("Etkin Sekmeyi Yeniden Adlandır", Eylem::YenidenAdlandir),
                satir("Etkin Sekmeyi Çoğalt", Eylem::SekmeCogalt),
                satir("Etkin Sekmeyi Kapat", Eylem::SekmeKapat),
                satir("Sağdaki Sekmeleri Kapat", Eylem::SagdakileriKapat),
                satir("Diğer Sekmeleri Kapat", Eylem::DigerleriniKapat),
                satir("Sekmeyi Sola Taşı", Eylem::SekmeyiSolaTasi),
                satir("Sekmeyi Sağa Taşı", Eylem::SekmeyiSagaTasi),
                satir("Önceki Sekme", Eylem::OncekiSekme),
                satir("Sonraki Sekme", Eylem::SonrakiSekme),
                satir("Sonraki Bölme", Eylem::SonrakiBolme),
                satir("Önceki Bölme", Eylem::OncekiBolme),
                satir("Tümünü Seç", Eylem::TumunuSec),
                satir("Ekranı Temizle", Eylem::EkraniTemizle),
                satir("Çalışma Dizinini Değiştir", Eylem::DizinDegistir),
                satir("Üst Dizine Geç", Eylem::UstDizineGec),
                satir("Dizin Yolunu Kopyala", Eylem::DizinYoluKopyala),
                satir("Dizin Yer İmleri", Eylem::DizinYerImleri),
                satir("Bu Dizini Yer İmlerine Kaydet", Eylem::DiziniYerImineEkle),
                satir("Dizini Windows Gezgini’nde Aç", Eylem::GezgindeAc),
                satir("Kopyala", Eylem::Kopyala),
                satir("Yapıştır", Eylem::Yapistir),
                satir("Geçmişte Ara", Eylem::GecmisteAra),
                satir("Geçmişte Geriye Ara", Eylem::GecmisteGeriAra),
                satir("Ayarlar", Eylem::Ayarlar),
                satir("Hakkında", Eylem::Hakkinda),
                satir("Yazıyı Büyüt", Eylem::YaziBuyut),
                satir("Yazıyı Küçült", Eylem::YaziKucult),
                satir("Yazı Boyutunu Sıfırla", Eylem::YaziSifirla),
            ];
            for (idx, p) in profiller.iter().enumerate() {
                adaylar.push((
                    format!("Yeni Kabuk: {}", p.ad),
                    if idx < 9 {
                        kisayollar.etiket(Eylem::KabukAc(idx as u8 + 1))
                    } else {
                        String::new()
                    },
                    PaletSecimi::Kabuk(p.clone()),
                ));
            }

            ui.add_space(6.0);
            adaylar.retain(|(ad, _, _)| {
                aranan.is_empty() || ad.to_ascii_lowercase().contains(&aranan)
            });
            let enter =
                !aranan.is_empty() && adaylar.len() == 1 && ui.input(|i| i.key_pressed(Key::Enter));
            ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                for (ad, kisayol, e) in adaylar {
                    let satir = ui.horizontal(|ui| {
                        let b = ui.selectable_label(false, ad);
                        let b = if kisayol.is_empty() {
                            b
                        } else {
                            b.on_hover_text(&kisayol)
                        };
                        if !kisayol.is_empty() {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(zengin_metin(kisayol, 11.5, Agirlik::Normal, palet.soluk));
                            });
                        }
                        b
                    });
                    if satir.inner.clicked() || enter {
                        secim = Some(e);
                    }
                }
            });
        });

    secim
}

pub(crate) enum YerImiSecimi {
    DizinSec,
    Ac(std::path::PathBuf),
    Kaldir(std::path::PathBuf),
}

pub(crate) fn dizin_yer_imleri_ciz(
    ctx: &Context,
    acik: &mut bool,
    dizinler: &[std::path::PathBuf],
    mesaj: Option<&str>,
) -> Option<YerImiSecimi> {
    let mut secim = None;
    Window::new("Dizin Yer İmleri")
        .collapsible(false)
        .default_width(460.0)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .rol(Rol::Pencere)
        .show(ctx, |ui| {
            if pencere_basligi(
                ui,
                kilim_tema::Boncuk::Kehribar,
                "yer-imleri-kapat",
                "Yer imlerini kapat (Esc)",
            ) {
                *acik = false;
                return;
            }
            ui.label("Bir dizin seçtiğinde varsayılan kabuk yeni sekmede açılır.");
            if ui
                .button("Klasör Seç ve Kaydet…")
                .on_hover_text("Tab ile odaklan, Enter ile seç")
                .clicked()
            {
                secim = Some(YerImiSecimi::DizinSec);
            }
            if let Some(mesaj) = mesaj {
                ui.label(mesaj);
            }
            if dizinler.is_empty() {
                ui.label("Henüz kayıtlı dizin yok.");
            }
            ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                for dizin in dizinler {
                    ui.horizontal(|ui| {
                        let ad = dizin
                            .file_name()
                            .unwrap_or(dizin.as_os_str())
                            .to_string_lossy();
                        let yol = dizin.display().to_string();
                        if ui
                            .button(format!("{ad} — {yol}"))
                            .on_hover_text("Yeni sekmede aç — Tab, ardından Enter")
                            .clicked()
                        {
                            secim = Some(YerImiSecimi::Ac(dizin.clone()));
                        }
                        if ui
                            .small_button("Kaldır")
                            .on_hover_text(format!("Yer imini kaldır: {yol} — Tab, ardından Enter"))
                            .clicked()
                        {
                            secim = Some(YerImiSecimi::Kaldir(dizin.clone()));
                        }
                    });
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
                "Ayarları kapat (Esc)",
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
                    if ui.fonts(|f| f.families().contains(&ucbirim_tuval::morpheus_ailesi())) {
                        degisti |= kilim_tema::kutu(ui, &mut ayar.morpheus_basliklar, "Sekme başlıklarında Morpheus Türkçe")
                            .on_hover_text("Yalnız sekme başlıklarını değiştirir; terminal ızgarası aynı kalır.")
                            .changed();
                    } else {
                        ui.label("Morpheus Türkçe (yerel): fontlar/MORPHEUS-TR.ttf dosyasını ekleyip yeniden başlatın.")
                            .on_hover_text("Klasör, ucbirim.toml dosyasının yanındadır. Font uygulamayla dağıtılmaz.");
                    }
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

                if degisti {
                    *durum_mesaji = None;
                }
                ui.horizontal(|ui| {
                    let (alan, dugme) =
                        ui.allocate_exact_size(vec2(168.0, 30.0), egui::Sense::click());
                    dugme.widget_info(|| {
                        WidgetInfo::labeled(Role::Button, ui.is_enabled(), "Ayarları Kaydet")
                    });
                    let dugme = dugme.on_hover_text("Ayarları Kaydet (Ctrl+S)");
                    let basili = dugme.is_pointer_button_down_on();
                    let gorsel = ui.style().interact(&dugme);
                    let taban = alan.shrink(1.0);
                    ui.painter().rect_filled(taban, 4.0, palet.murekkep);
                    let yuz = taban
                        .with_max_y(taban.max.y - 3.0)
                        .translate(vec2(0.0, if basili { 3.0 } else { 0.0 }));
                    ui.painter().rect_filled(yuz, 4.0, gorsel.bg_fill);
                    let iplik = egui::Stroke::new(1.2, gorsel.text_color());
                    let o = yuz.left_center() + vec2(15.0, 0.0);
                    // Ağ iğnesinin iki ucu ve ortadaki iplik dili.
                    ui.painter().add(egui::Shape::closed_line(
                        vec![
                            o + vec2(-8.0, 0.0),
                            o + vec2(-4.0, -3.0),
                            o + vec2(5.0, -3.0),
                            o + vec2(8.0, 0.0),
                            o + vec2(5.0, 3.0),
                            o + vec2(-4.0, 3.0),
                        ],
                        iplik,
                    ));
                    ui.painter()
                        .line_segment([o + vec2(-5.0, 0.0), o + vec2(4.0, 0.0)], iplik);
                    ui.painter().text(
                        yuz.center() + vec2(8.0, 0.0),
                        egui::Align2::CENTER_CENTER,
                        "Ayarları Kaydet",
                        egui::FontId::proportional(14.0),
                        gorsel.text_color(),
                    );
                    let klavye = ui
                        .input_mut(|i| i.count_and_consume_key(egui::Modifiers::CTRL, Key::S) > 0);
                    if dugme.clicked() || klavye {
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
                "Hakkında penceresini kapat (Esc)",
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
                if ui
                    .add(dugme(ui, Rol::DugmeIkincil, "İptal"))
                    .on_hover_text("İptal (Esc)")
                    .clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    sonuc = Some(None);
                }
                if ui
                    .add(dugme(ui, Rol::DugmeBirincil, "Uygula"))
                    .on_hover_text("Uygula (Enter)")
                    .clicked()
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
