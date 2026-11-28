# Kilim Uçbirim

<p align="center">
  <a href="README.md">🇹🇷 Türkçe</a>
</p>

<p align="center">
  <a href="#ne-işe-yarar"><strong>📖 Belgeler</strong></a> • <a href="#lisans"><strong>⚖️ Lisans</strong></a>
</p>

<p align="center">
  <strong>Alacritty'nin uçbirim çekirdeği (<code>alacritty_terminal</code>) üzerine egui + wgpu ile kurulmuş, sekmeli, Kilim temalı Windows uçbirimi ve ortak pencere katmanı.</strong>
</p>

---

> **Bu depo neden bir Alacritty çatalı?** Kilim Uçbirim, Alacritty'nin terminal öykünücüsünü
> (`alacritty_terminal` sandığı, 0.26.0) çekirdek olarak kullanır; çizimi ve arayüzü Alacritty'nin
> OpenGL katmanı yerine egui + wgpu ile yeniden yazar. Bu dal (`kilim-ucbirim`) Alacritty'nin
> kaynağını değiştirmez, kendi geçmişiyle ayrı durur; `alacritty_terminal`'i crates.io'dan
> bağımlılık olarak alır. Upstream `master` dalı çatalda olduğu gibi korunur.

## Mimari

Çalışma alanı altı sandıktan oluşur. Sorumluluk akışı aşağıdan yukarıya:

```text
kilim-ucbirim (ikili)
 └─ ucbirim-arayuz   sekme çubuğu, menüler, pencereler
     ├─ ucbirim-tuval     hücre / imleç / seçim çizimi, bölmeler
     ├─ ucbirim-cekirdek  alacritty_terminal + ConPTY köprüsü, kabuk algılama
     ├─ ucbirim-ayar      ucbirim.toml, kısayollar
     └─ kilim-pencere     ortak çerçevesiz pencere katmanı (Nazar ve İbnünnedim de kullanır)
```

