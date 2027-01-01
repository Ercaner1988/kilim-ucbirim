//! Çok satırlı yapıştırma onay kutusu, Buyruk Paleti, Ayarlar, Geçmişte Arama,
//! Sekme Yeniden Adlandırma ve Hakkında pencereleri. Kullanıcıya dönük metinler
//! `ucbirim_ayar::ArayuzDili` ile Türkçe/İngilizce seçilir.

use egui::{
    Align, Context, Key, Layout, Response, RichText, Role, ScrollArea, TextEdit, WidgetInfo,
    Window, vec2,
};
use kilim_pencere::{Agirlik, TasarimPaleti, kart, zengin_metin};
use kilim_tema::{
    PencereDugmesi, Rol, RolVer, TemaTercihi, dugme, karsitlik_ayarla, pencere_dugmesi,
};
use ucbirim_ayar::{
    ArayuzDili, Ayarlar, DikteKipi, DikteModeli, Eylem, GpuArkaUcSecimi, KisayolAyarlari,
    SekmeKenarlikRengi, UygulamaSekmesi,
};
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
/// ayarlar → telkari, buyruk paleti → lapis, hakkında → sırma, arama → nazar,
/// tepsi ve gizli sekmeler → tesbih.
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
    let dil = ArayuzDili::baglamdan(ctx);
    let mut karar = None;
    Window::new(dil.metin("Yapıştırma Onayı", "Paste Confirmation"))
        .id(egui::Id::unique("yapistirma-onayi-penceresi"))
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
                let mesaj = match dil {
                    ArayuzDili::Tr => format!(
                        "Panodaki metin {} satır içeriyor ve birden fazla buyruk çalıştırabilir.",
                        analiz.satir_sayisi
                    ),
                    ArayuzDili::En => format!(
                        "The clipboard text contains {} lines and may run multiple commands.",
                        analiz.satir_sayisi
                    ),
                };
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
                    .add(dugme(ui, Rol::DugmeIkincil, dil.metin("İptal", "Cancel")))
                    .on_hover_text(dil.metin("İptal (Esc)", "Cancel (Esc)"))
                    .clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    karar = Some(YapistirmaKarari::Iptal);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(dugme(
                            ui,
                            Rol::DugmeBirincil,
                            dil.metin("Olduğu Gibi Yapıştır", "Paste as Is"),
                        ))
                        .on_hover_text(dil.metin(
                            "Olduğu Gibi Yapıştır (Ctrl+Enter)",
                            "Paste as Is (Ctrl+Enter)",
                        ))
                        .clicked()
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::Enter))
                    {
                        karar = Some(YapistirmaKarari::OlduguGibi(analiz.metin.clone()));
                    }
                    if ui
                        .add(dugme(
                            ui,
                            Rol::DugmeIkincil,
                            dil.metin("Tek Satır Olarak Yapıştır", "Paste as Single Line"),
                        ))
                        .on_hover_text(dil.metin(
                            "Tek Satır Olarak Yapıştır (Alt+T)",
                            "Paste as Single Line (Alt+T)",
                        ))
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
    let dil = ArayuzDili::baglamdan(ctx);
    let mut secim = None;

    Window::new(dil.metin("Buyruk Paleti", "Command Palette"))
        .id(egui::Id::unique("buyruk-paleti-penceresi"))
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
                dil.metin("Buyruk paletini kapat (Esc)", "Close command palette (Esc)"),
            ) {
                secim = Some(PaletSecimi::Kapat);
                return;
            }

            let r = ui.add(
                TextEdit::singleline(sorgu)
                    .hint_text(dil.metin("Buyruk veya kabuk ara…", "Search commands or shells…"))
                    .desired_width(f32::INFINITY),
            );
            r.request_focus();

            if ui.input(|i| i.key_pressed(Key::Escape)) {
                secim = Some(PaletSecimi::Kapat);
            }

            let aranan = sorgu.trim().to_ascii_lowercase();
            let satir = |ad: &str, e| (ad.to_owned(), kisayollar.etiket(e), PaletSecimi::Eylem(e));
            let mut adaylar = vec![
                satir(
                    dil.metin("Yeni Sekme (Varsayılan)", "New Tab (Default)"),
                    Eylem::YeniSekme,
                ),
                satir(
                    dil.metin("Sekmeyi veya Bölmeyi Kapat", "Close Tab or Split"),
                    Eylem::SekmeVeyaBolmeKapat,
                ),
                satir(
                    dil.metin(
                        "Dizin Seçerek Yeni Sekme Aç",
                        "Open New Tab by Choosing Directory",
                    ),
                    Eylem::DizinSecerekYeniSekme,
                ),
                satir(
                    dil.metin("Yatay Böl", "Split Horizontally"),
                    Eylem::YatayBol,
                ),
                satir(dil.metin("Dikey Böl", "Split Vertically"), Eylem::DikeyBol),
                satir(dil.metin("Akıllı Böl", "Smart Split"), Eylem::AkilliBol),
                satir(
                    dil.metin("Etkin Sekmeyi Yeniden Adlandır", "Rename Active Tab"),
                    Eylem::YenidenAdlandir,
                ),
                satir(
                    dil.metin("Etkin Sekmeyi Çoğalt", "Duplicate Active Tab"),
                    Eylem::SekmeCogalt,
                ),
                satir(
                    dil.metin("Etkin Sekmeyi Kapat", "Close Active Tab"),
                    Eylem::SekmeKapat,
                ),
                satir(
                    dil.metin("Sağdaki Sekmeleri Kapat", "Close Tabs to the Right"),
                    Eylem::SagdakileriKapat,
                ),
                satir(
                    dil.metin("Diğer Sekmeleri Kapat", "Close Other Tabs"),
                    Eylem::DigerleriniKapat,
                ),
                satir(
                    dil.metin("Sekmeyi Sola Taşı", "Move Tab Left"),
                    Eylem::SekmeyiSolaTasi,
                ),
                satir(
                    dil.metin("Sekmeyi Sağa Taşı", "Move Tab Right"),
                    Eylem::SekmeyiSagaTasi,
                ),
                satir(
                    dil.metin("Sekmeyi Yeni Pencereye Taşı", "Move Tab to New Window"),
                    Eylem::SekmeyiAyir,
                ),
                satir(
                    dil.metin("Önceki Sekme", "Previous Tab"),
                    Eylem::OncekiSekme,
                ),
                satir(dil.metin("Sonraki Sekme", "Next Tab"), Eylem::SonrakiSekme),
                satir(
                    dil.metin("Sonraki Bölme", "Next Split"),
                    Eylem::SonrakiBolme,
                ),
                satir(
                    dil.metin("Önceki Bölme", "Previous Split"),
                    Eylem::OncekiBolme,
                ),
                satir(dil.metin("Tümünü Seç", "Select All"), Eylem::TumunuSec),
                satir(
                    dil.metin("Ekranı Temizle", "Clear Screen"),
                    Eylem::EkraniTemizle,
                ),
                satir(
                    dil.metin("Çalışma Dizinini Değiştir", "Change Working Directory"),
                    Eylem::DizinDegistir,
                ),
                satir(
                    dil.metin("Üst Dizine Geç", "Go to Parent Directory"),
                    Eylem::UstDizineGec,
                ),
                satir(
                    dil.metin("Dizin Yolunu Kopyala", "Copy Directory Path"),
                    Eylem::DizinYoluKopyala,
                ),
                satir(
                    dil.metin("Dizin Yer İmleri", "Directory Bookmarks"),
                    Eylem::DizinYerImleri,
                ),
                satir(
                    dil.metin(
                        "Bu Dizini Yer İmlerine Kaydet",
                        "Save This Directory to Bookmarks",
                    ),
                    Eylem::DiziniYerImineEkle,
                ),
                satir(
                    dil.metin(
                        "Dizini Windows Gezgini’nde Aç",
                        "Open Directory in Windows Explorer",
                    ),
                    Eylem::GezgindeAc,
                ),
                satir(dil.metin("Yazma Satırı", "Composer"), Eylem::YazmaSatiri),
                satir(
                    dil.metin("Sesle Yaz: Başlat ya da Bitir", "Dictate: Start or Finish"),
                    Eylem::Dikte,
                ),
                satir(
                    dil.metin("Gizli Sekmeleri Göster", "Show Hidden Tabs"),
                    Eylem::GizliSekmeleriGoster,
                ),
                satir(dil.metin("Kopyala", "Copy"), Eylem::Kopyala),
                satir(dil.metin("Yapıştır", "Paste"), Eylem::Yapistir),
                satir(
                    dil.metin("Geçmişte Ara", "Search History"),
                    Eylem::GecmisteAra,
                ),
                satir(
                    dil.metin("Geçmişte Geriye Ara", "Search History Backward"),
                    Eylem::GecmisteGeriAra,
                ),
                satir(dil.metin("Ayarlar", "Settings"), Eylem::Ayarlar),
                satir(dil.metin("Hakkında", "About"), Eylem::Hakkinda),
                satir(
                    dil.metin("Yazıyı Büyüt", "Increase Font Size"),
                    Eylem::YaziBuyut,
                ),
                satir(
                    dil.metin("Yazıyı Küçült", "Decrease Font Size"),
                    Eylem::YaziKucult,
                ),
                satir(
                    dil.metin("Yazı Boyutunu Sıfırla", "Reset Font Size"),
                    Eylem::YaziSifirla,
                ),
            ];
            for (idx, p) in profiller.iter().enumerate() {
                adaylar.push((
                    format!("{}: {}", dil.metin("Yeni Kabuk", "New Shell"), p.ad),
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
    let dil = ArayuzDili::baglamdan(ctx);
    let mut secim = None;
    Window::new(dil.metin("Dizin Yer İmleri", "Directory Bookmarks"))
        .id(egui::Id::unique("dizin-yer-imleri-penceresi"))
        .collapsible(false)
        .default_width(460.0)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .rol(Rol::Pencere)
        .show(ctx, |ui| {
            if pencere_basligi(
                ui,
                kilim_tema::Boncuk::Kehribar,
                "yer-imleri-kapat",
                dil.metin("Yer imlerini kapat (Esc)", "Close bookmarks (Esc)"),
            ) {
                *acik = false;
                return;
            }
            ui.label(dil.metin(
                "Bir dizin seçtiğinde varsayılan kabuk yeni sekmede açılır.",
                "When you pick a directory, the default shell opens in a new tab.",
            ));
            if ui
                .button(dil.metin("Klasör Seç ve Kaydet…", "Choose Folder and Save…"))
                .on_hover_text(dil.metin(
                    "Tab ile odaklan, Enter ile seç",
                    "Focus with Tab, choose with Enter",
                ))
                .clicked()
            {
                secim = Some(YerImiSecimi::DizinSec);
            }
            if let Some(mesaj) = mesaj {
                ui.label(mesaj);
            }
            if dizinler.is_empty() {
                ui.label(dil.metin("Henüz kayıtlı dizin yok.", "No saved directories yet."));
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
                            .on_hover_text(dil.metin(
                                "Yeni sekmede aç — Tab, ardından Enter",
                                "Open in a new tab — Tab, then Enter",
                            ))
                            .clicked()
                        {
                            secim = Some(YerImiSecimi::Ac(dizin.clone()));
                        }
                        if ui
                            .small_button(dil.metin("Kaldır", "Remove"))
                            .on_hover_text(match dil {
                                ArayuzDili::Tr => {
                                    format!("Yer imini kaldır: {yol} — Tab, ardından Enter")
                                }
                                ArayuzDili::En => {
                                    format!("Remove bookmark: {yol} — Tab, then Enter")
                                }
                            })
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
    let dil = ayar.arayuz_dili;
    ayar.arayuz_dili.baglama_kur(ctx);
    let mut degisti = false;
    Window::new(dil.metin("Ayarlar", "Settings"))
        .id(egui::Id::unique("ayarlar-penceresi"))
        .collapsible(false)
        .resizable(true)
        .default_size(vec2(520.0, 520.0))
        .rol(Rol::Pencere)
        .show(ctx, |ui| {
            if pencere_basligi(
                ui,
                kilim_tema::Boncuk::Telkari,
                "ayarlar-kapat",
                dil.metin("Ayarları kapat (Esc)", "Close settings (Esc)"),
            ) {
                *acik = false;
                return;
            }

            ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;

                kart(ui, palet, |ui| {
                    kart_basligi(ui, dil.metin("Arayüz Dili", "Interface Language"), palet);
                    ui.horizontal(|ui| {
                        ui.label(dil.metin("Dil:", "Language:"));
                        let secili = match ayar.arayuz_dili {
                            ArayuzDili::Tr => "Türkçe",
                            ArayuzDili::En => "English",
                        };
                        egui::ComboBox::from_id_salt("arayuz-dili")
                            .selected_text(secili)
                            .show_ui(ui, |ui| {
                                let tr_secildi = ui
                                    .selectable_value(
                                        &mut ayar.arayuz_dili,
                                        ArayuzDili::Tr,
                                        "Türkçe",
                                    )
                                    .changed();
                                let en_secildi = ui
                                    .selectable_value(
                                        &mut ayar.arayuz_dili,
                                        ArayuzDili::En,
                                        "English",
                                    )
                                    .changed();
                                if tr_secildi || en_secildi {
                                    degisti = true;
                                    ayar.arayuz_dili.baglama_kur(ctx);
                                }
                            });
                    });
                });

                kart(ui, palet, |ui| {
                    kart_basligi(ui, dil.metin("Kilim Görünümü", "Kilim Appearance"), palet);
                    ui.horizontal(|ui| {
                        if kilim_tema::tema_secici(ui, tercih) {
                            tercih.kaydet("kilim-ucbirim");
                            degisti = true;
                        }
                        ui.add_space(12.0);
                        ui.label(dil.metin("Dış kenarlık:", "Outer border:"));
                        degisti |= ui
                            .add(
                                egui::Slider::new(&mut ayar.kenarlik_kalinligi, 0.0..=32.0)
                                    .suffix(" px"),
                            )
                            .changed();
                    });
                    ui.horizontal(|ui| {
                        ui.label(dil.metin("Sekme kenarlığı:", "Tab border:"));
                        let firuze = dil.metin("Firuze (turkuaz)", "Turquoise");
                        let akik = dil.metin("Akik (kırmızı)", "Agate (red)");
                        let secili = match ayar.sekme_kenarlik_rengi {
                            SekmeKenarlikRengi::Firuze => firuze,
                            SekmeKenarlikRengi::Akik => akik,
                        };
                        egui::ComboBox::from_id_salt("sekme-kenarlik-rengi")
                            .selected_text(secili)
                            .show_ui(ui, |ui| {
                                degisti |= ui
                                    .selectable_value(
                                        &mut ayar.sekme_kenarlik_rengi,
                                        SekmeKenarlikRengi::Firuze,
                                        firuze,
                                    )
                                    .changed();
                                degisti |= ui
                                    .selectable_value(
                                        &mut ayar.sekme_kenarlik_rengi,
                                        SekmeKenarlikRengi::Akik,
                                        akik,
                                    )
                                    .changed();
                            });
                    });
                });

                kart(ui, palet, |ui| {
                    kart_basligi(ui, dil.metin("Yazı Tipi ve Görünüm", "Font and Appearance"), palet);
                    ui.horizontal(|ui| {
                        ui.label(dil.metin("Yazı tipi:", "Font:"));
                        degisti |= ui.text_edit_singleline(&mut ayar.yazi_tipi).changed();
                    });
                    if ui.fonts(|f| f.families().contains(&ucbirim_tuval::morpheus_ailesi())) {
                        degisti |= kilim_tema::kutu(
                            ui,
                            &mut ayar.morpheus_basliklar,
                            dil.metin(
                                "Sekme başlıklarında Morpheus Türkçe",
                                "Morpheus Turkish in tab titles",
                            ),
                        )
                        .on_hover_text(dil.metin(
                            "Yalnız sekme başlıklarını değiştirir; terminal ızgarası aynı kalır.",
                            "Changes only tab titles; the terminal grid stays the same.",
                        ))
                        .changed();
                    } else {
                        ui.label(dil.metin(
                            "Morpheus Türkçe (yerel): fontlar/MORPHEUS-TR.ttf dosyasını ekleyip yeniden başlatın.",
                            "Morpheus Turkish (local): add fontlar/MORPHEUS-TR.ttf and restart.",
                        ))
                        .on_hover_text(dil.metin(
                            "Klasör, ucbirim.toml dosyasının yanındadır. Font uygulamayla dağıtılmaz.",
                            "The folder is next to ucbirim.toml. The font is not shipped with the app.",
                        ));
                    }
                    ui.horizontal(|ui| {
                        ui.label(dil.metin("Boyut:", "Size:"));
                        degisti |= ui
                            .add(egui::Slider::new(&mut ayar.yazi_boyutu, 9.0..=28.0).suffix(" pt"))
                            .changed();
                    });
                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.yol_cubugu_goster,
                        dil.metin(
                            "Alt çalışma dizini çubuğunu göster",
                            "Show bottom working-directory bar",
                        ),
                    )
                    .changed();
                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.imlec_yanip_sonsun,
                        dil.metin("İmleç yanıp sönsün", "Blink the cursor"),
                    )
                    .changed();
                    ui.horizontal(|ui| {
                        ui.label(dil.metin("Çizim arka ucu (wgpu):", "Rendering backend (wgpu):"));
                        let dx12 = dil.metin("DirectX 12 (Varsayılan)", "DirectX 12 (Default)");
                        let vulkan =
                            dil.metin("Vulkan Öncelikli (DX12 Yedek)", "Vulkan Preferred (DX12 Fallback)");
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
                            dil.metin("Yeniden başlatmada geçerlidir", "Takes effect on restart"),
                            11.0,
                            Agirlik::Normal,
                            palet.soluk,
                        ));
                    });
                });

                kart(ui, palet, |ui| {
                    kart_basligi(ui, dil.metin("Uçbirim Zemini", "Terminal Background"), palet);
                    ui.horizontal(|ui| {
                        ui.label(dil.metin("Zemin rengi:", "Background color:"));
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
                                .add(dugme(
                                    ui,
                                    Rol::DugmeIkincil,
                                    dil.metin("Tema varsayılanı", "Theme default"),
                                ))
                                .clicked()
                        {
                            ayar.terminal_zemin_rengi = None;
                            degisti = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(dil.metin("Opaklık:", "Opacity:"));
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
                        dil.metin(
                            "Düşük opaklık, arkadaki parşömen dokusunu daha görünür yapar.",
                            "Lower opacity makes the parchment texture behind more visible.",
                        ),
                        11.5,
                        Agirlik::Normal,
                        palet.soluk,
                    ));
                });

                kart(ui, palet, |ui| {
                    kart_basligi(
                        ui,
                        dil.metin("Kabuk, Dizin ve Güvenlik", "Shell, Directory and Security"),
                        palet,
                    );
                    ui.horizontal(|ui| {
                        ui.label(dil.metin("Varsayılan kabuk:", "Default shell:"));
                        let secili_ad = ayar
                            .varsayilan_kabuk
                            .as_deref()
                            .and_then(|id| profiller.iter().find(|p| p.id == id))
                            .map_or(
                                dil.metin("Otomatik (İlk algılanan)", "Automatic (first detected)"),
                                |p| p.ad.as_str(),
                            );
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
                        ui.label(dil.metin("Başlangıç dizini:", "Start directory:"));
                        let mut d_str = ayar.varsayilan_dizin.clone().unwrap_or_default();
                        if ui
                            .add(
                                TextEdit::singleline(&mut d_str)
                                    .hint_text(dil.metin("Varsayılan (Masaüstü)", "Default (Desktop)")),
                            )
                            .changed()
                        {
                            ayar.varsayilan_dizin = (!d_str.trim().is_empty()).then_some(d_str);
                            degisti = true;
                        }
                        if ui
                            .add(dugme(ui, Rol::DugmeIkincil, dil.metin("Seç…", "Choose…")))
                            .clicked()
                            && let Some(secilen) = rfd::FileDialog::new().pick_folder()
                        {
                            ayar.varsayilan_dizin = Some(secilen.to_string_lossy().into_owned());
                            degisti = true;
                        }
                    });

                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.cok_satirli_yapistirma_onayi,
                        dil.metin(
                            "Çok satırlı yapıştırmada onay sor",
                            "Ask before multi-line paste",
                        ),
                    )
                    .changed();
                });

                kart(ui, palet, |ui| {
                    kart_basligi(
                        ui,
                        dil.metin("Yazma, Pano ve Tepsi", "Composer, Clipboard and Tray"),
                        palet,
                    );
                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.yazma_satiri,
                        dil.metin(
                            "Altta çok satırlı yazma satırı (Ctrl+Enter gönderir)",
                            "Multi-line composer at the bottom (Ctrl+Enter sends)",
                        ),
                    )
                    .changed();
                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.secince_kopyala,
                        dil.metin(
                            "Seçilen metni kendiliğinden panoya al",
                            "Copy selected text automatically",
                        ),
                    )
                    .changed();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(dil.metin("Sesle yazma:", "Dictation:"));
                        let ad = |k| match k {
                            DikteKipi::Parcali => dil.metin(
                                "Uzun konuşmayı duraklamalarda çevir",
                                "Transcribe long speech at pauses",
                            ),
                            DikteKipi::Toplu => {
                                dil.metin("Bitince toplu çevir", "Transcribe all at the end")
                            }
                        };
                        egui::ComboBox::from_id_salt("dikte-kipi")
                            .width(260.0)
                            .selected_text(ad(ayar.dikte_kipi))
                            .show_ui(ui, |ui| {
                                for k in [DikteKipi::Parcali, DikteKipi::Toplu] {
                                    degisti |= ui
                                        .selectable_value(&mut ayar.dikte_kipi, k, ad(k))
                                        .changed();
                                }
                            });
                        let ad = |m| match m {
                            DikteModeli::Dogru => dil.metin("Doğru", "Accurate"),
                            DikteModeli::Hizli => dil.metin("Hızlı", "Fast"),
                        };
                        egui::ComboBox::from_id_salt("dikte-modeli")
                            .selected_text(ad(ayar.dikte_modeli))
                            .show_ui(ui, |ui| {
                                for m in [DikteModeli::Dogru, DikteModeli::Hizli] {
                                    degisti |= ui
                                        .selectable_value(&mut ayar.dikte_modeli, m, ad(m))
                                        .changed();
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        ui.label(dil.metin("Uygulamaların açtığı konsol:", "Consoles opened by apps:"));
                        let ad = |s| match s {
                            UygulamaSekmesi::OneGecir => dil.metin("Öne geçsin", "Bring to front"),
                            UygulamaSekmesi::ArkaPlanda => {
                                dil.metin("Arka planda sekme olsun", "Open as background tab")
                            }
                            UygulamaSekmesi::Gizli => dil.metin("Gizli açılsın", "Open hidden"),
                        };
                        egui::ComboBox::from_id_salt("uygulama-sekmesi")
                            .selected_text(ad(ayar.uygulama_sekmesi))
                            .show_ui(ui, |ui| {
                                for s in [
                                    UygulamaSekmesi::OneGecir,
                                    UygulamaSekmesi::ArkaPlanda,
                                    UygulamaSekmesi::Gizli,
                                ] {
                                    degisti |= ui
                                        .selectable_value(&mut ayar.uygulama_sekmesi, s, ad(s))
                                        .changed();
                                }
                            });
                    });
                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.sekmeleri_geri_ac,
                        dil.metin(
                            "Açılışta önceki sekmeleri ve Claude Code oturumlarını geri aç",
                            "Reopen previous tabs and Claude Code sessions at startup",
                        ),
                    )
                    .changed();
                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.is_bildirimi,
                        dil.metin(
                            "Uzun süren iş bitince haber ver",
                            "Notify when a long-running job finishes",
                        ),
                    )
                    .changed();
                    if cfg!(windows) {
                        degisti |= kilim_tema::kutu(
                            ui,
                            &mut ayar.tek_pencere,
                            dil.metin(
                                "Tek pencere: yeni açılışlar buraya sekme olsun (yeniden başlatınca)",
                                "Single window: new launches open a tab here (after restart)",
                            ),
                        )
                        .changed();
                        degisti |= kilim_tema::kutu(
                            ui,
                            &mut ayar.tepsi_simgesi,
                            dil.metin(
                                "Tepside tesbih boncuğu simgesi",
                                "Prayer-bead icon in the tray",
                            ),
                        )
                        .changed();
                        ui.add_enabled_ui(ayar.tepsi_simgesi, |ui| {
                            degisti |= kilim_tema::kutu(
                                ui,
                                &mut ayar.kapatinca_tepsiye,
                                dil.metin(
                                    "Pencere kapatılınca sekmeler tepside sürsün",
                                    "Keep tabs running in the tray when the window closes",
                                ),
                            )
                            .changed();
                        });
                    }
                });

                kart(ui, palet, |ui| {
                    kart_basligi(ui, dil.metin("Komut Köprüsü", "Command Bridge"), palet);
                    degisti |= kilim_tema::kutu(
                        ui,
                        &mut ayar.kopru_etkin,
                        dil.metin(
                            "Yerel komut köprüsünü aç (127.0.0.1)",
                            "Enable local command bridge (127.0.0.1)",
                        ),
                    )
                    .changed();
                    ui.label(zengin_metin(
                        dil.metin(
                            "Açıkken `kilim-kopru` istemcisi açık bölmelerde buyruk çalıştırıp \
                             çıktıyı okuyabilir. Köprü yalnız geri döngüde dinler ve her bağlantıda \
                             jeton ister; kapalıyken hiçbir bağlantı kabul edilmez.",
                            "When enabled, the `kilim-kopru` client can run commands in open panes \
                             and read the output. The bridge listens on loopback only and requires a \
                             token on every connection; when disabled, no connection is accepted.",
                        ),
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
                        WidgetInfo::labeled(
                            Role::Button,
                            ui.is_enabled(),
                            dil.metin("Ayarları Kaydet", "Save Settings"),
                        )
                    });
                    let dugme = dugme.on_hover_text(dil.metin(
                        "Ayarları Kaydet (Ctrl+S)",
                        "Save Settings (Ctrl+S)",
                    ));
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
                        dil.metin("Ayarları Kaydet", "Save Settings"),
                        egui::FontId::proportional(14.0),
                        gorsel.text_color(),
                    );
                    let klavye = ui
                        .input_mut(|i| i.count_and_consume_key(egui::Modifiers::CTRL, Key::S) > 0);
                    if dugme.clicked() || klavye {
                        *durum_mesaji = Some(match ayar.kaydet() {
                            Ok(()) => dil
                                .metin(
                                    "Ayarlar ucbirim.toml dosyasına kaydedildi.",
                                    "Settings saved to ucbirim.toml.",
                                )
                                .into(),
                            Err(e) => match dil {
                                ArayuzDili::Tr => format!("Kaydedilemedi: {e}"),
                                ArayuzDili::En => format!("Could not save: {e}"),
                            },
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
    let dil = ArayuzDili::baglamdan(ctx);
    Window::new(dil.metin("Hakkında — Kilim Uçbirim", "About — Kilim Terminal"))
        .id(egui::Id::unique("hakkinda-penceresi"))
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
                dil.metin(
                    "Hakkında penceresini kapat (Esc)",
                    "Close About window (Esc)",
                ),
            ) {
                *acik = false;
                return;
            }
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(zengin_metin(
                dil.metin("Kilim Uçbirim v0.1.0", "Kilim Terminal v0.1.0"),
                16.0,
                Agirlik::YariKalin,
                palet.murekkep,
            ));
            ui.label("alacritty_terminal + Windows ConPTY + egui/wgpu (DirectX 12) + kilim-tema");
            ui.separator();
            ui.label(zengin_metin(
                match dil {
                    ArayuzDili::Tr => format!("Çizim Bağdaştırıcısı: {gpu_ozet}"),
                    ArayuzDili::En => format!("Render Adapter: {gpu_ozet}"),
                },
                12.0,
                Agirlik::Normal,
                palet.soluk,
            ));
            ui.label(zengin_metin(
                dil.metin(
                    "Ortak pencere katmanı: kilim-pencere (Uçbirim · Nazar · İbnünnedim)",
                    "Shared window layer: kilim-pencere (Uçbirim · Nazar · İbnünnedim)",
                ),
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
    let dil = ArayuzDili::baglamdan(ctx);
    let mut sonuc = None;
    Window::new(dil.metin("Sekmeyi Yeniden Adlandır", "Rename Tab"))
        .id(egui::Id::unique("yeniden-adlandir-penceresi"))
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
                    .add(dugme(ui, Rol::DugmeIkincil, dil.metin("İptal", "Cancel")))
                    .on_hover_text(dil.metin("İptal (Esc)", "Cancel (Esc)"))
                    .clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    sonuc = Some(None);
                }
                if ui
                    .add(dugme(ui, Rol::DugmeBirincil, dil.metin("Uygula", "Apply")))
                    .on_hover_text(dil.metin("Uygula (Enter)", "Apply (Enter)"))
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
