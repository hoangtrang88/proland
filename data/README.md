# Chuẩn bị dữ liệu bất động sản

## Nhận xét về dữ liệu nguồn

`docs/data-samples/` có một thư mục ảnh nhà và một thư mục tư liệu lô đất. Đây là nguồn để chủ sở hữu tham khảo, không phải thư mục để website đọc trực tiếp:

- Mẫu nhà có ảnh mặt tiền/khu vực và ảnh quét giấy tờ nhà đất. Giấy tờ chứa thông tin nhận dạng, chữ ký/con dấu và chi tiết thửa; một số ảnh chụp còn có chữ tọa độ/vị trí hiển thị trực tiếp trên ảnh.
- Mẫu đất có ảnh hiện trạng, sơ đồ thửa, ảnh chụp ứng dụng bản đồ/đường đi, ghi chú lân cận và ảnh tài liệu pháp lý có thông tin lịch sử thế chấp. Các nguồn này có thể lộ vị trí chính xác, thông tin của bên thứ ba hoặc nội dung pháp lý/tài chính.
- Ghi chú bản đồ còn có đường dẫn vị trí và khoảng cách tới một địa điểm. Những dữ kiện vị trí/khoảng cách cần được chủ sở hữu xác nhận và cho phép công khai trước khi dùng trong tin đăng.

Kết luận: chỉ trích xuất các dữ kiện cần thiết sau khi đối chiếu và được phép công khai. Không đưa ảnh giấy chứng nhận, giấy tờ cá nhân, sơ đồ thửa có thể nhận diện chính xác, lịch sử vay/thế chấp, ghi chú riêng, URL ghim vị trí hoặc nội dung chưa xác minh lên website. Mẫu trong `data/examples/` dùng dữ liệu hư cấu, không chép số liệu từ nguồn.

Thư mục `docs/data-samples/` đã được thêm vào `.gitignore` để hạn chế vô tình đưa tư liệu nguồn lên GitHub. Giữ bản gốc ở nơi an toàn; `.gitignore` không thay thế sao lưu hay kiểm soát quyền truy cập.

## Cấu trúc thư mục

```text
data/
  README.md
  examples/
    land-property.example.json
  properties/
    <id>.json
public/
  images/
    README.md
    <id>/          # Tạo khi có ảnh đã duyệt
docs/
  data-samples/    # Tư liệu nguồn nội bộ, không đưa vào website/Git
```

Mỗi bất động sản có một JSON trực tiếp trong `data/properties/`. Không đặt ảnh trong thư mục con của `data/properties/`: Docker chỉ đóng gói JSON ở cấp này và bỏ qua thư mục con. Ảnh đã duyệt phải đặt trong `public/images/<id>/`, dùng đường dẫn web như `/images/<id>/cover.webp` trong JSON, không dùng đường dẫn ổ đĩa Windows. `images` được để rỗng trong mẫu để tránh ảnh chưa duyệt bị đăng nhầm.

Website chỉ đọc JSON trực tiếp trong `data/properties/`; không đọc dữ liệu từ `docs/data-samples/`. JSON sai cấu trúc, thiếu trường bắt buộc, có mã tin sai định dạng hoặc trùng mã sẽ bị bỏ qua. Ảnh trong JSON phải có đường dẫn `/images/<id>/...`, trỏ tới file tồn tại trong `public/images/<id>/` và có văn bản `alt`.

## Ý nghĩa trường dữ liệu