| Sandık | Sorumluluk |
|---|---|
| `kilim-pencere` | Çerçevesiz Win32 pencere (`WM_NCCALCSIZE`, `WM_NCHITTEST`, kenar/köşe boyutlandırma, Snap Layouts, çoklu monitör DPI), wgpu kurulumu (DirectX 12 ya da önce Vulkan), Inter yazı tipleri, iki başlık düğmesi stili (Windows 11 ölçülü `WindowsKilim` ve Nazar'ın `Boncuk` düğmeleri), `KilimUygulama` sözleşmesi. |
| `ucbirim-cekirdek` | `alacritty_terminal` + Windows ConPTY köprüsü, `OSC 7` / `OSC 9;9` geçerli dizin izleme, kabuk algılama (Windows PowerShell, PowerShell 7, CMD, Git Bash, WSL dağıtımları, VS Developer kabukları, `alacritty.toml` kabuğu), çok satırlı yapıştırma çözümlemesi, sürükle-bırak yol alıntılama. |
| `ucbirim-tuval` | Kesirli DPI'da (ör. %125) piksel hizalı hücre/imleç/seçim çizimi, vektörel kutu çizim glifleri (`U+2500..U+259F`), ikili ağaç yatay/dikey bölme. |
| `ucbirim-arayuz` | Sekme çubuğu (sürükleyerek sıralama, orta tıkla kapatma), kabuk menüsü (`⌄`), yapıştırma onayı, Buyruk Paleti, Ayarlar, Geçmişte Arama, Hakkında. |
| `ucbirim-ayar` | `ucbirim.toml` kalıcılığı (geçici dosya + `rename` ile atomik yazım), kabuk CLI kısayollarıyla çakışmayan tuş birleşimleri, GPU arka uç seçimi. |
| `kilim-ucbirim` | Giriş noktası: `kilim_pencere::calistir` ile `WindowsKilim` stilinde açılır. |

## Ne işe yarar

- **Windows uçbirimi:** Kabuklar ConPTY üzerinden çalışır; her sekme ya da bölme ayrı bir kabuktur.
- **Varsayılan kabuk:** Ayarlarda açık bir seçim yoksa `%APPDATA%\alacritty\alacritty.toml`
  dosyasındaki `terminal.shell` kabuğu açılır. Böylece Alacritty'de kurulu kabuk (yazarın
  düzeninde Node'suz `pwsh-bun` sarmalayıcısı) Kilim Uçbirim'de de varsayılan olur. Bu dosya
  yoksa algılanan ilk kabuk açılır.
- **Ortak pencere katmanı:** `kilim-pencere`, aynı yazarın iki egui uygulaması **Nazar**
  (yerel dosya arama) ve **İbnünnedim** (yerel gömme sunucusu) tarafından da kullanılır. Üç
  uygulama aynı çerçeveyi, başlık davranışını ve temayı paylaşır.
- **Boşta yük yok:** Çizim yalnız girdi geldiğinde ya da kabuk çıktı ürettiğinde istenir.

### Varsayılan kısayollar

| Eylem | Kısayol |
|---|---|
| Sonraki / önceki sekme | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Doğrudan sekmeye geçiş | `Ctrl+1` .. `Ctrl+9` |
| Yeni sekme | `Ctrl+Shift+T` |
| Sekmeyi / bölmeyi kapat | `Ctrl+Shift+W` |
| Kayıtlı kabuğu yeni sekmede aç | `Ctrl+Shift+1` .. `Ctrl+Shift+9` |
| Kopyala / yapıştır | `Ctrl+Shift+C` / `Ctrl+Shift+V` |
| Buyruk Paleti | `Ctrl+Shift+P` |
| Ayarlar | `Ctrl+,` |
| Geçmişte arama | `Ctrl+Shift+F` |
| Dizin seçerek yeni sekme | `Ctrl+Shift+O` |
| Yatay / dikey / akıllı bölme | `Alt+Shift+-` / `Alt+Shift++` / `Alt+Shift+D` |
| Yazı boyutu | `Ctrl++` / `Ctrl+-` / `Ctrl+0` |

Kısayollar kabuğun kendi `Ctrl+C`, `Ctrl+D`, `Ctrl+R`, `Ctrl+L` gibi tuşlarıyla çakışmaz ve
`ucbirim.toml` içinden değiştirilebilir.

## Kurulum

Gereksinimler: Windows 10/11, Rust (edition 2024 destekleyen kararlı sürüm), DirectX 12 ya da
Vulkan destekli bir GPU.

```sh
git clone -b kilim-ucbirim https://github.com/Ercaner1988/kilim-ucbirim
cd kilim-ucbirim
cargo build --release -p kilim-ucbirim
```

İkili `target/release/kilim-ucbirim.exe` olarak çıkar. Tema sandığı `kilim-tema`
[Ercaner1988/kilim-tema](https://github.com/Ercaner1988/kilim-tema) deposundan sabit bir
commit'e bağlı olarak çekilir.

## Örnek kullanım

```sh
cargo run --release -p kilim-ucbirim
```

Windows Terminal'den açmak için bir profilin `commandline` alanına ikilinin yolu yazılabilir.

### `kilim-pencere`'yi başka bir uygulamada kullanmak

Uygulama `KilimUygulama` niteliğini uygular; çerçeve, başlık düğmeleri ve Win32 davranışı
katmandan gelir:

```rust
use kilim_pencere::{KapatmaKarari, KilimUygulama, PencereDenetimi};
use kilim_tema::TemaTercihi;

pub trait KilimUygulama {
    fn tercih(&self) -> &TemaTercihi;
    fn tercih_mut(&mut self) -> &mut TemaTercihi;
    /// Başlık bandının sol bölümü; sağdaki pencere düğmelerini katman yerleştirir.
    fn ust_cubuk(&mut self, ui: &mut egui::Ui, denetim: &mut PencereDenetimi);
    /// Pencerenin gövdesi.
    fn govde(&mut self, ui: &mut egui::Ui, denetim: &mut PencereDenetimi);
    fn kapatma_istegi(&mut self, _ctx: &egui::Context) -> KapatmaKarari {
        KapatmaKarari::Kapat
    }
    fn olcek_degisti(&mut self, _yeni_ppp: f32) {}
}
```

- Başlık bandına konan tıklanabilir öğeler `PencereDenetimi::etkilesimli_ekle(rect)` ile
  bildirilir; bildirilmeyen yerler Win32'de `HTCAPTION` sayılır (sürükleme).
- `calistir` önce ortak Inter yazı tiplerini kurar, sonra uygulamanın kurucusunu çağırır;
  uygulama kendi yazı tiplerini (ör. simge yazı tipleri) üstüne kurabilir.

## Kalite ve Doğrulama Kapıları

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Kurallar: üretim kodunda `unwrap` / `panic` yok; `unsafe` yalnız Win32 çağrılarında ve her
blokta `// SAFETY:` açıklamasıyla; hiçbir kaynak dosyası 1500 satırı aşmaz; arayüz metinleri
Türkçe; OpenGL (`glow`) kapalı.

## Bağımlılıklar

<!-- kapi-belge:bagimliliklar:start -->
| Bağımlılık | Bildirilen sürüm |
|---|---|
| `eframe` | `{ version = "0.37.0", default-features = false, features = ["wgpu", "default_fonts", "accesskit"] }` |
| `egui` | `{ version = "0.37.0", features = ["monochrome_emoji_fonts"] }` |
| `egui_kittest` | `{ version = "0.37.0", features = ["wgpu"] }` |
| `kilim-tema` | `{ git = "https://github.com/Ercaner1988/kilim-tema", rev = "116e971546131f73c9527e7ff38fee075fa49a99" }` |
| `pollster` | `1` |
| `raw-window-handle` | `0.6` |
| `serde` | `{ version = "1", features = ["derive"] }` |
| `toml` | `0.8` |
| `thiserror` | `2` |
| `rfd` | `{ version = "0.17", default-features = false }` |
| `windows-sys` | `{ version = "0.61.2", features = [` |
<!-- kapi-belge:bagimliliklar:end -->

## Yenilikler

### 2026-11-28

- **Ortak pencere katmanı üç uygulamada:** Nazar ve İbnünnedim kendi çerçevelerini bırakıp
  `kilim-pencere` + `KilimUygulama`'ya geçti (egui 0.37).
- **Boncuk düğmeleri:** `PencereDugmeStili::Boncuk` eklendi. Mavi boncuk tıklanınca Windows
  küçültmesi yapar, sürüklenince pencereyi taşır; turuncu büyütür ya da önceki boyuta döner;
  kırmızı kapatma isteği gönderir (Nazar bunu sistem tepsisine gizlemeye çevirir).
- **Yazı tipi sırası düzeltildi:** Katman, uygulamanın kurduğu yazı tiplerini artık ezmiyor.
  Önceden Nazar'daki `×` gibi simgeler ve kalın başlıklar boş kutu olarak çiziliyordu.
- **Varsayılan kabuk:** Açık seçim yoksa Alacritty yapılandırmasındaki kabuk açılır.
- **GPU arka ucu ayarı:** `ucbirim.toml` içindeki `gpu_arka_ucu`
  (`DirectX12` | `VulkanOnceDirectX12`) TOML'a yazılıp geri okunabildiği sınamayla doğrulandı.

## Lisans

Kilim Uçbirim kodu MIT lisanslıdır (bkz. [LICENSE](LICENSE)). Gömülü Inter yazı tipleri SIL Open
Font License 1.1 altındadır (`crates/kilim-pencere/assets/fonts/LICENSE.txt`).
`alacritty_terminal` Apache-2.0 lisanslı bir bağımlılıktır; kaynağı bu dala kopyalanmamıştır.

<!-- kapi-belge:kaynak=e6335391a18798c9 -->
