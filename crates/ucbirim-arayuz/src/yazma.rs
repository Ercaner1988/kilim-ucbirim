//! Pencerenin altındaki çok satırlı yazma satırı. CLI'nın kendi girdi satırına ektir: gönderilen
//! metin oraya, imlecin bulunduğu yere (orada yazı varsa arkasına) işlenir.

use crate::dikte::{Dikte, Gorunum, KIPLER, MODELLER, kip_adi, model_adi};
use egui::text::{CCursor, CCursorRange};
use egui::{
    Align2, Area, Event, Frame, Key, Margin, Modifiers, Panel, Popup, PopupCloseBehavior,
    RadioButton, Rect, Response, RichText, ScrollArea, Sense, SetOpenCommand, Stroke, TextEdit, Ui,
};
use kilim_pencere::TasarimPaleti;
use kilim_tema::{Rol, dugme};
use ucbirim_ayar::{Ayarlar, DikteKipi, DikteModeli, Eylem};

/// Konuş düğmesi bu kadar basılı tutulunca seçenekler açılır (saniye).
const BASILI_TUTMA: f64 = 1.5;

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
    /// Sesle yazma seçeneklerini değiştir.
    DikteAyari(DikteKipi, DikteModeli),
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
    /// Konuş düğmesine basıldığı an; seçenekler açıldıysa bırakılınca bir şey yapılmaz.
    konus_basili: Option<(f64, bool)>,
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
        self.sona_yaz(yollar);
        self.imlec_sona = true;
        self.odaklan();
    }

    /// Söz sürerken gelen bölüm: kullanıcı o sırada başka yerde yazıyor olabilir, odak ve metnin
    /// ortasındaki imleç yerinde kalır.
    pub(crate) fn akani_ekle(&mut self, ctx: &egui::Context, metin: &str) {
        let son = self.taslak.chars().count();
        let imlec = TextEdit::load_state(ctx, Self::kimlik(ctx))
            .and_then(|d| d.cursor.char_range())
            .map(|a| a.primary.index);
        self.imlec_sona |= imlec.is_none_or(|i| usize::from(i) >= son);
        self.sona_yaz(metin);
    }

    fn sona_yaz(&mut self, yollar: &str) {
        if self.taslak.ends_with(|c: char| !c.is_whitespace()) {
            self.taslak.push(' ');
        }
        self.taslak.push_str(yollar);
        self.taslak.push(' ');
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

    /// Kısa basış sesle yazmayı başlatır ya da bitirir, basılı tutmak seçenekleri açar.
    fn konus_dugmesi(&mut self, yanit: &Response, ayar: &Ayarlar) -> Option<YazmaEylemi> {
        let (simdi, sol) = yanit.ctx.input(|i| (i.time, i.pointer.primary_down()));
        let (mut ac, mut eylem) = (false, None);
        if sol && yanit.is_pointer_button_down_on() {
            let (bas, acildi) = self.konus_basili.get_or_insert((simdi, false));
            let kalan = BASILI_TUTMA - (simdi - *bas);
            if kalan > 0.0 {
                yanit
                    .ctx
                    .request_repaint_after(std::time::Duration::from_secs_f64(kalan));
            } else if !std::mem::replace(acildi, true) {
                ac = true;
            }
        } else if let Some((_, acildi)) = self.konus_basili.take()
            && !acildi
            && yanit.contains_pointer()
        {
            // egui uzunca basışı tık saymaz; süre dolmadan bırakan da başlatmak istemiştir.
            eylem = Some(YazmaEylemi::Dikte);
        }
        if yanit.clicked() {
            eylem = Some(YazmaEylemi::Dikte);
        }
        let dil = ayar.arayuz_dili;
        let (kip, model) = (ayar.dikte_kipi, ayar.dikte_modeli);
        Popup::from_response(yanit)
            .open_memory(ac.then_some(SetOpenCommand::Bool(true)))
            .close_behavior(PopupCloseBehavior::CloseOnClick)
            .show(|ui| {
                ui.set_min_width(250.0);
                for k in KIPLER {
                    if ui.radio(k == kip, kip_adi(k, dil)).clicked() {
                        eylem = Some(YazmaEylemi::DikteAyari(k, model));
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(dil.metin("Model:", "Model:"));
                    // Konuşurken yazmak yalnız hızlı modelle yetişir.
                    let canli = kip == DikteKipi::Konusurken;
                    for m in MODELLER {
                        let secili = m == if canli { DikteModeli::Hizli } else { model };
                        let dugme = RadioButton::new(secili, model_adi(m, dil));
                        if ui.add_enabled(!canli, dugme).clicked() {
                            eylem = Some(YazmaEylemi::DikteAyari(kip, m));
                        }
                    }
                });
            });
        eylem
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
                    let yanit = ui
                        .add_enabled(acik, dugme(ui, rol, konus).min_size(egui::vec2(84.0, 0.0))
// Yalnız tık dinlense egui basışı 0,8 saniyede bırakılmış sayar.
.sense(Sense::click_and_drag()))
                        .on_hover_text(ayar.kisayollar.ipucu(
                            dil.metin(
                                "Mikrofonla yaz: bas, konuş, yeniden bas. Esc vazgeçer. Seçenekler için basılı tut",
                                "Dictate: press, speak, press again. Esc cancels. Hold for options",
                            ),
                            Eylem::Dikte,
                        ));
                    if let Some(e) = self.konus_dugmesi(&yanit, ayar) {
                        eylem = Some(e);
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
        // Panelin içinde olsaydı her satırda uçbirim yeniden boyutlanırdı; üstüne biner.
        if let Some(on) = self.dikte.on_yazi() {
            let alan = panel.response.rect;
            Area::new(Self::kimlik(ui.ctx()).with("on-yazi"))
                .pivot(Align2::LEFT_BOTTOM)
                .fixed_pos(alan.left_top())
                .interactable(false)
                .show(ui.ctx(), |ui| {
                    Frame::NONE
                        .fill(palet.yuzey)
                        .stroke(Stroke::new(1.0, palet.cizgi))
                        .inner_margin(Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.set_width(alan.width() - 26.0);
                            ui.label(RichText::new(on).color(palet.soluk));
                        });
                });
        }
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

        // Söz sürerken: sondaki imleç metinle ilerler, ortadaki yerinde kalır.
        y.akani_ekle(&ctx, "iki.");
        kare(&mut y, vec![]);
        kare(&mut y, vec![Event::Text("Y".into())]);
        assert_eq!(y.taslak, "önce söylenen söz. X iki. Y");
        kare(&mut y, vec![bas(Key::Home, Modifiers::NONE)]);
        y.akani_ekle(&ctx, "üç.");
        kare(&mut y, vec![]);
        kare(&mut y, vec![Event::Text("Z".into())]);
        assert_eq!(y.taslak, "Zönce söylenen söz. X iki. Y üç. ");
        // Odak başka yerdeyse geri çekilmez.
        let kutu = YazmaSatiri::kimlik(&ctx);
        ctx.memory_mut(|m| m.surrender_focus(kutu));
        kare(&mut y, vec![]);
        y.akani_ekle(&ctx, "dört.");
        kare(&mut y, vec![]);
        assert!(!y.odakta);
    }

    #[test]
    fn konus_kisa_basista_baslar_basili_tutunca_secenek_acar() {
        let ctx = egui::Context::default();
        let mut y = YazmaSatiri::default();
        let ekran = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0));
        let kare = |y: &mut YazmaSatiri, t: f64, events: Vec<Event>| {
            let girdi = egui::RawInput {
                screen_rect: Some(ekran),
                time: Some(t),
                events,
                ..Default::default()
            };
            let mut eylem = None;
            ctx.run_ui(girdi, |ui| {
                let palet = TasarimPaleti::baglamdan(ui.ctx());
                eylem = eylem.or(y.ciz(ui, &palet, &Ayarlar::default()));
            })
            .textures_delta
            .clear();
            eylem
        };
        // Panelin yeri ikinci karede oturur.
        kare(&mut y, 0.0, vec![]);
        kare(&mut y, 0.1, vec![]);
        let alan = y.alan.unwrap();
        let fare = |yer, pressed| {
            vec![
                Event::PointerMoved(yer),
                Event::PointerButton {
                    pos: yer,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        let mut t = 1.0;
        let mut bas_birak = |y: &mut YazmaSatiri, yer, sure: f64| {
            t += 2.0;
            kare(y, t - 0.5, vec![Event::PointerMoved(yer)]);
            assert_eq!(kare(y, t, fare(yer, true)), None, "basınca değil bırakınca");
            kare(y, t + sure, fare(yer, false))
        };
        let yer = (0..alan.width() as usize / 10)
            .map(|i| egui::pos2(alan.right() - 10.0 * i as f32, alan.center().y))
            .find(|yer| bas_birak(&mut y, *yer, 0.1) == Some(YazmaEylemi::Dikte))
            .expect("Konuş düğmesi bulunamadı");
        let uzunca = bas_birak(&mut y, yer, 1.2);
        assert_eq!(uzunca, Some(YazmaEylemi::Dikte));
        assert!(!Popup::is_any_open(&ctx));
        let sag = |pressed| Event::PointerButton {
            pos: yer,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(kare(&mut y, 990.0, vec![sag(true)]), None);
        assert_eq!(kare(&mut y, 990.2, vec![sag(false)]), None, "sağ tuş");
        let fare = |pressed| fare(yer, pressed);
        let t = 1000.0;
        kare(&mut y, t + 6.0, fare(true));
        kare(&mut y, t + 7.4, vec![]);
        assert!(!Popup::is_any_open(&ctx), "süre dolmadı");
        kare(&mut y, t + 7.6, vec![]);
        assert!(Popup::is_any_open(&ctx));
        assert_eq!(kare(&mut y, t + 8.0, fare(false)), None, "kayıt başlamaz");
        kare(&mut y, t + 8.1, vec![]);
        assert!(Popup::is_any_open(&ctx), "bırakınca açık kalır");
    }

    #[test]
    fn on_yazi_satirin_boyunu_degistirmez() {
        let ctx = egui::Context::default();
        let boy = |dikte: Dikte| {
            let mut y = YazmaSatiri {
                dikte,
                ..Default::default()
            };
            for _ in 0..2 {
                ctx.run_ui(egui::RawInput::default(), |ui| {
                    let palet = TasarimPaleti::baglamdan(ui.ctx());
                    y.ciz(ui, &palet, &Ayarlar::default());
                })
                .textures_delta
                .clear();
            }
            y.yukseklik
        };
        let uzun = "söylenen söz akıyor ".repeat(60);
        assert_eq!(boy(Dikte::default()), boy(Dikte::on_yazili(&uzun)));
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
