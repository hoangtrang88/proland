# ProLand

Website giới thiệu nhà và đất. Nội dung listing đọc từ JSON trong `data/properties/`; ảnh công khai đặt trong `public/images/`. PostgreSQL/Supabase chưa được kết nối ở khung ban đầu.

## Công nghệ và cấu trúc

- **Rust + Axum:** một server phục vụ frontend, API danh sách/chi tiết và endpoint biểu mẫu.
- **HTML/CSS/JavaScript thuần:** không cần Node.js hay bước build frontend.
- **JSON:** là nguồn dữ liệu listing; tin `draft` và `is_sample: true` bị loại khỏi API công khai.
- **Giao diện:** có danh sách, trang chi tiết, tìm theo tiêu đề/khu vực và lọc loại/trạng thái; hiển thị giá, diện tích và ảnh đã duyệt.
- **Docker:** cùng image có thể chạy trên Render hoặc máy chủ tự thuê.

Các file chính:

```text
Cargo.toml          Cấu hình Rust
src/main.rs         API và web server
public/             Giao diện trình duyệt
data/properties/    JSON bất động sản
Dockerfile          Build image để tự host/triển khai
```

## Yêu cầu

- Rust stable và Cargo: cài bằng hướng dẫn chính thức tại [rustup.rs](https://rustup.rs/), sau đó mở lại PowerShell.
- Hoặc Docker Desktop nếu muốn build/chạy bằng container.

Không cần cài Node.js. Chưa cần `DATABASE_URL` để chạy listing; biến này được đọc tùy chọn để sẵn sàng cho giai đoạn tích hợp Supabase. Không nhập URL database thật cho tới khi backend database được triển khai.

## Chạy trên máy Windows

Trong PowerShell tại thư mục dự án:

```powershell
$env:PORT = "3000"
cargo run
```

Mở `http://localhost:3000`. Dừng server bằng `Ctrl+C`.

Kiểm tra trước khi chia sẻ thay đổi:

```powershell
cargo fmt --check
cargo test
cargo build --release
```

## Chạy bằng Docker

Đảm bảo Docker Desktop đang chạy:

```powershell
docker build -t proland .
docker run --rm --name proland-local -p 8080:10000 -e PORT=10000 proland
```

Mở `http://localhost:8080`. Lệnh `docker run` chạy ở foreground; dừng bằng `Ctrl+C`. `Dockerfile` chỉ đóng gói mã ứng dụng, JSON listing và `public/`; tư liệu trong `docs/data-samples/` không được đưa vào image.

### Chạy lại sau khi xóa container hoặc image trong Docker Desktop

Xóa container/image không xóa mã nguồn trong thư mục dự án. Mở PowerShell tại thư mục có `Dockerfile`, đảm bảo Docker Desktop đang chạy, rồi chạy lại:

```powershell
docker build -t proland .
docker run --rm --name proland-local -p 8080:10000 -e PORT=10000 proland
```

Nếu container tên `proland-local` vẫn còn chạy từ lần trước, dừng nó trước bằng `docker stop proland-local`. Không cần tạo volume; bản khung này không lưu dữ liệu bền vững vào Docker volume. `docker build` tự chạy `cargo fmt --check`, 5 Rust unit tests và release build trong builder image.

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

Với JSON mẫu hiện có, kết quả mong đợi:

- Trang `/` trả `HTTP/1.1 200 OK` và có trang tiếng Việt “ProLand - Nhà và đất”.
- `/api/properties` trả `200 OK` và `[]`, vì các JSON mẫu đang ở trạng thái `draft`/`is_sample`.
- `/api/properties/dat-mau-001` trả `404 Not Found`, vì tin nháp không được công khai.
- `docker ps` hiển thị `proland-local` khi đang chạy; `docker logs proland-local` có dòng cho biết server lắng nghe ở `0.0.0.0:10000`.

Có thể kiểm tra biểu mẫu mà không gửi dữ liệu thật:

```powershell
$body = @{
    contact_method = "phone"
    contact_value = "test"
    message = "test"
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

Kết quả mong đợi hiện tại là `HTTP status: 503` (Service Unavailable). Đây là chủ ý; chưa tích hợp Supabase nên thông tin không được lưu. Biểu mẫu trên trang cũng hiển thị thông báo này. Chỉ dùng dữ liệu thử như trên, không gửi thông tin khách hàng thật. Khi hoàn tất kiểm tra, nhấn `Ctrl+C` hoặc chạy `docker stop proland-local`.

Nếu `docker build` lỗi, đọc dòng lỗi đầu tiên có nhãn `ERROR` và các dòng ngay phía trên; nếu trang không mở được, kiểm tra `docker ps` và `docker logs proland-local`. Cổng `8080` trên máy phải chưa được chương trình khác sử dụng.

## Phạm vi khung hiện tại

- `GET /api/properties` trả về tin đã công khai.
- `GET /api/properties/{id}` trả chi tiết tin đã công khai.
- JSON lỗi, thiếu trường bắt buộc, mã tin sai định dạng hoặc trùng mã bị bỏ qua; danh sách vẫn hoạt động và giao diện báo có dữ liệu cần kiểm tra.
- `POST /api/contact` kiểm tra đầu vào cơ bản nhưng trả `503` cho tới khi tích hợp lưu vào Supabase. Form không báo thành công giả và không lưu thông tin.
- Hai JSON trong `data/properties/` là ví dụ nháp, được kiểm thử để xác nhận loader đọc được nhưng không xuất hiện công khai. Chưa có dữ liệu bất động sản thật hoặc kênh liên lạc thật.

Hướng dẫn triển khai Render/Supabase và các giới hạn của gói miễn phí ở [plan/06-trien-khai-render-supabase.md](plan/06-trien-khai-render-supabase.md). Quy tắc nhập listing ở [data/README.md](data/README.md).