- `id`: mã duy nhất, chữ thường không dấu, dùng làm tên thư mục ảnh.
- `title`, `description`, `highlights`: nội dung quảng cáo đã được kiểm tra và cho phép công khai.
- `type`: `land` hoặc `house`.
- `status`: `draft` (ẩn, chưa duyệt), `available`, `reserved` hoặc `sold`. Website chỉ hiển thị ba trạng thái sau `draft`.
- `is_sample`: true với dữ liệu hư cấu; website phải loại bỏ dữ liệu mẫu khỏi mọi trang công khai.
- `price_vnd`: giá bằng đồng Việt Nam; dùng `null` nếu chưa công bố giá, không dùng số 0 để biểu thị chưa biết.
- `land_area_m2`: diện tích thửa đất. Với nhà ở, đây là diện tích thửa; diện tích sàn ghi riêng trong `house_details`.
- `location.public_label`: khu vực ở mức được phép công khai. `map_url` để `null` cho tới khi chủ sở hữu xác nhận có thể chia sẻ vị trí ghim.
- `land_details`: ngoài `frontage_m` và `depth_m`, có thể khai báo `road_width_m`, `residential_area_m2`, `orientation` và `nearby_places` (mỗi tiện ích có `name`, `distance_km`). Chỉ ghi số liệu đã xác minh; diện tích đất ở không được lớn hơn tổng diện tích thửa. Đơn giá/m² được giao diện tính từ giá và diện tích, không cần lưu lặp.
- `house_details`: thông số riêng của nhà, như số tầng, phòng ngủ, phòng tắm và diện tích sàn; chỉ điền dữ kiện đã xác minh.
- `seller_contact`: thông tin người bán có thể công khai, gồm các kênh tùy chọn `phone`, `zalo`, `viber`, `whatsapp` và `facebook_messenger`. `phone`, `zalo`, `viber` và `whatsapp` nhận số điện thoại; với WhatsApp cần nhập cả mã quốc gia. `facebook_messenger` nhận tên tài khoản. Để `null` hoặc bỏ qua kênh chưa có. Giao diện chỉ hiển thị các kênh có thông tin và tạo liên kết gọi/mở ứng dụng. Không dùng tài khoản giả hoặc thông tin chưa được người bán cho phép công khai.
- `legal_summary`: thông tin pháp lý ngắn gọn, có căn cứ và được phép công khai; không ghi số giấy chứng nhận, thông tin chủ sở hữu hoặc lịch sử giao dịch.
- `images`: danh sách ảnh đã duyệt, mỗi ảnh có `src`, `alt` và cờ `cover`. Không đưa giấy tờ pháp lý hoặc bản đồ nội bộ vào đây.

## Mẫu cấu trúc đất

`examples/land-property.example.json` là mẫu hư cấu để tham khảo cấu trúc. Website chỉ quét `data/properties/`, Docker cũng loại `data/examples/` khỏi build context; mẫu này không được đọc hoặc công khai.

Các trường `map_url`, `legal_summary` và `images` để `null`/mảng rỗng có chủ ý. Không tạo URL bản đồ, thông tin pháp lý hoặc ảnh giả để lấp chỗ trống. Chỉ thêm chúng khi đã xác minh và được phép công khai.

## Cách tạo tin thật

1. Tạo file mới bằng cách sao chép mẫu phù hợp, không sửa file ví dụ hoặc tin nháp để biến chúng thành tin thật. Ví dụ trong PowerShell:

   ```powershell
   Copy-Item data/examples/land-property.example.json data/properties/dat-moi-001.json
   ```

2. Thay **toàn bộ** dữ liệu giả trong file mới bằng thông tin đã kiểm chứng và được phép công khai: mã tin duy nhất, tiêu đề, loại, trạng thái, giá VND hoặc `null`, diện tích thửa, khu vực công khai, mô tả, điểm nổi bật và chi tiết đúng loại tài sản. Với đất, có thể ghi hướng, mặt tiền, đường vào, diện tích đất ở và tiện ích lân cận cùng khoảng cách đã kiểm chứng. Không giữ lại dữ liệu minh họa. Khi chưa xác minh hoặc chưa được phép công khai, để `status: "draft"` và không đoán.
3. Chỉ sau khi kiểm chứng nội dung và quyền công khai, đặt `is_sample` thành `false` và `status` thành `available`, `reserved` hoặc `sold`. Giữ nguyên đủ các trường theo cấu trúc mẫu; diện tích thửa phải là số dương, khu vực và mô tả không được để trống.
4. Chọn ảnh quảng cáo được phép sử dụng. Kiểm tra ảnh không chứa người/biển số/địa chỉ/giấy tờ không cần thiết, chữ tọa độ dán trên ảnh hoặc metadata định vị (EXIF). Xóa metadata định vị và che/cắt thông tin nhạy cảm trước khi đưa ảnh đã duyệt vào `public/images/<id>/`.
5. Thêm đường dẫn ảnh `/images/<id>/<tên-ảnh>` và `alt` mô tả nội dung. Đặt `cover: true` cho duy nhất ảnh bìa nếu có. Không thêm URL bên ngoài hoặc ảnh từ thư mục tư liệu nội bộ.
6. Đọc lại JSON, kiểm tra ảnh và xem thử tin trên website trước khi công khai. Dữ liệu sai hoặc trùng mã sẽ bị bỏ qua; website hiển thị thông báo kiểm tra dữ liệu. Không đưa thư mục `docs/data-samples/` vào Git, Docker build context hoặc thư mục public.

Các giá trị trong JSON mẫu đều là số liệu minh họa, không mô tả tài sản có thật và không dùng để định giá.
