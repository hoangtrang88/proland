# ProLand

Website giới thiệu nhà và đất. Nội dung listing đọc từ JSON trong `data/properties/`; ảnh công khai đặt trong `public/images/`. API nhận yêu cầu liên lạc dùng PostgreSQL; khi chưa cấu hình `DATABASE_URL`, trang tin vẫn chạy nhưng biểu mẫu trả lỗi dịch vụ chưa sẵn sàng.

## Công nghệ và cấu trúc

- **Rust + Axum + SQLx:** một server phục vụ frontend, API danh sách/chi tiết và lưu yêu cầu liên lạc vào PostgreSQL.
- **HTML/CSS/JavaScript thuần:** không cần Node.js hay bước build frontend.
- **JSON:** là nguồn dữ liệu listing; tin `draft` và `is_sample: true` bị loại khỏi API công khai.
- **Giao diện:** có danh sách, trang chi tiết, tìm theo tiêu đề/khu vực và lọc loại/trạng thái; hiển thị giá, diện tích, ảnh đã duyệt và các kênh liên lạc người bán đã cung cấp.
- **Kênh liên lạc:** nút điện thoại và các nền tảng chat đọc cấu hình công khai ở `public/contact-links.json`; để trống thì nút không hoạt động. Chỉ biểu mẫu website được lưu vào PostgreSQL; chat chỉ mở nền tảng tương ứng.
- **Docker:** cùng image có thể chạy trên Render hoặc máy chủ tự thuê.

Các file chính:

```text
Cargo.toml          Cấu hình Rust
src/main.rs         API và web server
public/             Giao diện trình duyệt
  contact-links.json  Tài khoản liên lạc công khai của website
data/properties/    JSON bất động sản
migrations/         Migration PostgreSQL có phiên bản
.env.example        Mẫu cấu hình local, chỉ chứa placeholder
Dockerfile          Build image để tự host/triển khai
```

## Yêu cầu

