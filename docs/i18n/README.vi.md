<div align="center">

[简体中文](../../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português (Brasil)](README.pt-BR.md) · [Polski](README.pl.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [Türkçe](README.tr.md) · **Tiếng Việt** · [Bahasa Indonesia](README.id.md) · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**Đọc hiểu nhật ký sự kiện của Windows**

Màn hình xanh, tắt máy đột ngột và chương trình bị sập cùng nằm trên một dòng thời gian, kèm lời giải thích dễ hiểu về những gì đã xảy ra.

[![Kiểm tra tự động](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![Windows 10 và 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![Giấy phép MIT](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[Tải xuống](#download) · [Cách dùng](#usage) · [Dump màn hình xanh](#dumps) · [Dành cho agent AI](#agents) · [Đóng góp](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="Cửa sổ chính của Klio: phía trên là dòng thời gian với sáu loại vấn đề, bên trái là danh sách vấn đề, bên phải giải thích một lần màn hình xanh và chỉ ra driver rất có thể đã gây ra nó">
</picture>

<sub>Ảnh chụp màn hình dùng giao diện tiếng Anh. Các chương trình, driver và công ty trong ảnh đều là hư cấu.</sub>

</div>

## Klio làm được gì

- **Cho thấy việc gì xảy ra khi nào**: sáu loại vấn đề nằm trên cùng một dòng thời gian, nên bạn thấy ngay quanh lúc màn hình xanh còn có gì trục trặc.
- **Cho biết trước đó đã thay đổi gì**: các bản cập nhật, driver và phần mềm đã cài cũng nằm trên dòng thời gian, và phần giải thích của mỗi vấn đề liệt kê những gì đã cài trong ba ngày trước đó. Klio chỉ nói cái nào xảy ra trước, không nói đó là nguyên nhân.
- **Giải thích nguyên nhân**: với mỗi vấn đề, Klio cho biết điều gì đã xảy ra, nguyên nhân có thể, căn cứ trong nhật ký và việc nên làm tiếp theo. Điều gì nhật ký không chứng minh được thì Klio không kết luận.
- **Phân tích dump màn hình xanh**: tìm đúng tệp dump, chỉ ra driver đáng ngờ và nói rõ mức độ chắc chắn.
- **Cho biết điều gì có thể bỏ qua**: nhiều “lỗi” thực ra vô hại. Với những lỗi Klio nhận ra, Klio nói rõ bạn có thể bỏ qua hay không.
- **Dùng được với agent AI**: qua MCP, agent có thể đọc cùng những chẩn đoán đó và các bản ghi gốc.
- **Hỗ trợ 20 ngôn ngữ**: giao diện và chẩn đoán đều đã được dịch, mặc định theo ngôn ngữ hiển thị của Windows.

Klio hiện vẫn là bản thử nghiệm. Klio chỉ đọc nhật ký sự kiện và dump màn hình xanh, không sửa hay xóa bản ghi nào và không kết nối mạng.

## <a id="download"></a>Tải xuống

Tải `klio-v<phiên bản>-windows-x64.zip` từ [Releases](https://github.com/matsuokajuri/klio/releases), giải nén rồi chạy `klio.exe`. Không cần cài đặt. Klio chạy trên Windows 10 và 11 bản 64 bit.

Chương trình không có chữ ký số, nên lần đầu chạy, Windows có thể hiện thông báo SmartScreen “Windows đã bảo vệ PC của bạn” (Windows protected your PC). Hãy chắc chắn rằng tệp được tải từ trang ở trên, rồi chọn “Thông tin thêm” (More info) > “Vẫn chạy” (Run anyway). Nếu Kiểm soát Ứng dụng Thông minh (Smart App Control) của Windows 11 đang bật, tính năng này có thể chặn hẳn các chương trình không có chữ ký; khi đó chỉ còn cách [tự biên dịch Klio](../../CONTRIBUTING.md#编译和运行) (hướng dẫn bằng tiếng Trung).

Để kiểm tra tệp tải về có nguyên vẹn không, hãy tính mã SHA-256 của tệp rồi so với tệp `.sha256` trên cùng trang đó:

```powershell
Get-FileHash klio-v0.3.0-windows-x64.zip
```

## <a id="usage"></a>Cách dùng

Từ trên xuống dưới, cửa sổ đi theo đúng trình tự tìm nguyên nhân của một vấn đề:

1. **Thanh trên cùng** quyết định bạn xem gì: nhật ký của máy này hay một tệp `.evtx`, từ khóa tìm kiếm và khoảng thời gian. Biểu tượng bánh răng bên phải mở phần cài đặt.
2. **Dòng thời gian** xếp sáu loại vấn đề thành từng hàng trên cùng một trục thời gian, nên bạn thấy ngay những gì xảy ra cùng lúc.
   - Kéo chọn một đoạn hoặc cuộn chuột để phóng to, dùng Shift + cuộn chuột để di chuyển sang trái hoặc phải.
   - Hiệu ứng chuyển động đi theo công tắc “Hiệu ứng hoạt hình” (Animation effects) của Windows (Cài đặt > Trợ năng > Hiệu ứng trực quan). Bạn cũng có thể chỉ tắt riêng cho Klio trong phần cài đặt của Klio.
   - Bấm vào một dấu để mở vấn đề đó, hoặc bấm vào tên đầu hàng để chỉ xem loại đó.
   - Vùng gạch chéo là khoảng thời gian mà nhật ký không còn lưu, không có nghĩa là lúc đó không có vấn đề. Thanh màu đỏ là khoảng từ lúc máy dừng đến lúc máy được bật lại.
   - Hàng dưới cùng là thay đổi hệ thống: các bản cập nhật, driver và phần mềm đã cài, cùng phần mềm đã gỡ. Bấm vào tên hàng để liệt kê tất cả ở bên trái. Phần mềm không dùng gói MSI thường không để lại gì trong nhật ký, nên danh sách có thể chưa đủ.
3. **Danh sách bên trái** hiển thị “Vấn đề” hoặc “Tất cả bản ghi”. Hai danh sách dùng chung một mục đang chọn, nên bạn có thể chuyển qua lại để đối chiếu.
4. **Khung đọc** giải thích điều gì đã xảy ra, nguyên nhân có thể và căn cứ, bên dưới là các bản ghi gốc trước và sau đó. Bấm vào một bản ghi để đọc nguyên văn từ hệ thống ngay tại chỗ.

Nhật ký của máy này tự động cập nhật khi có bản ghi mới.

Khi bạn chọn trong “Tất cả bản ghi” một bản ghi mà Klio nhận ra, Klio cho biết bản ghi đó có nghĩa gì và có thể bỏ qua hay không:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="Trang tất cả bản ghi: một cảnh báo DistributedCOM đang được chọn, bên phải cho biết cảnh báo này thường có thể bỏ qua, bên dưới là các bản ghi trước và sau cùng nguyên văn từ hệ thống">
</picture>

## <a id="dumps"></a>Dump màn hình xanh

Khi bạn chọn một lần màn hình xanh, Klio dựa vào thời gian để tìm đúng tệp dump, xem lệnh gây lỗi nằm trong driver nào và nói rõ mức độ chắc chắn:

- Nếu lệnh nằm ngay trong một driver, hoặc hệ thống chỉ đích danh driver đó, Klio nói “rất có thể”.
- Nếu driver chỉ xuất hiện trên ngăn xếp của luồng bị lỗi, Klio nói “có thể, chưa thể chắc chắn”.
- Nếu mã đến từ báo cáo phần cứng của CPU hoặc bo mạch chủ, Klio không đổ lỗi cho driver nào.
- Nếu chỉ thấy các thành phần của chính Windows, Klio nói thẳng là không xác định được là driver nào.

Đôi khi chỉ quản trị viên mới xem được thư mục chứa tệp dump. Khi đó bạn có thể chọn “Đọc với quyền quản trị”. Sau khi bạn xác nhận với Windows, một tiến trình Klio tạm thời khác sẽ đọc riêng tệp đó rồi chuyển lại. Bản thân cửa sổ không bao giờ có quyền quản trị.

Bạn cũng có thể mở trực tiếp tệp `.dmp` do người khác gửi. Klio chỉ phân tích dump nhỏ 64 bit (loại nằm trong `C:\Windows\Minidump`). Với dump lớn hơn, Klio chỉ hiển thị mã và các tham số.

## <a id="agents"></a>Dành cho agent AI

`klio.exe --mcp` cung cấp giao diện MCP qua đầu vào và đầu ra chuẩn, hoàn toàn chỉ đọc. Trang cài đặt có sẵn cấu hình để sao chép, tương tự như sau:

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| Công cụ | Trả về |
| --- | --- |
| `get_overview` | Thời gian hiện tại, nhật ký có từ khi nào, số vấn đề của từng loại, các vấn đề xảy ra nhiều nhất và mới nhất |
| `list_incidents` | Các vấn đề theo loại, nội dung chữ và thời gian |
| `get_incident` | Lời giải thích đầy đủ cho một vấn đề: nguyên nhân, lời khuyên, căn cứ, phân tích tệp dump và nguyên văn từ hệ thống |
| `list_changes` | Các bản cập nhật, driver và phần mềm đã cài, cùng phần mềm đã gỡ |
| `search_records` | Các bản ghi gốc khớp với từ khóa tìm kiếm |
| `get_record` | Nguyên văn của một bản ghi, cùng các bản ghi trước và sau nó |

Nội dung nhật ký sẽ được chuyển cho chương trình yêu cầu. Nếu chương trình đó dùng mô hình trên đám mây, nội dung cũng sẽ được gửi lên đám mây. Nếu không muốn vậy, hãy chọn “Không cho phép” trong phần cài đặt; thay đổi có hiệu lực ngay.

## Ngôn ngữ

Klio mặc định theo ngôn ngữ hiển thị của Windows. Bạn cũng có thể chọn một trong các ngôn ngữ dưới đây trong phần cài đặt, giao diện sẽ đổi ngay. Nếu Windows dùng ngôn ngữ không có trong danh sách, Klio dùng tiếng Anh.

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

Chẩn đoán, phân tích tệp dump, báo cáo được sao chép và kết quả qua MCP đều dùng cùng một ngôn ngữ. Khi chọn tiếng Ả Rập, toàn bộ giao diện được lật ngược trái phải.

Bản gốc là tiếng Trung giản thể. Các ngôn ngữ khác, kể cả trang này, do AI dịch và chưa được người bản ngữ kiểm tra. Nếu thấy chỗ nào chưa đúng, mời bạn [sửa bản dịch](../../CONTRIBUTING.md#翻译).

## Phím tắt

| Phím | Tác dụng |
| --- | --- |
| Ctrl+F | Tìm kiếm |
| ↑, ↓ | Di chuyển mục đang chọn, dùng được cả khi đang tìm kiếm |
| Ctrl+1, Ctrl+2 | Vấn đề, Tất cả bản ghi |
| Ctrl+O | Mở nhật ký `.evtx` hoặc tệp dump `.dmp`. Bạn cũng có thể kéo tệp vào cửa sổ |
| Ctrl+C | Sao chép toàn bộ chẩn đoán của vấn đề đang chọn, hoặc nguyên văn của bản ghi đang chọn |
| Esc | Rời phần cài đặt, hoặc lần lượt bỏ tìm kiếm, mục đang chọn, loại vấn đề và phóng to |
| F5 | Đọc lại |
| Ctrl+, | Cài đặt |

## Những hạn chế đã biết

- Trên máy này, Klio đọc nhật ký Hệ thống và Ứng dụng. Từ hai nhật ký nhỏ hơn là `Setup` và `Kernel-PnP/Configuration`, Klio chỉ lấy các bản cập nhật và driver đã cài. Nhật ký Bảo mật cần quyền quản trị nên Klio không đọc.
- Tìm kiếm áp dụng cho các tham số đi kèm sự kiện, không bao gồm phần mô tả của hệ thống.
- Tên hãng làm driver được lấy từ tệp cùng tên trên máy này, nên có thể không có khi bạn phân tích dump của máy khác.
- Nguyên văn từ hệ thống dùng ngôn ngữ hiển thị của Windows. Khi mở tệp từ máy khác, phần mô tả có thể bị thiếu nếu máy này không cài chương trình tương ứng.
- Windows ghi đè lên các bản ghi cũ nhất, nên việc xem lại được bao xa phụ thuộc vào giới hạn dung lượng của nhật ký. Trang cài đặt cho biết giới hạn hiện tại và cách tăng lên.

## Đóng góp

Cách biên dịch Klio, cấu trúc mã nguồn và các bước phát hành được trình bày trong [CONTRIBUTING.md](../../CONTRIBUTING.md) (bằng tiếng Trung).

## Giấy phép

[MIT](../../LICENSE). Các thành phần của bên thứ ba có giấy phép riêng, được liệt kê trong gói tải xuống (`THIRD-PARTY-LICENSES.html`).
