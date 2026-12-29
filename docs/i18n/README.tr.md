<div align="center">

[简体中文](../../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português (Brasil)](README.pt-BR.md) · [Polski](README.pl.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · **Türkçe** · [Tiếng Việt](README.vi.md) · [Bahasa Indonesia](README.id.md) · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**Windows olay günlüklerini anlaşılır kılar**

Mavi ekranlar, ani kapanmalar ve program çökmeleri tek bir zaman çizelgesinde, ne olduğunu sade bir dille anlatan açıklamalarla.

[![Denetimler](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![Windows 10 ve 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![MIT Lisansı](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[İndir](#download) · [Nasıl kullanılır](#usage) · [Mavi ekran dökümleri](#dumps) · [Yapay zekâ ajanları için](#agents) · [Katkıda bulunma](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="Klio'nun ana penceresi: üstte altı tür sorunun zaman çizelgesi, solda sorun listesi, sağda ise bir mavi ekranın açıklaması ve buna büyük olasılıkla yol açan sürücünün adı">
</picture>

<sub>Ekran görüntülerinde İngilizce arayüz görülüyor. Görüntülerdeki programlar, sürücüler ve şirketler hayal ürünüdür.</sub>

</div>

## Neler yapar

- **Neyin ne zaman olduğunu gösterir**: altı tür sorun aynı zaman çizelgesinde yer alır; bir mavi ekranın öncesinde ve sonrasında başka neler olduğunu bir bakışta görürsünüz.
- **Öncesinde neyin değiştiğini gösterir**: Yüklenen güncellemeler, sürücüler ve programlar da zaman çizelgesinde yer alır; bir sorunun açıklamasında, önceki üç günde nelerin yüklendiği listelenir. Klio yalnızca neyin önce geldiğini söyler, nedenin o olduğunu değil.
- **Nedenini açıklar**: her sorunda ne olduğu, olası nedenler, günlükteki kanıtlar ve sonraki adımlar yazar. Günlük bir şeyi kanıtlamıyorsa Klio sonuca varmaz.
- **Mavi ekran dökümlerini inceler**: ilgili döküm dosyasını bulur, şüpheli sürücüyü gösterir ve bundan ne kadar emin olduğunu söyler.
- **Neyi göz ardı edebileceğinizi söyler**: birçok “hata” zararsızdır. Klio, tanıdığı hatalar için bunların göz ardı edilip edilemeyeceğini belirtir.
- **Yapay zekâ ajanlarıyla çalışır**: ajanlar MCP üzerinden aynı tanıları ve özgün kayıtları okuyabilir.
- **20 dil konuşur**: hem arayüz hem de tanılar çevrilmiştir; varsayılan olarak Windows'un görüntüleme dili kullanılır.

Klio henüz bir prototip. Yalnızca olay günlüklerini ve mavi ekran dökümlerini okur. Hiçbir kaydı değiştirmez veya silmez, internete de hiç bağlanmaz.

## <a id="download"></a>İndir

`klio-v<sürüm>-windows-x64.zip` dosyasını [Releases](https://github.com/matsuokajuri/klio/releases) sayfasından indirin, arşivi açın ve `klio.exe` dosyasını çalıştırın. Kurulum gerekmez. Klio, 64 bit Windows 10 ve 11'de çalışır.

Programın kod imzası yok. Bu yüzden ilk çalıştırmada Windows, “Windows kişisel bilgisayarınızı korudu” (Windows protected your PC) başlıklı bir SmartScreen uyarısı gösterebilir. Dosyayı yukarıdaki sayfadan indirdiğinizden emin olun, ardından “Ek bilgi” (More info) > “Yine de çalıştır” (Run anyway) seçeneğine tıklayın. Windows 11'de “Akıllı Uygulama Denetimi” (Smart App Control) açıksa imzasız programları tümüyle engelleyebilir; bu durumda tek yol [Klio'yu kendiniz derlemektir](../../CONTRIBUTING.md#编译和运行) (kılavuz Çincedir).

Dosyanın eksiksiz indiğinden emin olmak için SHA-256 değerini hesaplayıp aynı sayfadaki `.sha256` dosyasıyla karşılaştırın:

```powershell
Get-FileHash klio-v0.3.0-windows-x64.zip
```

## <a id="usage"></a>Nasıl kullanılır

Pencere, yukarıdan aşağıya bir sorunun izini sürerken attığınız adımları izler:

1. **Üst çubuk** neye baktığınızı belirler: bu bilgisayarın günlükleri veya bir `.evtx` dosyası, arama metni ve zaman aralığı. Sağdaki dişli simgesi ayarları açar.
2. **Zaman çizelgesi** altı tür sorunu ayrı satırlarda, ortak bir zaman ekseninde gösterir. Böylece aynı anda nelerin ters gittiğini görürsünüz.
   - Yakınlaştırmak için bir bölümü sürükleyerek seçin veya tekerleği kaydırın. Shift + tekerlek sola ve sağa kaydırır.
   - Animasyonlar Windows'taki “Animasyon efektleri” ayarına uyar (Ayarlar > Erişilebilirlik > Görsel efektler). Dilerseniz yalnızca Klio için, Klio'nun kendi ayarlarından da kapatabilirsiniz.
   - Bir sorunu açmak için işaretine, yalnızca o türü görmek için satırın adına tıklayın.
   - Taralı alanlar, günlüğün uzanmadığı zamanlardır; bu, o sırada sorun yaşanmadığı anlamına gelmez. Kırmızı çubuk, bilgisayarın durması ile yeniden açılması arasındaki süredir.
   - En alttaki satır sistem değişiklikleridir: yüklenen güncellemeler, sürücüler ve programlar ile kaldırılan programlar. Hepsini solda listelemek için satırın adına tıklayın. MSI paketi kullanmayan programlar genellikle günlükte iz bırakmaz, bu yüzden liste eksik olabilir.
3. **Soldaki liste** “Sorunlar” veya “Tüm kayıtlar” görünümünü gösterir. İkisinde de aynı öğe seçili kalır; aralarında gidip gelerek karşılaştırabilirsiniz.
4. **Okuma bölmesi** ne olduğunu, olası nedenleri ve kanıtları açıklar; altında önceki ve sonraki özgün kayıtlar yer alır. Özgün sistem iletisini olduğu yerde okumak için bir kayda tıklayın.

Yeni kayıt geldikçe bu bilgisayarın günlükleri kendiliğinden güncellenir.

“Tüm kayıtlar” listesinde Klio'nun tanıdığı bir kaydı seçtiğinizde, kaydın ne anlama geldiğini ve göz ardı edilip edilemeyeceğini görürsünüz:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="Tüm kayıtlar sayfası: bir DistributedCOM uyarısı seçili, sağda bunun genellikle göz ardı edilebileceği yazıyor, altında önceki ve sonraki kayıtlar ile sistem iletisi yer alıyor">
</picture>

## <a id="dumps"></a>Mavi ekran dökümleri

Bir mavi ekran seçtiğinizde Klio, zamanına bakarak ilgili döküm dosyasını bulur, hataya yol açan komutun hangi sürücüde olduğuna bakar ve sonuçtan ne kadar emin olduğunu söyler:

- Komut bir sürücünün içindeyse veya sistem sürücüyü doğrudan belirtiyorsa “büyük olasılıkla” der.
- Sürücü yalnızca hatalı iş parçacığının yığınında geçiyorsa “olabilir, ama kesin değil” der.
- Kod, işlemcinin veya anakartın donanım bildiriminden geliyorsa hiçbir sürücüyü suçlamaz.
- Yalnızca Windows'un kendi bileşenleri görünüyorsa “Hangi sürücü olduğu anlaşılamıyor” der.

Dökümlerin bulunduğu klasörü bazen yalnızca yöneticiler görebilir. Bu durumda “Yönetici olarak oku” düğmesine tıklayın. Windows'ta onay verdiğinizde geçici, ayrı bir Klio işlemi yalnızca o dosyayı okuyup geri iletir. Pencerenin kendisi hiçbir zaman yönetici hakkı almaz.

Size gönderilen bir `.dmp` dosyasını da açabilirsiniz. Klio yalnızca 64 bit küçük dökümleri (`C:\Windows\Minidump` klasöründekiler gibi) inceler. Daha büyük dökümlerde yalnızca kodu ve parametrelerini gösterir.

## <a id="agents"></a>Yapay zekâ ajanları için

`klio.exe --mcp`, standart giriş ve çıkış üzerinden bir MCP arabirimi sunar. Arabirim tümüyle salt okunurdur. Ayarlar sayfasında kopyalayabileceğiniz hazır bir yapılandırma var; şuna benzer:

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| Araç | Ne döndürür |
| --- | --- |
| `get_overview` | Şu anki saat, günlüklerin ne kadar geriye gittiği, her türden sorun sayısı, en sık görülen ve en yeni sorunlar |
| `list_incidents` | Türe, metne ve zamana göre sorunlar |
| `get_incident` | Bir sorunun tam açıklaması: nedenler, öneriler, kanıtlar, döküm analizi ve özgün sistem iletisi |
| `list_changes` | Yüklenen güncellemeler, sürücüler ve programlar ile kaldırılan programlar |
| `search_records` | Aramayla eşleşen özgün kayıtlar |
| `get_record` | Bir kaydın özgün metni ile önceki ve sonraki kayıtlar |

Günlüklerin içeriği, onu isteyen programa verilir. Program bir bulut modeli kullanıyorsa içerik buluta da gider. Bunu istemiyorsanız ayarlarda “İzin verme” seçeneğini belirleyin; hemen geçerli olur.

## Diller

Klio, Windows'un görüntüleme dilini kullanır. Ayarlardan bu listedeki dillerden birini de seçebilirsiniz; dil hemen değişir. Windows'un dili listede yoksa Klio İngilizce açılır.

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

Tanılar, döküm analizi, kopyalanan raporlar ve MCP çıktısı hep aynı dildedir. Arapça seçildiğinde tüm arayüz sağdan sola düzene geçer.

Özgün dil Basitleştirilmiş Çincedir. Bu sayfa dahil diğer dillerdeki metinleri yapay zekâ çevirdi; ana dili konuşan kişiler henüz gözden geçirmedi. Yanlış bir şey görürseniz [çeviriyi düzeltmenizden](../../CONTRIBUTING.md#翻译) memnun oluruz.

## Klavye kısayolları

| Tuş | Ne yapar |
| --- | --- |
| Ctrl+F | Arama |
| ↑, ↓ | Seçimi taşır, arama sırasında da çalışır |
| Ctrl+1, Ctrl+2 | Sorunlar, Tüm kayıtlar |
| Ctrl+O | Bir `.evtx` günlüğü veya `.dmp` dökümü açar. Dosyayı pencereye de sürükleyebilirsiniz |
| Ctrl+C | Seçili sorunun tanısını tümüyle veya seçili kaydın özgün metnini kopyalar |
| Esc | Ayarlardan çıkar ya da sırayla aramayı, seçimi, kategoriyi ve yakınlaştırmayı temizler |
| F5 | Yeniden okur |
| Ctrl+, | Ayarlar |

## Bilinen sınırlamalar

- Klio bu bilgisayarda Sistem ve Uygulama günlüklerini okur. Daha küçük iki günlükten (`Setup` ve `Kernel-PnP/Configuration`) yalnızca yüklenen güncellemeleri ve sürücüleri alır. Güvenlik günlüğü yönetici hakları gerektirdiği için okunmaz.
- Arama, olaya eklenen parametrelerde yapılır; sistemin açıklama metninde yapılmaz.
- Sürücünün üreticisi, bu bilgisayardaki aynı adlı dosyadan alınır. Bu yüzden başka bir bilgisayarın dökümünü incelerken üretici bilgisi bulunmayabilir.
- Sistem iletileri Windows'un görüntüleme dilindedir. Başka bir bilgisayardan gelen bir dosyayı açtığınızda, ilgili program bu bilgisayarda yüklü değilse açıklamalar eksik olabilir.
- Windows en eski kayıtların üzerine yazar; bu yüzden ne kadar geriye bakabileceğiniz günlüklerin boyut sınırına bağlıdır. Ayarlar sayfası şu anki sınırı ve nasıl artırılacağını gösterir.

## Katkıda bulunma

Klio'nun nasıl derlendiği, kodun nasıl düzenlendiği ve yeni sürümün nasıl yayımlandığı [CONTRIBUTING.md](../../CONTRIBUTING.md) dosyasında anlatılır (Çince).

## Lisans

[MIT](../../LICENSE). Üçüncü taraf bileşenlerin kendi lisansları vardır; listesi indirdiğiniz arşivdedir (`THIRD-PARTY-LICENSES.html`).