- Rust stable và Cargo: cài bằng hướng dẫn chính thức tại [rustup.rs](https://rustup.rs/), sau đó mở lại PowerShell.
- Hoặc Docker Desktop nếu muốn build/chạy bằng container.

Không cần cài Node.js. `DATABASE_URL` là tùy chọn để chạy website và xem tin; cần cấu hình để lưu biểu mẫu. Ứng dụng chỉ dùng credential PostgreSQL runtime, không dùng Supabase `service_role` key.

## Chạy trên máy Windows

Trong PowerShell tại thư mục dự án:

```powershell
$env:PORT = "3000"
cargo run
```

Mở `http://localhost:3000`. Dừng server bằng `Ctrl+C`.

Để lưu yêu cầu liên lạc cục bộ, sao chép `.env.example` thành `.env` rồi thay placeholder bằng URI PostgreSQL của **vai trò runtime giới hạn quyền**. `.env` đã được Git bỏ qua và được backend nạp khi khởi động. Không dùng credential migration hoặc `postgres` để chạy website. Nếu chưa cấu hình database, listing vẫn hoạt động nhưng biểu mẫu báo chưa lưu được yêu cầu.

### Tạo bảng dữ liệu lần đầu

Database cần có bảng `public.contact_requests` trước khi API lưu được biểu mẫu. Tạo project Supabase và vai trò `proland_runtime`, sau đó áp dụng migration `migrations/20261214000000_create_contact_requests.sql` bằng credential migration/quản trị:

```powershell
sqlx migrate run
```

Lệnh này chạy tại thư mục dự án với `DATABASE_URL` tạm thời trỏ đến credential migration, không phải URI runtime trong `.env`. Migration tạo bảng cùng các ràng buộc dữ liệu, bật RLS và chỉ cấp quyền `INSERT` cho `proland_runtime`. Xem [hướng dẫn Supabase](docs/huong-dan-supabase.md) để cài SQLx, cấu hình URI migration an toàn và xác minh bảng/quyền; không tự tạo bảng thủ công trong Table Editor vì cấu hình có thể lệch migration.

Kiểm tra trước khi chia sẻ thay đổi:

```powershell
cargo fmt --check
cargo test
cargo build --release
node --test tests/contact-ui.test.mjs
```

Các kênh liên lạc dùng cho toàn website được cấu hình riêng trong `public/contact-links.json`. Thay giá trị rỗng bằng số điện thoại thật cho `phone` và số đã đăng ký Zalo cho `zalo`; nhập số quốc tế kèm mã quốc gia cho `whatsapp` và `viber`. `facebook_messenger` nhận tên tài khoản hoặc URL Facebook/Messenger hợp lệ. `public/contact-links.example.json` có chuỗi mẫu để tham khảo, không phải thông tin tài khoản thật và sẽ không bật nút. Những giá trị cấu hình này là công khai vì được gửi tới trình duyệt; không đặt mật khẩu, key hoặc cấu hình máy chủ vào đây. Khi chạy bằng Docker, tệp này được chép vào image lúc build; sau khi sửa cần build lại image và tạo lại container. Khi chạy `cargo run`, chỉ cần tải lại trang.

Các tin riêng lẻ có thể tiếp tục khai báo `seller_contact` trong JSON bất động sản. Kênh chat chỉ chuyển khách sang ứng dụng/nền tảng tương ứng, nội dung hội thoại không tự động vào PostgreSQL. Biểu mẫu website tại `POST /api/contact` mới là kênh lưu yêu cầu; xem [thông báo quyền riêng tư](public/privacy.html) để biết dữ liệu nào được lưu. Backend giới hạn 5 yêu cầu trong 15 phút cho mỗi địa chỉ kết nối (theo từng tiến trình), giới hạn body ở 12 KiB, xác thực lại dữ liệu và không ghi nội dung yêu cầu hay bí mật vào log. Khi chạy sau proxy hoặc nhiều bản sao, cần cấu hình giới hạn chia sẻ/nhận diện địa chỉ phù hợp tại hạ tầng.

## Chạy bằng Docker

Đảm bảo Docker Desktop đang chạy:

```powershell
docker build -t proland .
docker run --rm --name proland-local -p 8080:10000 -e PORT=10000 proland
```

Mở `http://localhost:8080`. Lệnh `docker run` chạy ở foreground; dừng bằng `Ctrl+C`. `Dockerfile` chỉ đóng gói mã ứng dụng, JSON listing và `public/`; tư liệu trong `docs/data-samples/` không được đưa vào image.

Lệnh trên chỉ chạy website/listing; nếu chưa truyền `DATABASE_URL`, log sẽ báo biểu mẫu chưa thể lưu. Sau khi tạo và điền `.env` bằng URI của role runtime, chạy container với:

```powershell
docker run --rm --name proland-local -p 8080:10000 --env-file .env -e PORT=10000 proland
```

Chạy lệnh từ thư mục dự án. Không cần build lại image khi chỉ thay đổi secret trong `.env`; cần dừng và tạo lại container để Docker nạp giá trị mới. Không đặt `PORT=3000` trong `.env` cho container này vì ứng dụng trong image lắng nghe cổng `10000`.

### Chạy lại sau khi xóa container hoặc image trong Docker Desktop

Xóa container/image không xóa mã nguồn trong thư mục dự án. Mở PowerShell tại thư mục có `Dockerfile`, đảm bảo Docker Desktop đang chạy, rồi chạy lại:

```powershell
docker build -t proland .
docker run --rm --name proland-local -p 8080:10000 -e PORT=10000 proland
```

Nếu container tên `proland-local` vẫn còn chạy từ lần trước, dừng nó trước bằng `docker stop proland-local`. Không cần tạo volume; yêu cầu liên lạc được lưu ở PostgreSQL, không phải filesystem của container. `docker build` tự chạy `cargo fmt --check`, các Rust unit tests và release build trong builder image. `--env-file .env` chỉ truyền secret lúc chạy; không thêm `.env` vào Dockerfile hoặc image.

Để chạy nền thay vì giữ cửa sổ terminal:

```powershell
docker run -d --name proland-local -p 8080:10000 -e PORT=10000 proland
docker ps
docker logs proland-local
```

Dừng và xóa container nền:

```powershell
docker stop proland-local
```

### Kiểm tra ứng dụng đã chạy đúng

Khi container đang chạy, mở `http://localhost:8080` trong trình duyệt. Hoặc mở PowerShell thứ hai và chạy:

```powershell
curl.exe -i http://localhost:8080/
curl.exe -i http://localhost:8080/api/properties
curl.exe -i http://localhost:8080/api/properties/dat-mau-001
```

Với dữ liệu hiện có trong `data/properties/`, kết quả mong đợi:

- Trang `/` trả `HTTP/1.1 200 OK` và có trang tiếng Việt “ProLand - Nhà và đất”.
- `/api/properties` trả `200 OK` cùng các tin hợp lệ đang được công khai; số lượng thay đổi theo JSON trong `data/properties/`.
- Chọn mã tin từ kết quả API để kiểm tra trang chi tiết trả `200`; dùng mã không tồn tại để xác nhận API trả `404 Not Found`.
- `docker ps` hiển thị `proland-local` khi đang chạy; `docker logs proland-local` có dòng cho biết server lắng nghe ở `0.0.0.0:10000`.

Có thể kiểm tra biểu mẫu mà không gửi dữ liệu thật:

```powershell
$body = @{
    contact_method = "phone"
    contact_value = "0900000000"
    message = "Dữ liệu thử nghiệm"
    consent = $true
} | ConvertTo-Json -Compress

try {
    $response = Invoke-WebRequest -Uri "http://localhost:8080/api/contact" -Method Post -ContentType "application/json" -Body $body -UseBasicParsing -ErrorAction Stop
    $statusCode = [int]$response.StatusCode
} catch {
    $statusCode = [int]$_.Exception.Response.StatusCode
}

Write-Output "HTTP status: $statusCode"
```

Kết quả mong đợi là `HTTP status: 201` khi migration và `DATABASE_URL` runtime hợp lệ; nếu chưa cấu hình hoặc database không sẵn sàng, API trả `503` và không báo lưu thành công. Chỉ dùng dữ liệu thử như trên, không gửi thông tin khách hàng thật. Nếu thử với database thật, xóa bản ghi thử sau đó. Khi hoàn tất kiểm tra, nhấn `Ctrl+C` hoặc chạy `docker stop proland-local`.

Nếu `docker build` lỗi, đọc dòng lỗi đầu tiên có nhãn `ERROR` và các dòng ngay phía trên; nếu trang không mở được, kiểm tra `docker ps` và `docker logs proland-local`. Cổng `8080` trên máy phải chưa được chương trình khác sử dụng.

## Phạm vi khung hiện tại

- `GET /api/properties` trả về tin đã công khai.
- `GET /api/properties/{id}` trả chi tiết tin đã công khai.
- Các kênh người bán có thể công khai được khai báo tùy chọn trong `seller_contact`; giao diện hiển thị kênh có dữ liệu ở danh sách và trang chi tiết.
- JSON lỗi, thiếu trường bắt buộc, mã tin sai định dạng hoặc trùng mã bị bỏ qua; danh sách vẫn hoạt động và giao diện báo có dữ liệu cần kiểm tra.
- `POST /api/contact` xác thực dữ liệu, gắn mã tin khi gửi từ trang chi tiết, giới hạn tốc độ/kích thước và ghi yêu cầu vào PostgreSQL bằng truy vấn tham số hóa. Xem [hướng dẫn Supabase và migration tạo bảng](docs/huong-dan-supabase.md) trước khi cấu hình.
- Migration tạo bảng có RLS, chỉ cấp quyền `INSERT` cho vai trò runtime riêng và thu hồi quyền API trực tiếp của `anon`, `authenticated`, `service_role` và `PUBLIC`. Nếu DB không cấu hình hoặc lỗi, API trả 503 mà không báo thành công.
- Tin mẫu/nháp trong `data/properties/` không xuất hiện công khai; unit test dùng fixture hư cấu riêng, không đọc dữ liệu tin người dùng. Kênh liên lạc người bán chỉ hiện khi tin có `seller_contact` hợp lệ.

Hướng dẫn chi tiết triển khai database trên Supabase và cấu hình ProLand ở [docs/huong-dan-supabase.md](docs/huong-dan-supabase.md). Hướng dẫn triển khai Render/Supabase và các giới hạn của gói miễn phí ở [plan/06-trien-khai-render-supabase.md](plan/06-trien-khai-render-supabase.md). Quy tắc nhập listing ở [data/README.md](data/README.md).
