//! Piksel-hizalı (`%125` DPI net) uçbirim tuval çizicisi, fare seçimi, sürükle-bırak ve OSC 7 yol çubuğu.

use crate::bolme::{BolmeDugumu, BolmeYonu};
use crate::girdi::{TekerlekBiriktirici, TekerlekHedefi, tekerlek_hedefi};
use crate::kutu_glifi::kutu_glifi_ciz;
use crate::renk::UcbirimRenkleri;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Margin, Painter, Pos2,
    Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use kilim_pencere::{TasarimPaleti, piksele_yuvarla};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use ucbirim_ayar::{ArayuzDili, Ayarlar, Eylem, KisayolAyarlari};
use ucbirim_cekirdek::alacritty_terminal::grid::Scroll;
use ucbirim_cekirdek::alacritty_terminal::index::{Point, Side};
use ucbirim_cekirdek::alacritty_terminal::selection::SelectionType;
use ucbirim_cekirdek::alacritty_terminal::term::cell::Flags;
use ucbirim_cekirdek::alacritty_terminal::term::search::Match;
use ucbirim_cekirdek::alacritty_terminal::term::{TermMode, point_to_viewport};
use ucbirim_cekirdek::alacritty_terminal::vte::ansi::CursorShape;
use ucbirim_cekirdek::{BolmeOturumu, gorunum_noktasi, pencere_boyutu, yolu_alintila};

/// Sağ tık bağlam menüsünden veya yol çubuğundan gelen uygulama eylemi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TuvalEylemi {
    Kopyala,
    Yapistir,
    TumunuSec,
    EkraniTemizle,
    YatayBol,
    DikeyBol,
    AyniDizindeYeniSekme(PathBuf),
    CalismaDizininiDegistir,
    GezgindeAc(PathBuf),
    YoluPanoyaAl(PathBuf),
    DizinYerImleriniAc,
    DiziniYerImineEkle(PathBuf),
    /// Fareyle seçim bitti (sürükleme bırakıldı, çift ya da üçlü tık).
    SecimBitti,
    /// Yol çubuğundaki düğme: yazma satırını aç/kapat.
    YazmaSatiriDegistir,
}

/// İmleç yanıp sönme durumu (boşta yalnızca 530 ms'de bir uyanır; 60 FPS dönmez).
pub struct ImlecDurumu {
    son_degisim: Instant,
    gorunur: bool,
}

impl Default for ImlecDurumu {
    fn default() -> Self {
        Self {
            son_degisim: Instant::now(),
            gorunur: true,
        }
    }
}

impl ImlecDurumu {
    pub fn sifirla(&mut self) {
        self.son_degisim = Instant::now();
        self.gorunur = true;
    }

    pub fn guncelle_ve_goster(
        &mut self,
        ctx: &egui::Context,
        yanip_sonsun: bool,
        odakli: bool,
    ) -> bool {
        if !yanip_sonsun || !odakli {
            self.gorunur = true;
            return true;
        }
        const ARALIK: Duration = Duration::from_millis(530);
        let gecen = self.son_degisim.elapsed();
        if gecen >= ARALIK {
            self.gorunur = !self.gorunur;
            self.son_degisim = Instant::now();
            ctx.request_repaint_after(ARALIK);
        } else {
            ctx.request_repaint_after(ARALIK - gecen);
        }
        self.gorunur
    }
}

/// Bölme ağacını özyinelemeli olarak çizer ve ayırıcı çizgileri sürüklemeye açar.
#[allow(
    clippy::too_many_arguments,
    reason = "egui çizicisi; uygulama durumunun ayrı parçaları ayrı ödünç alınıyor"
)]
pub fn bolme_agacini_ciz(
    ui: &mut Ui,
    dugum: &mut BolmeDugumu,
    odakli_id: &mut u64,
    ayar: &Ayarlar,
    palet: &TasarimPaleti,
    imlec: &mut ImlecDurumu,
    arama_eslesmeleri: &[Match],
    etkin_eslesme: Option<usize>,
    tekerlek_kapali: bool,
    eylem_cikti: &mut Option<TuvalEylemi>,
) {
    let toplam = ui.available_rect_before_wrap();
    let tekerlek = tekerlek_girdisini_al(ui.ctx(), tekerlek_kapali);
    agac_ic(
        ui,
        dugum,
        toplam,
        odakli_id,
        ayar,
        palet,
        imlec,
        arama_eslesmeleri,
        etkin_eslesme,
        &tekerlek,
        eylem_cikti,
    );
}

