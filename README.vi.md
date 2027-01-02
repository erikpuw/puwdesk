<p align="center">
  <img src="assets/icon.png" width="112" alt="Biểu tượng puwdesk">
</p>

<h1 align="center">puwdesk</h1>

<p align="center"><b>Hình nền động cho Windows, có sẵn khu vườn nổi trên mây, Cầu Vàng ở Bà Nà Hills và hòn đảo câu cá.</b></p>

<p align="center">
  Dùng theme Đảo nổi, Bà Nà Hills hay Câu cá, hoặc lấy video và ảnh của bạn làm hình nền.<br>
  Viết bằng Rust, tự tạm dừng khi bạn chơi game hay mở cửa sổ toàn màn hình.
</p>

<p align="center"><b>Tiếng Việt</b> · <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.th.md">ไทย</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ru.md">Русский</a> · <a href="README.fr.md">Français</a> · <a href="https://github.com/erikpuw/puwdesk/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwdesk?label=B%E1%BA%A3n%20m%E1%BB%9Bi%20nh%E1%BA%A5t" alt="Bản mới nhất" valign="middle"></a></p>

> **Chỉ tải từ nguồn của tác giả.** puwdesk chỉ phát hành tại [github.com/erikpuw/puwdesk](https://github.com/erikpuw/puwdesk). Bản tải từ nơi khác có thể đã bị chỉnh sửa.

<table>
  <tr>
    <td width="33%"><img src="docs/images/floating-garden.jpg" alt="Cây cổ thụ và ao nhỏ trên hòn đảo nổi giữa mây"></td>
    <td width="33%"><img src="docs/images/ba-na-hills.jpg" alt="Đôi bàn tay đá nâng Cầu Vàng trên thung lũng, đèn dọc cầu đã bật"></td>
    <td width="33%"><img src="docs/images/fishing-island.jpg" alt="Ông lão ngồi câu ở đầu cầu, phía sau là nhà, vườn rau và ao cá"></td>
  </tr>
  <tr>
    <td align="center">Đảo nổi buổi trưa</td>
    <td align="center">Bà Nà Hills lúc chập tối</td>
    <td align="center">Câu cá, đúng lúc cá cắn câu</td>
  </tr>
</table>

## Tính năng

| Tính năng | Làm gì |
|---|---|
| **Đảo nổi** | Khu vườn trên mây có ngày và đêm theo giờ máy, thời tiết tự đổi. Bấm vào chim, chọc ong hay rung cây đều có phản ứng. |
| **Bà Nà Hills – Cầu Vàng** | Cây cầu nằm trên đôi bàn tay đá, giữa núi rừng Đà Nẵng. Ánh sáng và thời tiết đổi theo từng buổi, chập tối thì đèn dọc cầu bật lên. |
| **Câu cá** | Ông lão câu cá, làm vườn và nuôi cá trong ao bên bờ biển. Bấm vào thứ gì trên đảo thì ông đi tới làm việc đó. Bên trái là mặt biển trống để chừa chỗ cho icon desktop. |
| **Video** | Phát lặp file MP4 hoặc MKV. Mặc định tắt tiếng, có thể bật ở mục Video. |
| **Hình nền** | Dùng file JPG hoặc PNG. Có bốn kiểu hiển thị: Fill, Fit, Stretch và Center. Lần đầu mở puwdesk đã có sẵn một bức tranh Sài Gòn trong danh sách. |
| **Danh sách** | Thêm từng file hoặc cả thư mục, có ảnh xem trước. File trùng nội dung tự được bỏ qua. |
| **Tự tạm dừng** | Hình nền động dừng khi có cửa sổ phóng to, toàn màn hình hay game, và chạy tiếp ngay khi bạn quay lại. Khi khóa máy hay tắt màn hình thì hình nền giải phóng luôn bộ nhớ. |
| **Mười một ngôn ngữ** | Tiếng Việt, Anh, Trung giản thể, Hàn, Nhật, Thái, Tây Ban Nha, Bồ Đào Nha, Đức, Nga và Pháp, đổi ngay trong cài đặt. |

## Cài đặt

Tải bộ cài ở [Releases](https://github.com/erikpuw/puwdesk/releases/latest) rồi mở lên. Cần Windows 10 hoặc 11 bản 64-bit.

Bộ cài chưa có chữ ký số nên Windows SmartScreen có thể cảnh báo. Muốn gỡ, vào Settings → Apps; các tùy chọn của bạn được giữ lại.

## Cách dùng

Nhấp phải vào icon puwdesk ở khay hệ thống để mở cài đặt hoặc thoát.

Chọn mục Video hoặc Hình nền, bấm nút thêm file hay "Thêm thư mục...", rồi bấm vào ảnh xem trước để đổi hình nền. Đảo nổi, Bà Nà Hills và Câu cá nằm ở mục Theme, cuộn xuống để xem hết. Ngôn ngữ và chạy cùng Windows nằm ở mục Chung.

<p align="center"><img src="docs/images/settings-vi.png" width="560" alt="Cửa sổ cài đặt của puwdesk ở mục Hình nền, có sẵn tranh Sài Gòn trong danh sách"></p>

Vài điều nên biết:

- puwdesk chỉ nhớ vị trí file. Nếu bạn chuyển file đi chỗ khác thì cần thêm lại.
- "Thêm thư mục..." không tìm trong thư mục con.
- "Bỏ khỏi danh sách" không xóa file gốc.
- Nếu video không phát được, hãy thử bản H.264. Windows N cần cài thêm Media Feature Pack.
- Hình nền video dùng nhiều hay ít RAM tùy vào chất lượng video bạn chọn.

## Đảo nổi

Ban ngày có chim, bướm và ong, ban đêm có đom đóm và sao băng. Trời lúc quang, lúc gió, lúc mưa hay giông, tất cả tự chạy trên máy và không cần mạng.

Rung cây có thể làm rơi một trong 100 món đồ để bạn kéo hoặc ném, trong đó có vài món đùa dành cho người lớn. Nếu thấy cảnh chuyển động nhiều quá, bật Giảm chuyển động cạnh Đảo nổi ở mục Theme.

Muốn giữ một buổi trong ngày hay một kiểu thời tiết, chọn ở ô Thời gian và Thời tiết cạnh Đảo nổi trong mục Theme.

Nhạc nền và Âm thanh cũng nằm ở đó, mặc định tắt. Âm thanh đi theo thời tiết và chỗ bạn bấm: gió, mưa, sấm, ban ngày có chim, ban đêm có dế. Khi game hay ứng dụng che kín desktop thì tiếng tự dừng.

## Bà Nà Hills – Cầu Vàng

Đôi bàn tay đá nâng cây cầu trên rừng. Mây trôi qua thung lũng, cây lá đung đưa theo gió. Cảnh đi theo giờ máy: bình minh, trưa, hoàng hôn, rồi đêm có sao, đèn phố dưới thung lũng và đèn dọc cầu.

Trời lúc quang, lúc sương mù, lúc mưa hay bão. Sương mù che núi ở xa, cây cầu vẫn thấy rõ. Bão thì có chớp.

Đưa chuột qua lại thì núi xa nghiêng theo một chút. Không thích thì tắt "Cảnh xa nghiêng theo chuột" cạnh theme này.

Theme có ô Thời gian, Thời tiết, Nhạc nền, Âm thanh và Giảm chuyển động riêng. Nhạc và âm thanh mặc định tắt.

## Câu cá

Ban ngày khi bật "Ông lão tự làm việc" ở mục Theme, ông tự lo việc trên đảo: hái rồi gieo lại luống rau, rung cây lấy quả chín, tưới nước cho luống rau và cây đang lớn khi trời không mưa, cho gà chó mèo ăn và chăm ao cá. Xong việc ông ra cầu câu từng đợt rồi biết nghỉ, đi dạo quanh sân hay về nhà uống trà chứ không ngồi câu mãi. Bấm vào cầu câu, luống rau, cây ăn quả hay ao cá thì ông làm việc đó trước. Khi tắt "Ông lão tự làm việc", ông về nhà nghỉ hẳn; bạn tự bấm vào các chỗ trên đảo để chăm cây, hái trái, cho thú ăn hoặc câu cá ngay mà không cần ông ra ngoài. Hai sạp nhỏ gần bãi cát mở bảng cá và bảng rau củ quả, puwdesk nhớ những gì ông đã câu và hái được.

Trên đảo có năm loại cây ăn quả: xoài, cam, mận, bưởi và vú sữa. Sau nhà có mấy bụi tre, gà kiếm ăn trên bãi cỏ, vịt bơi trong ao. Chuồng gà nằm cạnh nhà, chuồng vịt nằm cạnh ao. Trời tối hay đổ mưa thì gà vịt vào chuồng, sáng ra hoặc tạnh mưa mới ra lại. Sáng nào hai chuồng cũng có trứng, bạn bấm vào chuồng để thu hoặc để ông lão đi thu.

Quanh sân có một con chó và một con mèo đi dạo. Bấm vào gà, chó, mèo hay chén ăn là bạn cho chúng ăn được. Chúng ăn ngày hai bữa, sáng và chiều. Vừa ăn no mà bấm nữa chúng cũng không ăn thêm. Trời tối hay đổ mưa thì chúng chạy về hiên nhà núp, sáng và tạnh mới ra. Cua từ biển bò lên bãi cát một lúc rồi lại xuống nước. Ông lão đi ngang thì gà, chó, mèo tự né sang bên.

Đảo chạy theo giờ máy. Bóng đổ xoay và dài ngắn theo mặt trời, ban đêm thì theo mặt trăng. Buổi tối ông về nhà, ống khói có khói nấu cơm. Đêm ông ngủ, lúc có bão ông trú trong nhà. Những lúc ông nghỉ đó, bạn bấm vào đảo để tự làm thay: chăm luống rau, hái trái, cho thú ăn, hoặc quăng cần tự câu cá rồi bấm kéo khi cá cắn. Trời mưa thường ông vẫn ra làm.

Muốn giữ một buổi trong ngày hay một kiểu thời tiết, chọn ở ô Thời gian và Thời tiết cạnh Câu cá. Cây vẫn lớn theo giờ thật.

Câu cá có Nhạc nền và Âm thanh riêng, cũng mặc định tắt. Bật lên thì nghe sóng biển, mưa gió, tiếng chân ông lão, tiếng cửa, quăng câu, cá quẫy và hái rau quả.

Cảnh chạy 30 hình mỗi giây cho nhẹ máy. Tùy chọn Giảm chuyển động riêng của đảo nằm cạnh nó ở mục Theme.

## Theme được dựng thế nào

Theme Câu cá được dựng bằng puw3D-engine, bộ dựng hình 3D tự phát triển. Các theme sau này cũng sẽ dựng bằng nó.

Bộ dựng này không nằm trong puwdesk hay repo này. puwdesk chỉ hiện hình đã dựng xong nên bạn không phải cài hay bật thêm gì.

## Build

Cần Rust (MSVC) và Microsoft C++ Build Tools.

```powershell
cargo test --locked
cargo build --release --locked
```

Tranh của các theme không có trong repo, nên bản tự build chỉ dùng được video và ảnh. Xem thêm [nội dung đưa lên GitHub](docs/github-content.md).

## Lời cảm ơn

Cảm ơn [hamim7xa-eng](https://github.com/hamim7xa-eng) đã dịch trang [nội dung đưa lên GitHub](docs/github-content.en.md) sang tiếng Anh.

## Đóng góp

Cảm ơn tất cả mọi người đã góp sức cho puwdesk.

<a href="https://github.com/erikpuw/puwdesk/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=erikpuw/puwdesk" alt="Contributors" />
</a>

## Giấy phép

Mã nguồn theo giấy phép [MIT](LICENSE). Giấy phép của các thư viện dùng kèm nằm trong [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
