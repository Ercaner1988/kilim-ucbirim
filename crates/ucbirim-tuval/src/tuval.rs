//! Piksel-hizalı (`%125` DPI net) uçbirim tuval çizicisi, fare seçimi, sürükle-bırak ve OSC 7 yol çubuğu.

use crate::bolme::{BolmeDugumu, BolmeYonu};
use crate::kutu_glifi::kutu_glifi_ciz;
use crate::renk::UcbirimRenkleri;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Margin, Painter, Pos2,
    Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use kilim_pencere::{TasarimPaleti, piksele_yuvarla};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use ucbirim_ayar::{Ayarlar, Eylem, KisayolAyarlari};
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
#[allow(clippy::too_many_arguments)]
pub fn bolme_agacini_ciz(
    ui: &mut Ui,
    dugum: &mut BolmeDugumu,
    odakli_id: &mut u64,
    ayar: &Ayarlar,
    palet: &TasarimPaleti,
    imlec: &mut ImlecDurumu,
    arama_eslesmeleri: &[Match],
    etkin_eslesme: Option<usize>,
    eylem_cikti: &mut Option<TuvalEylemi>,
) {
    let toplam = ui.available_rect_before_wrap();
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
        eylem_cikti,
    );
}

#[allow(clippy::too_many_arguments)]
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
                eylem_cikti,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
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

    // Sürükle-bırak dosyaları: etkin bölmeye bırakıldıysa güvenli tırnakla gönder.
    if tuval_px.contains(ui.ctx().pointer_latest_pos().unwrap_or(Pos2::ZERO)) || odakli {
        let birakilan = ui.ctx().input(|i| i.raw.dropped_files.clone());
        if !birakilan.is_empty() {
            let mut parcalar = Vec::new();
            for dosya in birakilan {
                let p = dosya.path();
                parcalar.push(yolu_alintila(p, oturum.kabuk_turu()));
            }
            if !parcalar.is_empty() {
                let metin = format!("{} ", parcalar.join(" "));
                oturum.yazi_gonder(metin.into_bytes());
            }
        }
    }

    // Fare tekerleği kaydırma
    if cevap.hovered() {
        let kayma = ui.ctx().input(|i| i.smooth_scroll_delta.y);
        if kayma.abs() >= 1.0 {
            let satir_delta = (kayma / hucre_h).round() as i32;
            if satir_delta != 0 {
                oturum.kaydir(Scroll::Delta(satir_delta));
            }
        }
    }

    // Fare seçimi (tek tık sürükle, çift tık sözcük, üçlü tık satır)
    let nokta_coz = |pos: Pos2, offset: usize| -> (Point, Side) {
        let x = ((pos.x - ic_alan.left()).max(0.0) / hucre_w).floor() as usize;
        let y = ((pos.y - ic_alan.top()).max(0.0) / hucre_h).floor() as usize;
        let col = x.min(sutun.saturating_sub(1));
        let row = y.min(satir.saturating_sub(1));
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
    } else if cevap.double_clicked()
        && let Some(pos) = cevap.interact_pointer_pos()
    {
        let (pt, taraf) = nokta_coz(pos, gorunum_offset);
        oturum.secimi_baslat(SelectionType::Semantic, pt, taraf);
    } else if cevap.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = cevap.interact_pointer_pos()
    {
        let (pt, taraf) = nokta_coz(pos, gorunum_offset);
        oturum.secimi_baslat(SelectionType::Simple, pt, taraf);
    } else if cevap.dragged_by(egui::PointerButton::Primary)
        && let Some(pos) = ui.ctx().pointer_latest_pos()
    {
        let (pt, taraf) = nokta_coz(pos, gorunum_offset);
        oturum.secimi_guncelle(pt, taraf);
    } else if cevap.clicked_by(egui::PointerButton::Primary) {
        oturum.secimi_temizle();
    }

    // Sağ tık bağlam menüsü
    let cwd = oturum.calisma_dizini();
    cevap.context_menu(|ui| {
        if baglam_menusu_ciz(ui, oturum, &cwd, eylem_cikti, &ayar.kisayollar) {
            ui.close();
        }
    });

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
        );
    }

    tiklandi
}