#[allow(
    clippy::too_many_arguments,
    reason = "egui çizicisi; uygulama durumunun ayrı parçaları ayrı ödünç alınıyor"
)]
fn agac_ic(
    ui: &mut Ui,
    dugum: &mut BolmeDugumu,
    alan: Rect,
    odakli_id: &mut u64,
    ayar: &Ayarlar,
    palet: &TasarimPaleti,
    imlec: &mut ImlecDurumu,
    arama_eslesmeleri: &[Match],
    etkin_eslesme: Option<usize>,
    tekerlek: &[KonumluTekerlek],
    eylem_cikti: &mut Option<TuvalEylemi>,
) {
    match dugum {
        BolmeDugumu::Yaprak { oturum, son_alan } => {
            *son_alan = alan;
            let odakli = oturum.id == *odakli_id;
            let mut alt_ui = ui.new_child(egui::UiBuilder::new().max_rect(alan));
            alt_ui.set_clip_rect(alan);
            let tiklandi = yaprak_ciz(
                &mut alt_ui,
                oturum,
                alan,
                odakli,
                ayar,
                palet,
                imlec,
                if odakli { arama_eslesmeleri } else { &[] },
                if odakli { etkin_eslesme } else { None },
                tekerlek,
                eylem_cikti,
            );
            if tiklandi {
                *odakli_id = oturum.id;
            }
        }
        BolmeDugumu::Bol {
            yon,
            oran,
            ilk,
            ikinci,
        } => {
            let ayirici_kalinlik = 4.0;
            let (ilk_alan, ayirici_alan, ikinci_alan) = match yon {
                BolmeYonu::Dikey => {
                    let bol_x = alan.left() + (alan.width() - ayirici_kalinlik) * *oran;
                    (
                        Rect::from_min_max(alan.min, pos2(bol_x, alan.bottom())),
                        Rect::from_min_max(
                            pos2(bol_x, alan.top()),
                            pos2(bol_x + ayirici_kalinlik, alan.bottom()),
                        ),
                        Rect::from_min_max(pos2(bol_x + ayirici_kalinlik, alan.top()), alan.max),
                    )
                }
                BolmeYonu::Yatay => {
                    let bol_y = alan.top() + (alan.height() - ayirici_kalinlik) * *oran;
                    (
                        Rect::from_min_max(alan.min, pos2(alan.right(), bol_y)),
                        Rect::from_min_max(
                            pos2(alan.left(), bol_y),
                            pos2(alan.right(), bol_y + ayirici_kalinlik),
                        ),
                        Rect::from_min_max(pos2(alan.left(), bol_y + ayirici_kalinlik), alan.max),
                    )
                }
            };

            let id = ui.make_persistent_id(("bolme-ayirici", ilk.ilk_id(), ikinci.ilk_id()));
            let ayirici_cevap = ui.interact(ayirici_alan, id, Sense::drag());
            if ayirici_cevap.dragged() {
                let delta = ayirici_cevap.drag_delta();
                match yon {
                    BolmeYonu::Dikey if alan.width() > 40.0 => {
                        *oran = (*oran + delta.x / alan.width()).clamp(0.15, 0.85);
                    }
                    BolmeYonu::Yatay if alan.height() > 40.0 => {
                        *oran = (*oran + delta.y / alan.height()).clamp(0.15, 0.85);
                    }
                    _ => {}
                }
            }
            let ayirici_renk = if ayirici_cevap.hovered() || ayirici_cevap.dragged() {
                palet.vurgu
            } else {
                palet.cizgi
            };
            let ayirici_cevap = ayirici_cevap.on_hover_cursor(match yon {
                BolmeYonu::Dikey => CursorIcon::ResizeHorizontal,
                BolmeYonu::Yatay => CursorIcon::ResizeVertical,
            });
            let _ = ayirici_cevap;
            ui.painter().rect_filled(ayirici_alan, 0.0, ayirici_renk);

            agac_ic(
                ui,
                ilk,
                ilk_alan,
                odakli_id,
                ayar,
                palet,
                imlec,
                arama_eslesmeleri,
                etkin_eslesme,
                tekerlek,
                eylem_cikti,
            );
            agac_ic(
                ui,
                ikinci,
                ikinci_alan,
                odakli_id,
                ayar,
                palet,
                imlec,
                arama_eslesmeleri,
                etkin_eslesme,
                tekerlek,
                eylem_cikti,
            );
        }
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "egui çizicisi; uygulama durumunun ayrı parçaları ayrı ödünç alınıyor"
)]
fn yaprak_ciz(
    ui: &mut Ui,
    oturum: &mut BolmeOturumu,
    alan: Rect,
    odakli: bool,
    ayar: &Ayarlar,
    palet: &TasarimPaleti,
    imlec: &mut ImlecDurumu,
    arama_eslesmeleri: &[Match],
    etkin_eslesme: Option<usize>,
    tekerlek: &[KonumluTekerlek],
    eylem_cikti: &mut Option<TuvalEylemi>,
) -> bool {
    oturum.uyanma_temizle();
    if let Some(pano) = oturum.bekleyen_pano_yazisi() {
        ui.ctx().copy_text(pano);
    }

    let renkler = UcbirimRenkleri::kilimden(palet, ayar);
    let ppp = ui.ctx().pixels_per_point();
    let yol_cubugu_h = if ayar.yol_cubugu_goster { 24.0 } else { 0.0 };

    let tuval_alani = Rect::from_min_max(
        alan.min,
        pos2(
            alan.right(),
            (alan.bottom() - yol_cubugu_h).max(alan.top() + 24.0),
        ),
    );
    let yol_alani = Rect::from_min_max(pos2(alan.left(), tuval_alani.bottom()), alan.max);

    let tuval_px = piksele_yuvarla(tuval_alani, ppp);
    ui.painter().rect_filled(tuval_px, 0.0, renkler.arka_plan);

    // Bölme odak sınırı (birden çok bölme varsa veya odak netliği için)
    let sinir_rengi = if oturum.zil_aktif_mi() {
        palet.uyari
    } else if odakli {
        palet.vurgu.gamma_multiply(0.45)
    } else {
        palet.cizgi.gamma_multiply(0.5)
    };
    ui.painter().rect_stroke(
        tuval_px,
        0.0,
        Stroke::new(1.0, sinir_rengi),
        StrokeKind::Inside,
    );

    // Hücre boyutlarını fiziksel piksele kilitle (%125 DPI bulanıklığını sıfırlar).
    let yazi_id = FontId::new(ayar.yazi_boyutu, FontFamily::Monospace);
    let ham_hucre_w = ui.fonts_mut(|f| f.glyph_width(&yazi_id, 'M')).max(5.0);
    let hucre_w = (ham_hucre_w * ppp).round().max(1.0) / ppp;
    let hucre_h = ((ayar.yazi_boyutu * ayar.satir_yuksekligi_carpani) * ppp)
        .round()
        .max(1.0)
        / ppp;

    let ic_pad = 6.0;
    let ic_alan = tuval_px.shrink(ic_pad);
    let sutun = (ic_alan.width() / hucre_w).floor().max(2.0) as usize;
    let satir = (ic_alan.height() / hucre_h).floor().max(1.0) as usize;

    oturum.yeniden_boyutla(pencere_boyutu(sutun, satir, hucre_w * ppp, hucre_h * ppp));

    let cevap = ui.allocate_rect(tuval_px, Sense::click_and_drag());
    let cevap = cevap.on_hover_cursor(CursorIcon::Text);

    let hucreyi_bul = |pos: Pos2| {
        let x = ((pos.x - ic_alan.left()).max(0.0) / hucre_w).floor() as usize;
        let y = ((pos.y - ic_alan.top()).max(0.0) / hucre_h).floor() as usize;
        (y.min(satir - 1), x.min(sutun - 1))
    };

    // Fare seçimi (tek tık sürükle, çift tık sözcük, üçlü tık satır)
    let nokta_coz = |pos: Pos2, offset: usize| -> (Point, Side) {
        let (row, col) = hucreyi_bul(pos);
        let hucre_x = pos.x - (ic_alan.left() + col as f32 * hucre_w);
        let taraf = if hucre_x < hucre_w * 0.5 {
            Side::Left
        } else {
            Side::Right
        };
        (gorunum_noktasi(offset, row, col), taraf)
    };

    let tiklandi = cevap.clicked() || cevap.secondary_clicked() || cevap.drag_started();
    let gorunum_offset = oturum.term.lock().grid().display_offset();

    if cevap.triple_clicked()
        && let Some(pos) = cevap.interact_pointer_pos()
    {
        let (pt, taraf) = nokta_coz(pos, gorunum_offset);
        oturum.secimi_baslat(SelectionType::Lines, pt, taraf);
        *eylem_cikti = Some(TuvalEylemi::SecimBitti);
    } else if cevap.double_clicked()
        && let Some(pos) = cevap.interact_pointer_pos()
    {
        let (pt, taraf) = nokta_coz(pos, gorunum_offset);
        oturum.secimi_baslat(SelectionType::Semantic, pt, taraf);
        *eylem_cikti = Some(TuvalEylemi::SecimBitti);
    } else if cevap.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = cevap.interact_pointer_pos()
    {
        // egui sürüklemeyi imleç `max_click_dist` (~6 nokta, aşağı yukarı bir hücre) kayınca
        // başlatır; seçim o anki konumdan değil, tuşa basılan yerden başlamalı.
        let baslangic = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
        let (pt, taraf) = nokta_coz(baslangic, gorunum_offset);
        oturum.secimi_baslat(SelectionType::Simple, pt, taraf);
        let (pt, taraf) = nokta_coz(pos, gorunum_offset);
        oturum.secimi_guncelle(pt, taraf);
    } else if cevap.dragged_by(egui::PointerButton::Primary)
        && let Some(pos) = ui.ctx().pointer_latest_pos()
    {
        let (pt, taraf) = nokta_coz(pos, gorunum_offset);
        oturum.secimi_guncelle(pt, taraf);
    } else if cevap.clicked_by(egui::PointerButton::Primary) {
        oturum.secimi_temizle();
    }

    if cevap.drag_stopped_by(egui::PointerButton::Primary) {
        // Bırakma, son fare hareketiyle aynı karede gelebilir; seçim bırakılan yere kadar uzasın.
        if let Some(pos) = cevap.interact_pointer_pos() {
            let (pt, taraf) = nokta_coz(pos, gorunum_offset);
            oturum.secimi_guncelle(pt, taraf);
        }
        *eylem_cikti = Some(TuvalEylemi::SecimBitti);
    }

    // Sağ tık bağlam menüsü
    let cwd = oturum.calisma_dizini();
    cevap.context_menu(|ui| {
        if baglam_menusu_ciz(ui, oturum, &cwd, eylem_cikti, &ayar.kisayollar) {
            ui.close();
        }
    });

    tekerlegi_isle(&cevap, oturum, tekerlek, hucre_h, satir, hucreyi_bul);

    // Izgarayı çiz
    if ui.is_rect_visible(ic_alan) {
        let imlec_gorunur = imlec.guncelle_ve_goster(ui.ctx(), ayar.imlec_yanip_sonsun, odakli);
        izgarayi_ciz(
            ui.painter(),
            oturum,
            ic_alan,
            hucre_w,
            hucre_h,
            &yazi_id,
            &renkler,
            ppp,
            imlec_gorunur,
            odakli,
            arama_eslesmeleri,
            etkin_eslesme,
        );
    }

    // İnce OSC 7 çalışma dizini şeridi
    if ayar.yol_cubugu_goster && yol_alani.height() >= 18.0 {
        yol_cubugunu_ciz(
            ui,
            yol_alani,
            &cwd,
            palet,
            oturum,
            eylem_cikti,
            &ayar.kisayollar,
            ayar.yazma_satiri,
        );
    }

    tiklandi
}

