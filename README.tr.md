# angru

**Windows 11 görev çubuğuna kısayol grupları** · [English](README.md) · [aliyamakali.github.io/angru/tr](https://aliyamakali.github.io/angru/tr/)

angru, Windows 11 görev çubuğuna kısayollarınızın gruplar halinde durduğu küçük bir pencere ekler. Simgesine tıklayın, programı, klasörü ya da siteyi seçin; pencere kapanır.

Yalnızca ihtiyaç duyduğunuzda, görev çubuğunun kendi penceresi gibi açılır. **Arka planda hiçbir şey çalışmaz.** Pencere kendiliğinden kapandığı için çarpı düğmesi de yoktur.

**[Kurulum dosyasını indir](https://github.com/aliyamakali/angru/releases/latest/download/angru-setup.exe)** · **[Taşınabilir exe’yi indir](https://github.com/aliyamakali/angru/releases/latest/download/angru.exe)**

64 bit Windows 11 içindir; Windows 10 desteği deneme aşamasındadır. Yönetici izni gerekmez. Program yaklaşık 1 MB’lık tek bir dosyadır. Dosyalar henüz dijital olarak imzalı değil; bu yüzden ilk açılışta Windows SmartScreen uyarı gösterebilir. İndirdiğiniz dosyayı denetlemek isterseniz SHA-256 değerleri [sürüm notlarında](https://github.com/aliyamakali/angru/releases/latest).

<img src="docs/img/tr-taskbar-light.webp" width="820" alt="Açık temada, sabitlenmiş programlarla dolu Windows 11 görev çubuğu. Simgesinin üstünde açılan küçük angru penceresinde Word, Excel, PowerPoint, Outlook, Chrome ve Hesap Makinesi var.">

*angru penceresini programın kendisi çizdi. Çevresindeki görev çubuğu ve arka plan temsilîdir.*

<img src="docs/img/tr-demo.gif" width="420" alt="Görev çubuğu simgesine tıklanınca Word, Excel, PowerPoint, Outlook, Chrome ve Hesap Makinesi içeren küçük angru penceresi açılıyor. Masaüstü sekmesi daha uzun açılıyor, Başlat Menüsü sekmesi programları A’dan Z’ye listeliyor, exc yazınca Excel bulunuyor ve pencere kapanıyor.">

## Ne işe yarar

- **Programlar gruplar halinde, tek tık uzakta.** İş, Medya gibi sekmeler açıp programlarınızı, klasörlerinizi, dosyalarınızı ve sitelerinizi yerleştirin. İsterseniz görev çubuğuna her birinin kendi simgesi olan birden çok grup sabitleyin.
- **Program bulmanın hızlı yolu.** Windows Başlat menüsü pek çok iş yapar. angru’nun Başlat Menüsü sekmesi ise yalnızca programlarınızı A’dan Z’ye listeler; arama kutusu yazmaya hazırdır. Başlat menüsünün yerine geçmez, onu değiştirmez.
- **Masaüstüne hızlı erişim.** Masaüstü sekmesi, öndeki pencereleri küçültmeden masaüstü kısayollarınızı gösterir.

## Kurulum

- **Kurulum dosyası:** `angru-setup.exe` dosyasını çalıştırın. Yalnızca sizin kullanıcınıza kurulur ve Başlat menüsüne eklenir. Sonra aşağıda gösterildiği gibi sabitleyin.
- **Taşınabilir:** `angru.exe` dosyasını kendine ait bir klasöre koyup çalıştırın. Sabitlemek için Ayarlar’da (⚙) **.lnk Oluştur**’u seçin, açılan klasördeki yeni kısayola sağ tıklayıp **Görev çubuğuna sabitle** deyin.
- Kısayollarınız ve ayarlarınız `angru.exe` yanındaki `data` klasöründedir. Taşınabilir sürümü taşırken bütün klasörü taşıyın.

### angru’yu görev çubuğuna sabitleyin

1. Başlat’ı açıp **angru** yazın.
2. **angru**’ya sağ tıklayıp **Görev çubuğuna sabitle**’yi seçin. Göremezseniz o menünün alt menüsüne bakın.
3. angru simgesi artık görev çubuğunda. Kısayollarınızı açmak için tıklayın.

<img src="docs/img/tr-pin.webp" width="820" alt="Üç adım: Başlat’a angru yazın, angru’ya sağ tıklayıp Görev çubuğuna sabitle’yi seçin, simge görev çubuğunda">

Windows bu adımı size bırakır: bir program kendini sabitleyemez.

## Çok küçük bir pencere

Pencere **çok küçüktür**: %100 ölçekte 212 × 205, yani **1920 × 1080 bir ekranın yaklaşık %2’si**. Normal simge boyutunda altı kısayol sığar.

Masaüstü ve Başlat Menüsü sekmelerinde daha çok öğe olduğu için pencere uzar (yükseklik 481 ve 564), kendi sekmenize dönünce yine küçülür. Üçünü de boyutlandırabilirsiniz; angru her boyutu ayrı hatırlar.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/tr-views-dark.webp"><img src="docs/img/tr-views-light.webp" width="720" alt="Yan yana üç angru penceresi: altı kısayollu küçük pencere, simgeli uzun Masaüstü sekmesi ve A’dan Z’ye uzun liste halindeki Başlat Menüsü sekmesi"></picture>

<img src="docs/img/tr-scale.webp" width="720" alt="1920 × 1080 bir ekranın görev çubuğu üstünde küçük angru penceresi">

*%100 ölçekte boyut gösterimidir.*

## Yalnızca istediğinizi kullanın

Pencerede üç bölüm olabilir: kendi gruplarınız, Masaüstü sekmesi ve Başlat Menüsü sekmesi. Birini, ikisini ya da üçünü kullanın: **yalnızca gruplar**, **yalnızca masaüstü**, **yalnızca Başlat Menüsü sekmesi** ya da istediğiniz karışım. Seçimi Ayarlar’da (⚙), görev çubuğundaki her grup için ayrı yaparsınız.

Kendi sekmelerinizi tek tek de gizleyebilirsiniz. Tarayıcılardaki gibi **sekmeye fare tekerleğiyle tıklayın** ya da sağ tıklayıp **Bu Sekmeyi Gizle**’yi seçin. angru önce onay ister. Geri getirmek için sekmeyi Ayarlar’dan yeniden açın.

**Ad değiştirme, gizleme ve silme**, sekmelerinizin sağ tık menüsünde bir aradadır. Ayarlar’da da seçili sekmenin adını değiştirebilir ya da sekmeyi silebilirsiniz; Kaydet’e basana kadar hiçbir şey değişmez. Açık sekmeye çift tıklamak ya da F2 de adını değiştirir. Sık kullanılan emojilerin olduğu küçük bir pencere, sekmeleri ve kısayolları işaretlemenize yardım eder. Emoji istenen her yerde kendiliğinden açılır. Kendi sekmelerinizin sonuncusu gizlenebilir ama silinemez.

**Gizlemek hiçbir şeyi silmez.** Sekmeler, kısayollar, sıralama ve ayarlar aynen geri gelir. En az bir sekme her zaman görünür kalır. Tek sekme kalınca sekme satırı kalkar ve pencere biraz daha küçülür.

<img src="docs/img/tr-settings.webp" width="820" alt="angru Ayarlar penceresi. Sağda, “Bu grupta görünen bölümler” altında İş ve Medya sekmeleriyle gruplarım, Masaüstü sekmesi ve Başlat Menüsü sekmesi için açma kapama kutuları var.">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/tr-sections-dark.webp"><img src="docs/img/tr-sections-light.webp" width="720" alt="Sekme satırı olmayan üç angru penceresi: birinde altı kısayol, birinde masaüstü kısayolları, birinde A’dan Z’ye program listesi"></picture>

*Her pencere tek bir bölümü gösteriyor.*

## Nasıl çalışır

- **Açın:** görev çubuğundaki angru simgesine tıklayın.
- **Seçin:** öğeye tıklayın ya da ok tuşları ve Enter’ı kullanın. angru onu açar ve kapanır.
- **Vazgeçin:** başka bir yere tıklayın, Esc’e basın ya da simgeye yeniden tıklayın.
- **Açık tutun:** 📌 düğmesi, başka yere tıklasanız ya da art arda birkaç öğe açsanız da pencereyi açık tutar. Esc ya da görev çubuğu simgesiyle kapatırsınız.

## Özellikler

- Görev çubuğu simgesi gruptaki ilk dört kısayoldan oluşur; kısayollar değişince angru simgeyi yeniler
- Program, kısayol, dosya, klasör ya da bağlantıyı pencereye sürükleyerek ekleyin veya kurulu programlardan seçin
- Sürükleyerek sıralanan sekmeler; her sekmenin kendi görünümü (ızgara ya da liste), simge boyutu ve sıralaması: en son, gruplu, A–Z ya da sizin sıranız
- İstediğiniz öğeyi normal bir Windows kısayolu olarak kaydedin: sağ tıklayıp **Masaüstüne Kısayol Oluştur** ya da **Klasöre Kısayol Kaydet**’i seçin. Yeni kısayol angru olmadan da çalışır, var olan bir dosyanın üzerine yazılmaz
- Her dilde arama; işaretleri yazmasanız da olur: `cop` *Çöp Kutusu*’nu, `cafe` *Café*’yi, `елка` *Ёлка*’yı, hiragana da katakanayı bulur
- Arama, Masaüstü ve Başlat Menüsü sekmelerinde açıktır; kendi sekmelerinizde 🔍 ya da Ctrl+F ile açılır
- Masaüstündeki asıl kısayolu silseniz de program kurulu kaldığı sürece angru’daki çalışır
- Bu Bilgisayar, Belgeler, Ağ, Geri Dönüşüm Kutusu, İndirilenler ve Denetim Masası için köşe düğmeleri
- Açık ve koyu tema, yüksek çözünürlüklü ekranlarda net görüntü
- Windows dilinize göre seçilen 19 dil

<img src="docs/img/tr-taskbar-dark.webp" width="820" alt="Aynı görev çubuğu ve angru penceresi koyu temada">

*Koyu tema. angru Windows ayarınıza uyar; isterseniz temayı Ayarlar’dan siz seçersiniz.*

## Güncelleme ve kaldırma

angru, penceresi açıkken GitHub’da yeni sürüm olup olmadığına günde en fazla bir kez bakar. Varsa pencerede bir düğme çıkar; yalnızca siz onaylarsanız kurar. Kısayollarınız ve ayarlarınız korunur.

Kaldırmak için Windows’ta **Ayarlar > Uygulamalar**’ı kullanın; kısayollarınızın ve ayarlarınızın da silinip silinmeyeceği sorulur. Taşınabilir sürümde klasörü silin. Görev çubuğundaki sabitlemeyi de kaldırın.

## Gizlilik

angru’da hesap, reklam ve izleme yoktur. İnternette yaptığı tek iş güncelleme denetimidir: GitHub’dan son sürüm numarasını sorar, onaylarsanız yeni sürümü indirir. Her web isteğinde olduğu gibi GitHub IP adresinizi, ayrıca angru sürümünü görür.

Denetimi kapatmak için Ayarlar’da **Güncellemeleri her gün denetle (GitHub)** kutusunu boşaltın.

## Sık sorulanlar

**Windows 11 görev çubuğunda kısayolları nasıl gruplarım?**

angru’yu kurun, programlarınızı penceresine sürükleyin ve simgesini görev çubuğuna sabitleyin. Artık tek tık bütün grubu gösterir. Birden çok simge için Ayarlar’dan yeni grup oluşturun.

**Neden kapatma (X) düğmesi yok?**

Gerek yok. Bir öğe seçtiğinizde, pencerenin dışına tıkladığınızda, Esc’e bastığınızda ya da görev çubuğu simgesine yeniden tıkladığınızda angru kapanır. Yalnızca 📌 ile sabitlediğiniz pencere, seçim yaptıktan ya da başka yere tıkladıktan sonra açık kalır.

**angru arka planda çalışır mı?**

Hayır. Pencere kapanınca program da sonlanır; bellek ve işlemci kullanmaz. Bildirim alanı simgesi, hizmeti ya da başlangıç kaydı yoktur. Güncelleme denetimi de pencereyle birlikte durur; yalnızca onayladığınız bir güncellemede dosyanın değiştirilmesi önce tamamlanır.

**Başlat menüsünün yerine mi geçer?**

Hayır. angru Başlat menüsüne dokunmaz. Programlara görev çubuğundan ulaşmanın ikinci ve daha küçük bir yolunu sunar.

**Windows görev çubuğunu değiştirir mi?**

Hayır. Sizin sabitlediğiniz sıradan kısayolları kullanır, Windows Gezgini’ni değiştirmez.

**Pencereleri küçültmeden masaüstü kısayollarını açabilir miyim?**

Evet, Masaüstü sekmesiyle. Yalnızca kısayolları gösterir; bütün masaüstü dosyalarını göstermek için Ayarlar’da bir seçenek vardır.

**Yalnızca masaüstünü ya da Başlat Menüsü sekmesini kullanabilir miyim?**

Evet. Gruplarınızı, Masaüstü sekmesini ve Başlat Menüsü sekmesini Ayarlar’dan ayrı ayrı açıp kapatırsınız. Bölüm gizliyken kısayollarınız korunur.

**Windows 10’da çalışır mı?**

Evet, deneme aşamasında: 64 bit Windows 10’un 21H2 ve 22H2 sürümlerinde. angru, ona yakın olan Windows Server 2022’de denendi, Windows 10’un kendisinde henüz denenmedi. Pencere orada düz renkli ve düz köşelidir. Sorun görürseniz GitHub’dan bildirin.

**Kurmadan kullanabilir miyim?**

Evet. Taşınabilir `angru.exe`, yazma izniniz olan her klasörden çalışır.

**Ücretsiz mi?**

Evet. MIT lisanslı açık kaynak bir programdır.

## Klavye ve fare

- **Sekmeye fare tekerleğiyle tıklamak:** Kısa bir onaydan sonra sekmeyi gizler ya da siler
- **Açık sekmeye çift tıklamak, F2:** Sekmenin adını değiştirir
- **Yazmak:** Arama kutusu açıksa arar
- **Ctrl+F:** Arama kutusunu gösterir ya da gizler
- **Ok tuşları, Enter:** Gezinir ve açar
- **Tab:** Sonraki sekme
- **Esc:** Aramayı temizler ya da pencereyi kapatır

## Kaynak koddan derleme

MSVC araç zinciriyle Rust ve Windows SDK gerekir. Program Rust ile Win32, Direct2D ve DirectWrite kullanır.

```powershell
cargo test
cargo build --release
.\target\release\angru.exe
```

Seçenekler: `--group <id>` bir grubu açar, `--data-dir <path>` başka bir veri klasörü kullanır, `--bench` ilk görüntüye kadar geçen süreyi ölçer. Tasarım için [ARCHITECTURE.md](docs/ARCHITECTURE.md) dosyasına bakın (İngilizce).

## Lisans

[MIT](LICENSE) © 2026 aliyamakali

Resimlerdeki kısayollar örnektir. Program adları ve logoları sahiplerine aittir; sahiplerinin angru ile bir ilgisi yoktur.