#[allow(clippy::too_many_arguments)]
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
    let term = oturum.term.lock();
    let icerik = term.renderable_content();
    let display_offset = icerik.display_offset;
    let imlec_noktasi = icerik.cursor.point;
    let imlec_sekli = icerik.cursor.shape;

    for hucre in icerik.display_iter {
        let nokta = hucre.point;
        let Some(vp) = point_to_viewport(display_offset, nokta) else {
            continue;
        };
        let mut cell_w = hucre_w;
        if hucre.cell.flags.contains(Flags::WIDE_CHAR) {
            cell_w *= 2.0;
        }
        if hucre.cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
            continue;
        }

        let x = ic_alan.left() + vp.column.0 as f32 * hucre_w;
        let y = ic_alan.top() + vp.line as f32 * hucre_h;
        let r = piksele_yuvarla(Rect::from_min_size(pos2(x, y), vec2(cell_w, hucre_h)), ppp);

        let mut fg = renkler.renk_coz(hucre.cell.fg, icerik.colors);
        let mut bg = renkler.renk_coz(hucre.cell.bg, icerik.colors);

        if hucre.cell.flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
            // Ters videoda zemin yazı rengi olur; saydam zemin yazıyı da saydamlaştırmasın.
            if fg == renkler.arka_plan {
                fg = renkler.arka_plan_opak;
            }
        }
        if hucre.cell.flags.contains(Flags::DIM) {
            fg = fg.gamma_multiply(0.66);
        }

        // Seçim veya arama vurgusu
        let secili_mi = icerik
            .selection
            .as_ref()
            .is_some_and(|s| s.contains_cell(&hucre, imlec_noktasi, imlec_sekli));
        let arama_idx = arama_eslesmeleri.iter().position(|m| m.contains(&nokta));

        if secili_mi {
            bg = renkler.secim_arka;
        } else if let Some(idx) = arama_idx {
            bg = if etkin_eslesme == Some(idx) {
                renkler.imlec.gamma_multiply(0.65)
            } else {
                renkler.arama_eslesmesi
            };
        }

        if bg != renkler.arka_plan {
            painter.rect_filled(r, 0.0, bg);
        }

        // Karakter veya piksel-hizalı kutu glifi
        let ch = hucre.cell.c;
        if ch != ' '
            && ch != '\0'
            && !hucre.cell.flags.contains(Flags::HIDDEN)
            && !kutu_glifi_ciz(painter, r, ch, fg, ppp)
        {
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

        if hucre
            .cell
            .flags
            .intersects(Flags::UNDERLINE | Flags::DOUBLE_UNDERLINE | Flags::UNDERCURL)
        {
            let uy = r.bottom() - 1.5;
            painter.line_segment(
                [pos2(r.left(), uy), pos2(r.right(), uy)],
                Stroke::new(1.0, fg),
            );
        }
        if hucre.cell.flags.contains(Flags::STRIKEOUT) {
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

    if ui
        .add_enabled(secim_var, egui::Button::new("Kopyala\tCtrl+Shift+C"))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::Kopyala);
        tiklandi = true;
    }
    if ui.button("Yapıştır\tCtrl+Shift+V").clicked() {
        *eylem_cikti = Some(TuvalEylemi::Yapistir);
        tiklandi = true;
    }
    if ui
        .button(kisayollar.ipucu("Tümünü Seç", Eylem::TumunuSec))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::TumunuSec);
        tiklandi = true;
    }
    if ui
        .button(kisayollar.ipucu("Ekranı Temizle", Eylem::EkraniTemizle))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::EkraniTemizle);
        tiklandi = true;
    }
    ui.separator();
    if ui.button("Yatay Böl\tAlt+Shift+-").clicked() {
        *eylem_cikti = Some(TuvalEylemi::YatayBol);
        tiklandi = true;
    }
    if ui.button("Dikey Böl\tAlt+Shift++").clicked() {
        *eylem_cikti = Some(TuvalEylemi::DikeyBol);
        tiklandi = true;
    }
    if ui
        .button(kisayollar.ipucu("Aynı Dizinde Yeni Sekme Aç", Eylem::YeniSekme))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::AyniDizindeYeniSekme(cwd.to_path_buf()));
        tiklandi = true;
    }
    ui.separator();
    if ui
        .button(kisayollar.ipucu("Çalışma Dizinini Değiştir…", Eylem::DizinDegistir))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::CalismaDizininiDegistir);
        tiklandi = true;
    }
    if ui
        .button(kisayollar.ipucu("Geçerli Dizini Windows Gezgini’nde Aç", Eylem::GezgindeAc))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::GezgindeAc(cwd.to_path_buf()));
        tiklandi = true;
    }
    if ui
        .button(kisayollar.ipucu("Geçerli Dizin Yolunu Panoya Al", Eylem::DizinYoluKopyala))
        .clicked()
    {
        *eylem_cikti = Some(TuvalEylemi::YoluPanoyaAl(cwd.to_path_buf()));
        tiklandi = true;
    }

    tiklandi
}