struct KonumluTekerlek {
    konum: Pos2,
    birim: egui::MouseWheelUnit,
    delta: f32,
    faz: egui::TouchPhase,
    tuslar: egui::Modifiers,
}

fn tekerlek_girdisini_al(ctx: &egui::Context, kapali: bool) -> Vec<KonumluTekerlek> {
    if ctx.current_pass_index() != 0 {
        return Vec::new();
    }
    let id = egui::Id::unique(("tuval-onceki-isaretci", ctx.viewport_id()));
    let onceki = ctx.data(|d| d.get_temp::<Pos2>(id));
    let kapali = kapali || egui::Popup::is_any_open(ctx);
    let (son, tekerlek) = ctx.input(|i| {
        if !i.focused {
            return (None, Vec::new());
        }
        let son = i.pointer.hover_pos();
        if kapali {
            return (son, Vec::new());
        }
        (son, tekerlek_konumlarini_bul(&i.events, onceki))
    });
    ctx.data_mut(|d| {
        if let Some(son) = son {
            d.insert_temp(id, son);
        } else {
            d.remove::<Pos2>(id);
        }
    });
    tekerlek
}

// Yumuşatılmış delta sonraki karelerde de akar ve olayın konumunu taşımaz.
fn tekerlek_konumlarini_bul(
    olaylar: &[egui::Event],
    mut konum: Option<Pos2>,
) -> Vec<KonumluTekerlek> {
    let mut tekerlek = Vec::new();
    for olay in olaylar {
        match *olay {
            // Aynı karede sağ tıktan sonra gelen tekerlek, yeni açılan menüye ait olabilir.
            egui::Event::PointerButton {
                button: egui::PointerButton::Secondary,
                ..
            } => break,
            egui::Event::PointerMoved(pos) | egui::Event::PointerButton { pos, .. } => {
                konum = Some(pos)
            }
            egui::Event::PointerGone => konum = None,
            egui::Event::MouseWheel {
                unit,
                delta,
                phase,
                modifiers,
                ..
            } => {
                if let Some(konum) = konum {
                    tekerlek.push(KonumluTekerlek {
                        konum,
                        birim: unit,
                        delta: delta.y,
                        faz: phase,
                        tuslar: modifiers,
                    });
                }
            }
            _ => {}
        }
    }
    tekerlek
}

