//! Pencerenin altındaki çok satırlı yazma satırı. CLI'nın kendi girdi satırına ektir: gönderilen
//! metin oraya, imlecin bulunduğu yere (orada yazı varsa arkasına) işlenir.

use crate::dikte::{Dikte, Gorunum};
use egui::text::{CCursor, CCursorRange};
use egui::{
    Event, Frame, Key, Margin, Modifiers, Panel, Rect, RichText, ScrollArea, Stroke, TextEdit, Ui,
};
use kilim_pencere::TasarimPaleti;
use kilim_tema::{Rol, dugme};
use ucbirim_ayar::{Ayarlar, Eylem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum YazmaEylemi {
    /// Metni CLI'ya işle ve Enter ile gönder.
    Gonder,
    /// Metni CLI satırına işle, Enter gönderme.
    Ekle,
    /// Panodan yapıştırma iste (`Event::Paste` / `Event::PasteImage` sonraki karede gelir).
    PanoIste,
    /// Sesle yazmayı başlat ya da bitir.
    Dikte,
}

#[derive(Default)]
pub(crate) struct YazmaSatiri {
    pub(crate) taslak: String,
    /// Son çizimde klavye odağı burada mıydı?
    pub(crate) odakta: bool,
    odak_iste: bool,
    /// Eklenen metnin arkasından yazılsın diye sonraki çizimde imleç sona alınır.
    imlec_sona: bool,
    /// Son çizimdeki panel yüksekliği; bildirim bunun üstünde durur.
    pub(crate) yukseklik: f32,
    /// Son çizimdeki yeri; üstüne bırakılan dosya kutuya girer.
    pub(crate) alan: Option<Rect>,
    /// Kutu aynı karedeki metni alsın diye sonraki kareye bırakılan gönderme tuşu ve ardı.
    pub(crate) ertelenen: Vec<Event>,
    /// CLI'nın gösterdiği soluk öneri; taslak boşken ipucu olarak görünür.
    pub(crate) oneri: Option<String>,
    pub(crate) dikte: Dikte,
}

pub(crate) fn gonderme_tusu_mu(olay: &Event) -> bool {
    matches!(
        olay,
        Event::Key { key: Key::Enter, pressed: true, modifiers, .. }
            if modifiers.ctrl && !modifiers.alt
    )
}

/// Olay kutudaki metni değiştirebilir mi?
pub(crate) fn metin_girdisi_mi(olay: &Event) -> bool {
    matches!(
        olay,
        Event::Text(_)
            | Event::Paste(_)
            | Event::Cut
            | Event::Ime(_)
            | Event::Key { pressed: true, .. }
    )
}

impl YazmaSatiri {
    /// Her pencerenin kutusu ayrıdır: imleç yeri ve geri alma geçmişi karışmasın.
    fn kimlik(ctx: &egui::Context) -> egui::Id {
        egui::Id::unique(("ucbirim-yazma-satiri", ctx.viewport_id()))
    }

    /// Bırakılan dosyaların yollarını taslağın sonuna ekler ve kutuya odaklanır.
    pub(crate) fn sona_ekle(&mut self, yollar: &str) {
        if self.taslak.ends_with(|c: char| !c.is_whitespace()) {
            self.taslak.push(' ');
        }
        self.taslak.push_str(yollar);
        self.taslak.push(' ');
        self.imlec_sona = true;
        self.odaklan();
    }

    pub(crate) fn odaklan(&mut self) {
        self.odak_iste = true;
    }

    pub(crate) fn odagi_birak(&mut self, ctx: &egui::Context) {
        let kimlik = Self::kimlik(ctx);
        ctx.memory_mut(|m| m.surrender_focus(kimlik));
        self.odakta = false;
        self.odak_iste = false;
    }

    /// Odak buradayken gelen olayı işler. Metin kutusuna kalacak olay `Ok`, kutunun görmeyeceği
    /// olay `Err` döner.
    ///
    /// Pencere `clipboard_shortcuts: false` ile açılır (uçbirimde düz `Ctrl+C` kabuğundur); kutunun
    /// beklediği kes/kopyala olayları bu yüzden burada üretilir.
    pub(crate) fn olay(&mut self, olay: Event) -> Result<Event, Option<YazmaEylemi>> {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = &olay
        else {
            return Ok(olay);
        };
        let ctrl = modifiers.ctrl && !modifiers.alt;
        match key {
            Key::Enter if ctrl && modifiers.shift => Err(Some(YazmaEylemi::Ekle)),
            Key::Enter if ctrl => Err(Some(YazmaEylemi::Gonder)),
            Key::C if ctrl => Ok(Event::Copy),
            Key::X if ctrl => Ok(Event::Cut),
            Key::V if ctrl => Err(Some(YazmaEylemi::PanoIste)),
            // Esc'te egui odağı kendisi bırakır; tuş uçbirime de gidip çalışan işi kesmesin.
            // Sesle yazarken Esc önce kaydı atar, odak kutuda kalır.
            Key::Escape => {
                if self.dikte.vazgec() {
                    self.odaklan();
                }
                Err(None)
            }
            Key::Tab if *modifiers == Modifiers::NONE && self.taslak.is_empty() => {
                let Some(oneri) = self.oneri.take() else {
                    return Ok(olay);
                };
                self.taslak = oneri;
                Err(None)
            }
            _ => Ok(olay),
        }
    }

    pub(crate) fn ciz(
        &mut self,
        ui: &mut Ui,
        palet: &TasarimPaleti,
        ayar: &Ayarlar,
    ) -> Option<YazmaEylemi> {
        let dil = ayar.arayuz_dili;
        let mut eylem = None;
        let panel = Panel::bottom("ucbirim-yazma-paneli")
            .show_separator_line(false)
            .frame(
                Frame::NONE
                    .fill(palet.zem)
                    .stroke(Stroke::new(1.0, palet.cizgi))
                    .inner_margin(Margin::symmetric(8, 6)),
            )
            .show(ui, |ui| {
                let ipucu = match &self.oneri {
                    Some(oneri) => format!("{oneri}   ⇥ Tab"),
                    None => dil
                        .metin(
                            "Mesajınızı yazın… (Enter yeni satır, Ctrl+Enter gönderir)",
                            "Write your message… (Enter for a new line, Ctrl+Enter sends)",
                        )
                        .to_owned(),
                };
                ui.horizontal(|ui| {
                    let kutu_w = (ui.available_width() - 176.0).max(120.0);
                    ScrollArea::vertical()
                        .id_salt("ucbirim-yazma-kaydirma")
                        .max_width(kutu_w)
                        .max_height(180.0)
                        .show(ui, |ui| {
                            let yanit = ui.add(
                                TextEdit::multiline(&mut self.taslak)
                                    .id(Self::kimlik(ui.ctx()))
                                    .hint_text(RichText::new(ipucu).color(palet.soluk))
                                    .desired_width(kutu_w)
                                    .desired_rows(2)
                                    .lock_focus(true),
                            );
                            if std::mem::take(&mut self.imlec_sona) {
                                let son = CCursor::new(self.taslak.chars().count());
                                let mut durum =
                                    TextEdit::load_state(ui.ctx(), yanit.id).unwrap_or_default();
                                durum.cursor.set_char_range(Some(CCursorRange::one(son)));
                                durum.store(ui.ctx(), yanit.id);
                            }
                            if std::mem::take(&mut self.odak_iste) {
                                yanit.request_focus();
                            }
                            self.odakta = yanit.has_focus();
                        });
                    let (konus, acik) = match self.dikte.gorunum() {
                        Gorunum::Bos => (dil.metin("Konuş", "Dictate").to_owned(), true),
                        Gorunum::Dinliyor(sure) => {
                            let sn = sure.as_secs();
                            let bitir = dil.metin("Bitir", "Stop");
                            (format!("{bitir} {}:{:02}", sn / 60, sn % 60), true)
                        }
                        Gorunum::Yaziyor => (dil.metin("Yazıyor…", "Writing…").to_owned(), false),
                    };
                    let rol = match self.dikte.gorunum() {
                        Gorunum::Dinliyor(_) => Rol::DugmeBirincil,
                        _ => Rol::DugmeIkincil,
                    };
                    if ui
                        .add_enabled(acik, dugme(ui, rol, konus).min_size(egui::vec2(84.0, 0.0)))
                        .on_hover_text(ayar.kisayollar.ipucu(
                            dil.metin(
                                "Mikrofonla yaz: bas, konuş, yeniden bas. Esc vazgeçer",
                                "Dictate: press, speak, press again. Esc cancels",
                            ),
                            Eylem::Dikte,
                        ))
                        .clicked()
                    {
                        eylem = Some(YazmaEylemi::Dikte);
                    }
                    if ui
                        .add_enabled(
                            !self.taslak.trim().is_empty(),
                            dugme(ui, Rol::DugmeBirincil, dil.metin("Gönder", "Send")),
                        )
                        .on_hover_text(dil.metin(
                            "Ctrl+Enter gönderir; Ctrl+Shift+Enter göndermeden CLI satırına ekler",
                            "Ctrl+Enter sends; Ctrl+Shift+Enter only adds it to the CLI line",
                        ))
                        .clicked()
                    {
                        eylem = Some(YazmaEylemi::Gonder);
                    }
                });
            });
        self.yukseklik = panel.response.rect.height();
        self.alan = Some(panel.response.rect);
        eylem
    }
}

#[cfg(test)]
mod sinama {
    use super::*;

    fn bas(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn gonderme_tuslari_ayrilir_duz_enter_kutuda_kalir() {
        let mut y = YazmaSatiri::default();
        let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
        assert_eq!(
            y.olay(bas(Key::Enter, Modifiers::CTRL)),
            Err(Some(YazmaEylemi::Gonder))
        );
        assert_eq!(
            y.olay(bas(Key::Enter, ctrl_shift)),
            Err(Some(YazmaEylemi::Ekle))
        );
        let enter = bas(Key::Enter, Modifiers::NONE);
        assert_eq!(y.olay(enter.clone()), Ok(enter));
        assert_eq!(y.olay(bas(Key::C, Modifiers::CTRL)), Ok(Event::Copy));
        assert_eq!(y.olay(bas(Key::Escape, Modifiers::NONE)), Err(None));
    }

    #[test]
    fn eklenen_metnin_arkasindan_yazilir() {
        let ctx = egui::Context::default();
        let mut y = YazmaSatiri {
            taslak: "önce".into(),
            ..Default::default()
        };
        let kare = |y: &mut YazmaSatiri, events: Vec<Event>| {
            let girdi = egui::RawInput {
                events,
                ..Default::default()
            };
            ctx.run_ui(girdi, |ui| {
                let palet = TasarimPaleti::baglamdan(ui.ctx());
                y.ciz(ui, &palet, &Ayarlar::default());
            })
            .textures_delta
            .clear();
        };
        y.sona_ekle("söylenen söz.");
        kare(&mut y, vec![]);
        kare(&mut y, vec![Event::Text("X".into())]);
        assert_eq!(y.taslak, "önce söylenen söz. X");
    }

    #[test]
    fn tab_oneriyi_yalniz_bos_taslaga_alir() {
        let tab = bas(Key::Tab, Modifiers::NONE);
        let mut y = YazmaSatiri {
            oneri: Some("evet, birleştir".into()),
            ..Default::default()
        };
        assert_eq!(y.olay(tab.clone()), Err(None));
        assert_eq!(y.taslak, "evet, birleştir");

        y.oneri = Some("başka".into());
        assert_eq!(y.olay(tab.clone()), Ok(tab));
        assert_eq!(y.taslak, "evet, birleştir");
    }
}