fn yol_cubugunu_ciz(
    ui: &mut Ui,
    alan: Rect,
    cwd: &std::path::Path,
    palet: &TasarimPaleti,
    oturum: &BolmeOturumu,
    eylem_cikti: &mut Option<TuvalEylemi>,
    kisayollar: &KisayolAyarlari,
) {
    let mut alt = ui.new_child(egui::UiBuilder::new().max_rect(alan));
    Frame::NONE
        .fill(palet.zem)
        .stroke(Stroke::new(1.0, palet.cizgi))
        .inner_margin(Margin::symmetric(8, 2))
        .show(&mut alt, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui
                    .small_button("Yer İmleri")
                    .on_hover_text(
                        kisayollar.ipucu("Kayıtlı dizinlerden oturum aç", Eylem::DizinYerImleri),
                    )
                    .clicked()
                {
                    *eylem_cikti = Some(TuvalEylemi::DizinYerImleriniAc);
                }
                let kaydet = ui.small_button("★");
                kaydet.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        ui.is_enabled(),
                        "Bu dizini kaydet",
                    )
                });
                if kaydet
                    .on_hover_text(kisayollar.ipucu("Bu dizini kaydet", Eylem::DiziniYerImineEkle))
                    .clicked()
                {
                    *eylem_cikti = Some(TuvalEylemi::DiziniYerImineEkle(cwd.to_path_buf()));
                }
                if let Some(ust) = cwd.parent()
                    && ui
                        .small_button("↑")
                        .on_hover_text(kisayollar.ipucu("Üst dizine geç", Eylem::UstDizineGec))
                        .clicked()
                {
                    let yol = yolu_alintila(ust, oturum.kabuk_turu());
                    oturum.yazi_gonder(format!("cd {yol}\r").into_bytes());
                }
                let yol_str = cwd.to_string_lossy();
                let kisaltilmis = if yol_str.chars().count() > 64 {
                    let son: String = yol_str
                        .chars()
                        .rev()
                        .take(60)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect();
                    format!("…{son}")
                } else {
                    yol_str.into_owned()
                };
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
                        &format!("{} — Dizin yolunu kopyala", cwd.display()),
                        Eylem::DizinYoluKopyala,
                    ))
                    .clicked()
                {
                    *eylem_cikti = Some(TuvalEylemi::YoluPanoyaAl(cwd.to_path_buf()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("Aç")
                        .on_hover_text(
                            kisayollar.ipucu("Windows Gezgini'nde aç", Eylem::GezgindeAc),
                        )
                        .clicked()
                    {
                        *eylem_cikti = Some(TuvalEylemi::GezgindeAc(cwd.to_path_buf()));
                    }
                    if ui
                        .small_button("Kopyala")
                        .on_hover_text(
                            kisayollar.ipucu("Dizin yolunu kopyala", Eylem::DizinYoluKopyala),
                        )
                        .clicked()
                    {
                        *eylem_cikti = Some(TuvalEylemi::YoluPanoyaAl(cwd.to_path_buf()));
                    }
                });
            });
        });
}