fn tekerlegi_isle(
    cevap: &egui::Response,
    oturum: &BolmeOturumu,
    olaylar: &[KonumluTekerlek],
    hucre_h: f32,
    satirlar: usize,
    hucreyi_bul: impl Fn(Pos2) -> (usize, usize),
) {
    let ctx = &cevap.ctx;
    if ctx.current_pass_index() != 0 {
        return;
    }
    let id = egui::Id::unique(("tekerlek-kesri", oturum.id));
    if !cevap.enabled() || egui::Popup::is_any_open(ctx) {
        ctx.data_mut(|d| d.remove::<TekerlekBiriktirici>(id));
        return;
    }
    let mut biriktirici = ctx
        .data(|d| d.get_temp::<TekerlekBiriktirici>(id))
        .unwrap_or_default();
    for &KonumluTekerlek {
        konum,
        birim,
        delta,
        faz,
        tuslar,
    } in olaylar
    {
        if !cevap.interact_rect.contains(konum) || ctx.layer_id_at(konum) != Some(cevap.layer_id) {
            biriktirici = TekerlekBiriktirici::default();
            continue;
        }
        if matches!(faz, egui::TouchPhase::Start | egui::TouchPhase::Cancel) {
            biriktirici = TekerlekBiriktirici::default();
        }
        if delta == 0.0 || faz == egui::TouchPhase::Cancel {
            continue;
        }
        let (kip, gecmiste) = {
            let term = oturum.term.lock();
            (*term.mode(), term.grid().display_offset() != 0)
        };
        let hedef = tekerlek_hedefi(kip, tuslar);
        if !matches!(hedef, TekerlekHedefi::Fare(_)) && (tuslar.ctrl || tuslar.command) {
            continue;
        }
        let adim = biriktirici.adimlar(hedef, tuslar, birim, delta, hucre_h, satirlar);
        if adim == 0 {
            continue;
        }
        match hedef {
            TekerlekHedefi::Gecmis => oturum.kaydir(Scroll::Delta(adim)),
            TekerlekHedefi::Fare(_) if gecmiste => {}
            _ => {
                let (satir, sutun) = hucreyi_bul(konum);
                oturum.yazi_gonder(hedef.vt_yap(adim, tuslar, satir, sutun));
            }
        }
    }
    let uzerinde = cevap.hovered();
    ctx.data_mut(|d| {
        if uzerinde {
            d.insert_temp(id, biriktirici);
        } else {
            d.remove::<TekerlekBiriktirici>(id);
        }
    });
}

