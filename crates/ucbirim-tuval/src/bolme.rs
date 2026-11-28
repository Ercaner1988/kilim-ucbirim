//! İkili ağaç tabanlı yatay/dikey uçbirim bölme yöneticisi (`unwrap()`/`panic!` yok).

use egui::Rect;
use ucbirim_cekirdek::BolmeOturumu;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BolmeYonu {
    /// Üst-alt bölme (`Alt+Shift+-`).
    Yatay,
    /// Sol-sağ bölme (`Alt+Shift++`).
    Dikey,
}

pub enum BolmeDugumu {
    Yaprak {
        oturum: Box<BolmeOturumu>,
        son_alan: Rect,
    },
    Bol {
        yon: BolmeYonu,
        oran: f32,
        ilk: Box<BolmeDugumu>,
        ikinci: Box<BolmeDugumu>,
    },
}

impl BolmeDugumu {
    pub fn yaprak(oturum: BolmeOturumu) -> Self {
        Self::Yaprak {
            oturum: Box::new(oturum),
            son_alan: Rect::NOTHING,
        }
    }

    pub fn ilk_id(&self) -> u64 {
        match self {
            Self::Yaprak { oturum, .. } => oturum.id,
            Self::Bol { ilk, .. } => ilk.ilk_id(),
        }
    }

    pub fn bul(&self, id: u64) -> Option<&BolmeOturumu> {
        match self {
            Self::Yaprak { oturum, .. } if oturum.id == id => Some(oturum),
            Self::Yaprak { .. } => None,
            Self::Bol { ilk, ikinci, .. } => ilk.bul(id).or_else(|| ikinci.bul(id)),
        }
    }

    pub fn bul_mut(&mut self, id: u64) -> Option<&mut BolmeOturumu> {
        match self {
            Self::Yaprak { oturum, .. } if oturum.id == id => Some(oturum),
            Self::Yaprak { .. } => None,
            Self::Bol { ilk, ikinci, .. } => ilk.bul_mut(id).or_else(|| ikinci.bul_mut(id)),
        }
    }

    pub fn son_alan(&self, id: u64) -> Option<Rect> {
        match self {
            Self::Yaprak { oturum, son_alan } if oturum.id == id => Some(*son_alan),
            Self::Yaprak { .. } => None,
            Self::Bol { ilk, ikinci, .. } => ilk.son_alan(id).or_else(|| ikinci.son_alan(id)),
        }
    }

    pub fn tum_id_ler(&self, cikti: &mut Vec<u64>) {
        match self {
            Self::Yaprak { oturum, .. } => cikti.push(oturum.id),
            Self::Bol { ilk, ikinci, .. } => {
                ilk.tum_id_ler(cikti);
                ikinci.tum_id_ler(cikti);
            }
        }
    }

    pub fn cikti_mi_hepsi(&self) -> bool {
        match self {
            Self::Yaprak { oturum, .. } => oturum.cikti_mi(),
            Self::Bol { ilk, ikinci, .. } => ilk.cikti_mi_hepsi() && ikinci.cikti_mi_hepsi(),
        }
    }
}

/// `kok` ağacında `hedef_id` yaprağını `yon` doğrultusunda böler; başarıyla eklenirse `None`,
/// bulunamazsa sahipliği bozmadan `Some(yeni)` döndürür.
pub fn dugumu_bol(
    kok: BolmeDugumu,
    hedef_id: u64,
    yon: BolmeYonu,
    yeni: BolmeOturumu,
) -> (BolmeDugumu, Option<BolmeOturumu>) {
    match kok {
        BolmeDugumu::Yaprak { oturum, son_alan } if oturum.id == hedef_id => (
            BolmeDugumu::Bol {
                yon,
                oran: 0.5,
                ilk: Box::new(BolmeDugumu::Yaprak { oturum, son_alan }),
                ikinci: Box::new(BolmeDugumu::yaprak(yeni)),
            },
            None,
        ),
        BolmeDugumu::Yaprak { .. } => (kok, Some(yeni)),
        BolmeDugumu::Bol {
            yon: b_yon,
            oran,
            ilk,
            ikinci,
        } => {
            let (yeni_ilk, kalan) = dugumu_bol(*ilk, hedef_id, yon, yeni);
            if let Some(yeni_kalan) = kalan {
                let (yeni_ikinci, kalan2) = dugumu_bol(*ikinci, hedef_id, yon, yeni_kalan);
                (
                    BolmeDugumu::Bol {
                        yon: b_yon,
                        oran,
                        ilk: Box::new(yeni_ilk),
                        ikinci: Box::new(yeni_ikinci),
                    },
                    kalan2,
                )
            } else {
                (
                    BolmeDugumu::Bol {
                        yon: b_yon,
                        oran,
                        ilk: Box::new(yeni_ilk),
                        ikinci,
                    },
                    None,
                )
            }
        }
    }
}

/// `hedef_id` yaprağını kapatır; kalan kardeş düğümü yukarı çıkarır.
/// Tek yaprak kaldıysa `None` döner (sekmenin tamamen kapanması gerektiğini bildirir).
pub fn dugumu_kapat(kok: BolmeDugumu, hedef_id: u64) -> Option<BolmeDugumu> {
    match kok {
        BolmeDugumu::Yaprak { mut oturum, .. } if oturum.id == hedef_id => {
            oturum.kapat();
            None
        }
        BolmeDugumu::Yaprak { .. } => Some(kok),
        BolmeDugumu::Bol {
            yon,
            oran,
            ilk,
            ikinci,
        } => {
            let ilk_var = ilk.bul(hedef_id).is_some();
            if ilk_var {
                match dugumu_kapat(*ilk, hedef_id) {
                    Some(kalan_ilk) => Some(BolmeDugumu::Bol {
                        yon,
                        oran,
                        ilk: Box::new(kalan_ilk),
                        ikinci,
                    }),
                    None => Some(*ikinci),
                }
            } else {
                match dugumu_kapat(*ikinci, hedef_id) {
                    Some(kalan_ikinci) => Some(BolmeDugumu::Bol {
                        yon,
                        oran,
                        ilk,
                        ikinci: Box::new(kalan_ikinci),
                    }),
                    None => Some(*ilk),
                }
            }
        }
    }
}