/// Kilit altında kopyalanan, çizime hazır tek hücre.
struct CizimHucresi {
    sutun: usize,
    satir: usize,
    ch: char,
    fg: Color32,
    bg: Color32,
    bayrak: Flags,
}

#[allow(
    clippy::too_many_arguments,
    reason = "egui çizicisi; uygulama durumunun ayrı parçaları ayrı ödünç alınıyor"
)]
fn izgarayi_ciz(
    painter: &Painter,
    oturum: &BolmeOturumu,
    ic_alan: Rect,
    hucre_w: f32,
    hucre_h: f32,
    yazi_id: &FontId,
    renkler: &UcbirimRenkleri,
    ppp: f32,
    imlec_gorunur: bool,
    odakli: bool,
    arama_eslesmeleri: &[Match],
    etkin_eslesme: Option<usize>,
) {
    // Kilit yalnız hücreleri düz bir listeye kopyalarken tutulur. Glif çizimi (her hücre bir
    // `painter.text`) kilit dışında yapılır; böylece ağır çıktı sırasında PTY ayrıştırıcısı ile
    // arayüz birbirini beklemez.
    let (hucreler, display_offset, imlec_noktasi, imlec_sekli) = {
        use ucbirim_cekirdek::alacritty_terminal::grid::Dimensions as _;
        let term = oturum.term.lock();
        let icerik = term.renderable_content();
        let display_offset = icerik.display_offset;
        let imlec_noktasi = icerik.cursor.point;
        let imlec_sekli = icerik.cursor.shape;
        let mut hucreler = Vec::with_capacity(term.columns() * term.screen_lines());
        for hucre in icerik.display_iter {
            let bayrak = hucre.cell.flags;
            if bayrak.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            let Some(vp) = point_to_viewport(display_offset, hucre.point) else {
                continue;
            };

            let mut fg = renkler.renk_coz(hucre.cell.fg, icerik.colors);
            let mut bg = renkler.renk_coz(hucre.cell.bg, icerik.colors);
            if bayrak.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
                // Ters videoda zemin yazı rengi olur; saydam zemin yazıyı da görünmez yapmasın.
                if fg == renkler.arka_plan {
                    fg = renkler.ters_yazi(bg);
                }
            }
            if bayrak.contains(Flags::DIM) {
                fg = fg.gamma_multiply(0.66);
            }

            // Seçim veya arama vurgusu
            let secili_mi = icerik
                .selection
                .as_ref()
                .is_some_and(|s| s.contains_cell(&hucre, imlec_noktasi, imlec_sekli));
            if secili_mi {
                bg = renkler.secim_arka;
            } else if let Some(idx) = arama_eslesmeleri
                .iter()
                .position(|m| m.contains(&hucre.point))
            {
                bg = if etkin_eslesme == Some(idx) {
                    renkler.imlec.gamma_multiply(0.65)
                } else {
                    renkler.arama_eslesmesi
                };
            }

            hucreler.push(CizimHucresi {
                sutun: vp.column.0,
                satir: vp.line,
                ch: if bayrak.contains(Flags::HIDDEN) {
                    ' '
                } else {
                    hucre.cell.c
                },
                fg,
                bg,
                bayrak,
            });
        }
        (hucreler, display_offset, imlec_noktasi, imlec_sekli)
    };

    for h in &hucreler {
        let mut cell_w = hucre_w;
        if h.bayrak.contains(Flags::WIDE_CHAR) {
            cell_w *= 2.0;
        }
        let x = ic_alan.left() + h.sutun as f32 * hucre_w;
        let y = ic_alan.top() + h.satir as f32 * hucre_h;
        let r = piksele_yuvarla(Rect::from_min_size(pos2(x, y), vec2(cell_w, hucre_h)), ppp);
        let fg = h.fg;

        if h.bg != renkler.arka_plan {
            painter.rect_filled(r, 0.0, h.bg);
        }

        // Karakter veya piksel-hizalı kutu glifi
        let ch = h.ch;
        if ch != ' ' && ch != '\0' && !kutu_glifi_ciz(painter, r, ch, fg, ppp) {
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            painter.text(
                pos2(r.left(), r.center().y),
                Align2::LEFT_CENTER,
                s,
                yazi_id.clone(),
                fg,
            );
        }

        if h.bayrak
            .intersects(Flags::UNDERLINE | Flags::DOUBLE_UNDERLINE | Flags::UNDERCURL)
        {
            let uy = r.bottom() - 1.5;
            painter.line_segment(
                [pos2(r.left(), uy), pos2(r.right(), uy)],
                Stroke::new(1.0, fg),
            );
        }
        if h.bayrak.contains(Flags::STRIKEOUT) {
            let sy = r.center().y;
            painter.line_segment(
                [pos2(r.left(), sy), pos2(r.right(), sy)],
                Stroke::new(1.0, fg),
            );
        }
    }

    // İmleç çizimi
    if imlec_gorunur
        && imlec_sekli != CursorShape::Hidden
        && let Some(vp) = point_to_viewport(display_offset, imlec_noktasi)
    {
        let x = ic_alan.left() + vp.column.0 as f32 * hucre_w;
        let y = ic_alan.top() + vp.line as f32 * hucre_h;
        let cr = piksele_yuvarla(Rect::from_min_size(pos2(x, y), vec2(hucre_w, hucre_h)), ppp);
        let imlec_renk = renkler.imlec;
        if !odakli || imlec_sekli == CursorShape::HollowBlock {
            painter.rect_stroke(cr, 0.0, Stroke::new(1.2, imlec_renk), StrokeKind::Inside);
        } else {
            match imlec_sekli {
                CursorShape::Block => {
                    painter.rect_filled(cr, 0.0, imlec_renk.gamma_multiply(0.55));
                    painter.rect_stroke(cr, 0.0, Stroke::new(1.0, imlec_renk), StrokeKind::Inside);
                }
                CursorShape::Beam => {
                    let w = (2.0 * ppp).round().max(1.0) / ppp;
                    painter.rect_filled(
                        Rect::from_min_size(cr.min, vec2(w, cr.height())),
                        0.0,
                        imlec_renk,
                    );
                }
                CursorShape::Underline => {
                    let h = (2.0 * ppp).round().max(1.0) / ppp;
                    painter.rect_filled(
                        Rect::from_min_max(pos2(cr.left(), cr.bottom() - h), cr.max),
                        0.0,
                        imlec_renk,
                    );
                }
                _ => {}
            }
        }
    }

    // Kaydırma göstergesi
    if display_offset > 0 {
        let rozet = format!("↑ {display_offset}");
        let r = Rect::from_min_size(
            pos2(ic_alan.right() - 68.0, ic_alan.top() + 4.0),
            vec2(62.0, 20.0),
        );
        painter.rect_filled(r, CornerRadius::same(4), renkler.imlec.gamma_multiply(0.85));
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            rozet,
            FontId::proportional(11.0),
            Color32::WHITE,
        );
    }

    let _ = TermMode::NONE;
}

fn baglam_menusu_ciz(
    ui: &mut Ui,
    oturum: &BolmeOturumu,
    cwd: &std::path::Path,
    eylem_cikti: &mut Option<TuvalEylemi>,
    kisayollar: &KisayolAyarlari,
) -> bool {
    let secim_var = oturum.secili_metin().is_some_and(|s| !s.is_empty());
    let mut tiklandi = false;
    let dil = ArayuzDili::baglamdan(ui.ctx());

    if ui
        .add_enabled(
            secim_var,
            egui::Button::new(format!("{}\tCtrl+Shift+C", dil.metin("Kopyala", "Copy"))),
        )
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::Kopyala);
        tiklandi = true;
    }
    if ui
        .button(format!("{}\tCtrl+Shift+V", dil.metin("Yapıştır", "Paste")))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::Yapistir);
        tiklandi = true;
    }
    if ui
        .button(kisayollar.ipucu(dil.metin("Tümünü Seç", "Select All"), Eylem::TumunuSec))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::TumunuSec);
        tiklandi = true;
    }
    if ui
        .button(kisayollar.ipucu(
            dil.metin("Ekranı Temizle", "Clear Screen"),
            Eylem::EkraniTemizle,
        ))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::EkraniTemizle);
        tiklandi = true;
    }
    ui.separator();
    if ui
        .button(format!(
            "{}\tAlt+Shift+-",
            dil.metin("Yatay Böl", "Split Horizontally")
        ))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::YatayBol);
        tiklandi = true;
    }
    if ui
        .button(format!(
            "{}\tAlt+Shift++",
            dil.metin("Dikey Böl", "Split Vertically")
        ))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::DikeyBol);
        tiklandi = true;
    }
    if ui
        .button(kisayollar.ipucu(
            dil.metin(
                "Aynı Dizinde Yeni Sekme Aç",
                "Open New Tab in Same Directory",
            ),
            Eylem::YeniSekme,
        ))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::AyniDizindeYeniSekme(cwd.to_path_buf()));
        tiklandi = true;
    }
    ui.separator();
    if ui
        .button(kisayollar.ipucu(
            dil.metin("Çalışma Dizinini Değiştir…", "Change Working Directory…"),
            Eylem::DizinDegistir,
        ))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::CalismaDizininiDegistir);
        tiklandi = true;
    }
    if ui
        .button(kisayollar.ipucu(
            dil.metin(
                "Geçerli Dizini Windows Gezgini’nde Aç",
                "Open Current Directory in File Explorer",
            ),
            Eylem::GezgindeAc,
        ))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::GezgindeAc(cwd.to_path_buf()));
        tiklandi = true;
    }
    if ui
        .button(kisayollar.ipucu(
            dil.metin(
                "Geçerli Dizin Yolunu Panoya Al",
                "Copy Current Directory Path",
            ),
            Eylem::DizinYoluKopyala,
        ))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::YoluPanoyaAl(cwd.to_path_buf()));
        tiklandi = true;
    }

    tiklandi
}

/// Metnin `genislik` içine sığan son parçası; kısaldıysa başına `…` konur. En az dört harf
/// sığmıyorsa `None`.
fn sonunu_sigdir(metin: &str, genislik: f32, olc: impl Fn(&str) -> f32) -> Option<String> {
    if olc(metin) <= genislik {
        return Some(metin.to_owned());
    }
    let baslar: Vec<usize> = metin.char_indices().map(|(i, _)| i).collect();
    let aday = |atlanan: usize| format!("…{}", &metin[baslar[atlanan]..]);
    // Atlanan harf arttıkça genişlik azalır: sığan ilk yer ikiye bölerek bulunur.
    let (mut az, mut cok) = (1, baslar.len());
    while az < cok {
        let orta = (az + cok) / 2;
        if olc(&aday(orta)) <= genislik {
            cok = orta;
        } else {
            az = orta + 1;
        }
    }
    (az + 4 <= baslar.len()).then(|| aday(az))
}

#[allow(
    clippy::too_many_arguments,
    reason = "egui çizicisi; uygulama durumunun ayrı parçaları ayrı ödünç alınıyor"
)]
fn yol_cubugunu_ciz(
    ui: &mut Ui,
    alan: Rect,
    cwd: &std::path::Path,
    palet: &TasarimPaleti,
    oturum: &BolmeOturumu,
    eylem_cikti: &mut Option<TuvalEylemi>,
    kisayollar: &KisayolAyarlari,
    yazma_acik: bool,
) {
    let dil = ArayuzDili::baglamdan(ui.ctx());
    let mut alt = ui.new_child(egui::UiBuilder::new().max_rect(alan));
    Frame::NONE
        .fill(palet.zem)
        .stroke(Stroke::new(1.0, palet.cizgi))
        .inner_margin(Margin::symmetric(8, 2))
        .show(&mut alt, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui
                    .small_button(dil.metin("Yer İmleri", "Bookmarks"))
                    .on_hover_text(kisayollar.ipucu(
                        dil.metin(
                            "Kayıtlı dizinlerden oturum aç",
                            "Open a session from saved directories",
                        ),
                        Eylem::DizinYerImleri,
                    ))
                    .clicked()
                {
                    *eylem_cikti = Some(TuvalEylemi::DizinYerImleriniAc);
                }
                let kaydet = ui.small_button("★");
                kaydet.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        ui.is_enabled(),
                        dil.metin("Bu dizini kaydet", "Save this directory"),
                    )
                });
                if kaydet
                    .on_hover_text(kisayollar.ipucu(
                        dil.metin("Bu dizini kaydet", "Save this directory"),
                        Eylem::DiziniYerImineEkle,
                    ))
                    .clicked()
                {
                    *eylem_cikti = Some(TuvalEylemi::DiziniYerImineEkle(cwd.to_path_buf()));
                }
                if let Some(ust) = cwd.parent()
                    && ui
                        .small_button("↑")
                        .on_hover_text(kisayollar.ipucu(
                            dil.metin("Üst dizine geç", "Go to parent directory"),
                            Eylem::UstDizineGec,
                        ))
                        .clicked()
                {
                    let yol = yolu_alintila(ust, oturum.kabuk_turu());
                    oturum.yazi_gonder(format!("cd {yol}\r").into_bytes());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    let yazi = egui::TextStyle::Button.resolve(ui.style());
                    let dugme_eni = |metin: &str| {
                        ui.painter()
                            .layout_no_wrap(metin.to_owned(), yazi.clone(), palet.soluk)
                            .size()
                            .x
                            + 2.0 * ui.spacing().button_padding.x
                            + ui.spacing().item_spacing.x
                    };
                    let (ac, kopyala, yazma) = (
                        dil.metin("Aç", "Open"),
                        dil.metin("Kopyala", "Copy"),
                        dil.metin("Yazma Satırı", "Composer"),
                    );
                    // Üçü yan yana sığmıyorsa sağ tık menüsünde de bulunan ikisi çizilmez.
                    let hepsi_sigar = dugme_eni(ac) + dugme_eni(kopyala) + dugme_eni(yazma)
                        <= ui.available_width();
                    if hepsi_sigar
                        && ui
                            .small_button(ac)
                            .on_hover_text(kisayollar.ipucu(
                                dil.metin("Windows Gezgini'nde aç", "Open in File Explorer"),
                                Eylem::GezgindeAc,
                            ))
                            .clicked()
                    {
                        *eylem_cikti = Some(TuvalEylemi::GezgindeAc(cwd.to_path_buf()));
                    }
                    if hepsi_sigar
                        && ui
                            .small_button(kopyala)
                            .on_hover_text(kisayollar.ipucu(
                                dil.metin("Dizin yolunu kopyala", "Copy directory path"),
                                Eylem::DizinYoluKopyala,
                            ))
                            .clicked()
                    {
                        *eylem_cikti = Some(TuvalEylemi::YoluPanoyaAl(cwd.to_path_buf()));
                    }
                    if ui
                        .selectable_label(yazma_acik, yazma)
                        .on_hover_text(kisayollar.ipucu(
                            dil.metin(
                                "Alttaki çok satırlı yazma satırını aç ya da kapat",
                                "Show or hide the multi-line composer below",
                            ),
                            Eylem::YazmaSatiri,
                        ))
                        .clicked()
                    {
                        *eylem_cikti = Some(TuvalEylemi::YazmaSatiriDegistir);
                    }
                    // Düğmelerden artan yer yolundur; dar bölmede başından kısalır, hiç sığmazsa çizilmez.
                    let yazi = egui::FontId::proportional(11.5);
                    let Some(kisaltilmis) =
                        sonunu_sigdir(&cwd.to_string_lossy(), ui.available_width(), |metin| {
                            ui.painter()
                                .layout_no_wrap(metin.to_owned(), yazi.clone(), palet.soluk)
                                .size()
                                .x
                        })
                    else {
                        return;
                    };
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(&kisaltilmis)
                                        .size(11.5)
                                        .color(palet.soluk),
                                )
                                .frame(false),
                            )
                            .on_hover_text(kisayollar.ipucu(
                                &format!(
                                    "{} — {}",
                                    cwd.display(),
                                    dil.metin("Dizin yolunu kopyala", "Copy directory path")
                                ),
                                Eylem::DizinYoluKopyala,
                            ))
                            .clicked()
                        {
                            *eylem_cikti = Some(TuvalEylemi::YoluPanoyaAl(cwd.to_path_buf()));
                        }
                    });
                });
            });
        });
}

#[cfg(test)]
mod yol_sinamasi {
    use super::*;

    #[test]
    fn yol_sonundan_sigdirilir() {
        let olc = |m: &str| m.chars().count() as f32;
        let sigdir = |genislik| sonunu_sigdir("C:\\iş\\ığdır", genislik, olc);
        assert_eq!(sigdir(11.0).as_deref(), Some("C:\\iş\\ığdır"));
        assert_eq!(sigdir(6.0).as_deref(), Some("…ığdır"));
        assert_eq!(sigdir(5.0).as_deref(), Some("…ğdır"));
        assert_eq!(sigdir(4.0), None);
        assert_eq!(sigdir(-3.0), None);
        assert_eq!(sonunu_sigdir("", 0.0, olc).as_deref(), Some(""));
    }
}

#[cfg(test)]
mod tekerlek_sinamasi {
    use super::*;
    use egui::{Context, Event, Modifiers, MouseWheelSource, MouseWheelUnit, RawInput, TouchPhase};

    fn tekerlek() -> Event {
        Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, 1.0),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn sag_tiktan_sonraki_tekerlek_oturuma_gitmez() {
        let konum = pos2(40.0, 50.0);
        let sag_tik = Event::PointerButton {
            pos: konum,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(
            tekerlek_konumlarini_bul(&[tekerlek(), sag_tik, tekerlek()], Some(konum)).len(),
            1
        );
    }

    #[test]
    fn tekerlek_kare_sonundaki_bolmeye_kaymaz_ve_modaldayken_alinmaz() {
        let ctx = Context::default();
        let sol = pos2(40.0, 50.0);
        let sag = pos2(340.0, 50.0);
        ctx.run_ui(
            RawInput {
                events: vec![Event::PointerMoved(sol)],
                ..Default::default()
            },
            |ui| {
                assert!(tekerlek_girdisini_al(ui.ctx(), false).is_empty());
            },
        )
        .textures_delta
        .clear();
        ctx.run_ui(
            RawInput {
                events: vec![
                    tekerlek(),
                    Event::PointerMoved(sag),
                    tekerlek(),
                    Event::PointerGone,
                    tekerlek(),
                ],
                ..Default::default()
            },
            |ui| {
                let olaylar = tekerlek_girdisini_al(ui.ctx(), false);
                assert_eq!(
                    olaylar.iter().map(|olay| olay.konum).collect::<Vec<_>>(),
                    [sol, sag]
                );
            },
        )
        .textures_delta
        .clear();
        ctx.run_ui(
            RawInput {
                events: vec![Event::PointerMoved(sol), tekerlek()],
                ..Default::default()
            },
            |ui| {
                assert!(tekerlek_girdisini_al(ui.ctx(), true).is_empty());
            },
        )
        .textures_delta
        .clear();
    }
}
