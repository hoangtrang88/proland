# Hướng dẫn triển khai Supabase và cấu hình ProLand

Tài liệu này hướng dẫn cấu hình PostgreSQL trên Supabase để ProLand lưu yêu cầu liên lạc từ khách hàng. Nội dung phù hợp với cấu trúc dự án hiện tại: backend Rust/Axum ghi dữ liệu qua PostgreSQL, frontend gửi biểu mẫu đến API của backend.

> **Quan trọng:** URL dạng `https://<project-ref>.supabase.co/rest/v1/` và publishable key dùng cho Supabase Data API, không phải thông tin kết nối PostgreSQL mà backend ProLand cần. ProLand không cần publishable key hoặc `service_role` key. Không thêm các key đó vào mã nguồn hoặc gửi chúng qua chat.

## 1. Luồng dữ liệu

```text
Trình duyệt khách hàng
        |
        | POST /api/contact (cùng origin với website)
        v
ProLand Rust backend
        |
        | DATABASE_URL của role proland_runtime
        v
Supabase PostgreSQL
        |
        +-- public.contact_requests
```

Trình duyệt không kết nối trực tiếp đến database. Backend kiểm tra dữ liệu, sau đó mới ghi bản ghi vào bảng. Khi database chưa cấu hình hoặc không truy cập được, API trả lỗi thay vì thông báo đã lưu thành công.

## 2. Những thông tin cần chuẩn bị

- Tài khoản Supabase có quyền quản trị project.
- Project Supabase đang hoạt động.
- Một credential quản trị/migration, chỉ dùng để tạo role và chạy migration.
- Một role riêng `proland_runtime` cùng mật khẩu mạnh, chỉ dùng khi chạy website.
- PostgreSQL connection URI được lấy từ Supabase **Connect** cho đúng loại mạng và role.
- Docker Desktop để chạy ứng dụng nếu máy chưa cài Rust/Cargo.

Không gửi mật khẩu database, `DATABASE_URL`, key `service_role` hoặc dữ liệu khách hàng vào chat, issue, mã nguồn, log hay ảnh chụp màn hình. Lưu mật khẩu trong password manager. Nếu `.env` đã tồn tại, không in hoặc chia sẻ nội dung của file đó.

## 3. Tạo hoặc mở project Supabase

Nếu project đã được tạo, bỏ qua phần tạo mới và mở đúng project trong Supabase Dashboard.

1. Đăng nhập tại [Supabase Dashboard](https://supabase.com/dashboard).
2. Tạo project mới nếu cần. Chọn organization, tên project, mật khẩu database mạnh và region phù hợp.
3. Lưu mật khẩu database ban đầu trong password manager; không dùng mật khẩu này cho ứng dụng.
4. Chờ trạng thái project sẵn sàng trước khi chạy SQL hoặc lấy connection URI.
5. Bật xác thực nhiều lớp cho tài khoản quản trị nếu có thể.

### Phân biệt các thông tin Supabase

| Thông tin | Dùng để làm gì | ProLand cần không? |
|---|---|---|
| Project URL, ví dụ `https://<project-ref>.supabase.co` | API/data services của Supabase | Không dùng để kết nối PostgreSQL |
| Publishable key | Gọi Supabase Data API từ ứng dụng client theo quyền được cấp | Không; trình duyệt gọi API của ProLand |
| `service_role` key | Quyền quản trị Data API, có thể bỏ qua RLS | Không; tuyệt đối không đưa vào website |
| PostgreSQL URI (`postgresql://...`) | Kết nối server-side đến PostgreSQL | Có; dùng riêng URI của `proland_runtime` |

Không biến URL REST hoặc publishable key thành `DATABASE_URL`; chúng không tương đương nhau.

## 4. Tạo role runtime có quyền tối thiểu

Website cần quyền ghi yêu cầu nhưng không cần đọc, sửa hoặc xóa chúng. Không chạy ứng dụng bằng role `postgres`, owner hoặc credential migration.

1. Mở đúng project trong Supabase Dashboard.
2. Mở **SQL Editor** (hoặc Database Roles nếu muốn tạo role qua giao diện).
3. Dùng quyền quản trị để tạo role `proland_runtime`. Thay placeholder bằng mật khẩu ngẫu nhiên mạnh. Không chạy lại `CREATE ROLE` nếu role này đã tồn tại; kiểm tra role hiện có trước.

```sql
CREATE ROLE proland_runtime
  LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOBYPASSRLS;

GRANT CONNECT ON DATABASE postgres TO proland_runtime;

ALTER ROLE proland_runtime PASSWORD '<random-generated-password>';
```

Mật khẩu trong câu SQL có thể lưu trong query history/audit log của công cụ quản trị. Nếu điều đó không phù hợp, tạo role và đặt mật khẩu qua công cụ quản lý role của Supabase. Không lưu câu SQL có mật khẩu trong repository.

Nếu role đã tồn tại, không thay đổi thuộc tính hoặc mật khẩu trước khi kiểm tra xem ứng dụng nào đang sử dụng role đó. Đảm bảo role không phải superuser, không có `BYPASSRLS`, không sở hữu bảng yêu cầu và không kế thừa quyền từ role đặc quyền.

## 5. Áp dụng migration tạo bảng

Đây là bước thực sự tạo bảng dữ liệu — tạo project Supabase hoặc đặt `DATABASE_URL` không tự tạo bảng. Bảng cần có là `public.contact_requests`, dùng để lưu yêu cầu liên lạc từ biểu mẫu:

| Cột | Kiểu / quy tắc |
|---|---|
| `id` | `bigint`, khóa chính tự tăng |
| `property_id` | `text`, mã tin bất động sản, có thể để trống |
| `name` | `text`, có thể để trống, tối đa 100 ký tự |
| `contact_method` | `text`, bắt buộc: `phone`, `zalo` hoặc `email` |
| `contact_value` | `text`, bắt buộc, từ 1 đến 200 ký tự sau khi bỏ khoảng trắng đầu/cuối |
| `message` | `text`, bắt buộc, từ 1 đến 2000 ký tự sau khi bỏ khoảng trắng đầu/cuối |
| `consent` | `boolean`, bắt buộc phải là `true` |
| `created_at` | `timestamptz`, mặc định thời điểm tạo |

Migration chính thức là `migrations/20261214000000_create_contact_requests.sql`. Nó tạo bảng và sequence, bật và ép Row Level Security (RLS), thu hồi quyền trực tiếp không cần thiết, rồi chỉ cấp `INSERT` và quyền dùng sequence cho `proland_runtime`. Policy chỉ cho phép lưu bản ghi có `consent = true`. Hãy áp dụng file migration bằng SQLx CLI ở các bước dưới đây, không tạo bảng thủ công trong Table Editor hoặc chạy riêng câu `CREATE TABLE`: làm vậy có thể khiến cấu trúc/quyền khác migration hoặc làm SQLx không quản lý đúng lịch sử.

Chạy migration bằng credential migration/quản trị, không phải bằng `proland_runtime`. Chạy một lần cho mỗi database; SQLx lưu lịch sử migration để không chạy lại migration đã áp dụng.

### 5.1 Chuẩn bị URI migration cục bộ

1. Trong Supabase Dashboard, mở **Connect** và lấy URI PostgreSQL cho credential migration/quản trị.
2. Ưu tiên kiểu kết nối direct cho tác vụ migration nếu mạng của bạn hỗ trợ. Nếu không kết nối được, xem các kiểu pooler mà Dashboard cung cấp và dùng URI đúng nguyên dạng.
3. Tạo file `.env.migrate` ở thư mục gốc dự án, chỉ chứa một dòng:

```text
DATABASE_URL=<URI-migration-lấy-từ-Supabase-Connect>
```

Không dùng dấu `< >` trong giá trị thật. File `.env.migrate` được `.gitignore` loại trừ; vẫn phải giữ file riêng tư và xóa sau khi hoàn tất. Không dán URI vào lệnh shell vì lệnh có thể được lưu trong history.

### 5.2 Chạy SQLx migration trên Windows

Nếu Rust và Cargo đã cài:

```powershell
cargo install sqlx-cli --no-default-features --features postgres,rustls
```

Sau đó, trong PowerShell tại thư mục dự án, nạp URI vào tiến trình hiện tại và chạy migration. Đoạn lệnh không in giá trị URI ra màn hình:

```powershell
$line = Get-Content .env.migrate | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
if (-not $line) { throw 'DATABASE_URL is missing from .env.migrate' }
$env:DATABASE_URL = $line.Substring('DATABASE_URL='.Length)
try {
    sqlx migrate run
    if ($LASTEXITCODE -ne 0) { throw 'SQLx migration failed.' }
} finally {
    Remove-Item Env:DATABASE_URL -ErrorAction SilentlyContinue
    Remove-Variable line -ErrorAction SilentlyContinue
}
```

Nếu máy chưa có `cargo` hoặc `sqlx` nhưng Docker Desktop đang chạy, thực hiện lệnh sau trong thư mục dự án. Lệnh dùng file cục bộ để truyền credential và không thay đổi Dockerfile ứng dụng:

```powershell
docker run --rm --env-file .env.migrate -v "$($PWD.Path):/work" -w /work rust:1-bookworm sh -c "cargo install sqlx-cli --no-default-features --features postgres,rustls && sqlx migrate run"
```

Nếu lệnh thất bại, đọc thông báo lỗi nhưng không sao chép secret vào báo cáo. Không tiếp tục triển khai cho tới khi migration kết thúc thành công.

## 6. Xác minh quyền và RLS

Lấy connection URI riêng của `proland_runtime` trong Supabase **Connect**. Dùng credential này để kiểm tra quyền; không chạy truy vấn chỉ bằng role quản trị rồi kết luận runtime đã được giới hạn.

Trong SQL client có kết nối bằng runtime role, chạy:

```sql
SELECT current_user,
       r.rolsuper,
       r.rolbypassrls,
       t.relrowsecurity,
       t.relforcerowsecurity,
       pg_get_userbyid(t.relowner) AS table_owner,
       has_table_privilege(current_user, t.oid, 'INSERT') AS can_insert,
       has_table_privilege(current_user, t.oid, 'SELECT') AS can_select
FROM pg_roles AS r
JOIN pg_class AS t
  ON t.oid = 'public.contact_requests'::regclass
WHERE r.rolname = current_user;
```

Kết quả mong muốn:

- `current_user` là `proland_runtime`.
- `rolsuper` và `rolbypassrls` là `false`.
- `relrowsecurity` và `relforcerowsecurity` là `true`.
- `table_owner` khác `proland_runtime`.
- `can_insert` là `true`; `can_select` là `false`.

Nếu bất kỳ kết quả nào khác, dừng triển khai và sửa grant/role/policy trước. Không cấp quyền `SELECT` chỉ để tiện xem dữ liệu cho website. Chủ project có thể kiểm tra bản ghi bằng giao diện quản trị Supabase.

## 7. Cấu hình `DATABASE_URL` cho ProLand

1. Mở Supabase **Connect** và chọn URI PostgreSQL cho role `proland_runtime`.
2. Ưu tiên direct connection nếu môi trường chạy ứng dụng hỗ trợ mạng của Supabase. Nếu môi trường không hỗ trợ IPv6, xem lựa chọn pooler trong Dashboard; với ứng dụng chạy lâu dài, chọn kiểu được Supabase hướng dẫn cho trường hợp đó. Không tự đoán host, port, username hoặc sửa URI.
3. Lưu nguyên URI runtime vào `DATABASE_URL` trong file `.env` ở thư mục gốc dự án. Không dùng URI migration hoặc mật khẩu owner. Nếu `.env` đã tồn tại, cập nhật cẩn thận chỉ biến này và không ghi đè các thiết lập khác.
4. URI ví dụ bên dưới chỉ là hình dạng minh họa, không phải giá trị dùng được:

```text
DATABASE_URL=postgresql://proland_runtime:<password>@<host>:<port>/postgres?sslmode=require
```

Supabase Connect cấp URI theo chế độ kết nối đang chọn; hãy ưu tiên giá trị Dashboard cung cấp. Nếu mật khẩu chứa ký tự đặc biệt, phải được mã hóa đúng quy tắc URI. Không đưa URI vào `Cargo.toml`, source code, JavaScript, HTML, Dockerfile, JSON listing hay biến frontend kiểu `VITE_*`/`NEXT_PUBLIC_*`.

`DATABASE_URL` được đọc ở backend khi khởi động. `.env` phải ở thư mục làm việc của ứng dụng và không được commit. `.env.example` là mẫu placeholder, không phải URI thật.

## 8. Chạy ứng dụng tại máy cá nhân

### Rust đã cài

```powershell
$env:PORT = "3000"
cargo run
```

Mở `http://localhost:3000`. Dừng bằng `Ctrl+C`.

### Chạy bằng Docker

Tại thư mục có `Dockerfile` và `.env`:

```powershell
docker build -t proland .
docker run --rm --name proland-local -p 8080:10000 --env-file .env -e PORT=10000 proland
```

Mở `http://localhost:8080`. Dừng bằng `Ctrl+C`. Không thêm `.env` vào image hoặc build arguments; `--env-file` chỉ truyền biến lúc chạy.

## 9. Kiểm tra gửi yêu cầu thử nghiệm

Chỉ gửi dữ liệu giả, không dùng thông tin khách hàng thật. Ví dụ PowerShell:

```powershell
$body = @{
    contact_method = "phone"
    contact_value = "0900000000"
    message = "TEST - yêu cầu thử nghiệm, có thể xóa"
    consent = $true
} | ConvertTo-Json -Compress

try {
    $response = Invoke-WebRequest `
        -Uri "http://localhost:8080/api/contact" `
        -Method Post `
        -ContentType "application/json" `
        -Body $body `
        -UseBasicParsing `
        -ErrorAction Stop
    Write-Output "HTTP status: $([int]$response.StatusCode)"
} catch {
    if ($_.Exception.Response) {
        Write-Output "HTTP status: $([int]$_.Exception.Response.StatusCode)"
    } else {
        throw
    }
}
```

Khi cấu hình đúng, migration đã chạy và database truy cập được, kết quả mong muốn là `201`. Mở Supabase Dashboard → **Table Editor** → schema `public` → bảng `contact_requests`, xác nhận hàng thử nghiệm xuất hiện, sau đó xóa hàng đó.

Nếu `DATABASE_URL` chưa cấu hình hoặc database không sẵn sàng, API trả `503`; đây không phải thành công và dữ liệu không được xác nhận đã lưu. Không gửi biểu mẫu thật cho tới khi thử nghiệm thành công.

## 10. Cấu hình khi triển khai lên hosting

Trên dịch vụ hosting, thêm biến bí mật tên chính xác là `DATABASE_URL`, với URI của `proland_runtime`. Dùng kho Secret/Environment của nhà cung cấp; không commit `.env` và không cấu hình URI migration hay mật khẩu quản trị trên web service.

Nếu triển khai theo Render, tham khảo [hướng dẫn triển khai Render/Supabase](../plan/06-trien-khai-render-supabase.md). Sau khi cập nhật secret, khởi động lại hoặc redeploy service để ứng dụng nạp giá trị mới. Kiểm tra URL website và gửi đúng một biểu mẫu thử; xác nhận bản ghi trong Supabase rồi xóa bản ghi thử.

## 11. Lỗi thường gặp

| Triệu chứng | Nguyên nhân thường gặp và cách kiểm tra |
|---|---|
| `POST /api/contact` trả `503` | `DATABASE_URL` chưa được cấu hình trong môi trường đang chạy, database không truy cập được, sai password/URI, hoặc migration chưa chạy. |
| `relation "contact_requests" does not exist` | Migration chưa được áp dụng vào đúng project/database. Kiểm tra project ref trong Supabase Connect mà không công khai URI. |
| `permission denied for table` hoặc sequence | Migration chưa cấp grant đúng role, hoặc ứng dụng đang chạy bằng role khác. Xác minh bằng truy vấn mục 6. |
| Authentication failed | Sai mật khẩu/username hoặc URI cũ. Tạo/đổi password trong Supabase, cập nhật URI runtime trong `.env`/hosting secret và khởi động lại. Không in URI ra terminal. |
| Lỗi SSL hoặc connection timeout | Kiểm tra URI nguyên dạng từ Supabase Connect, `sslmode`, firewall và kiểu kết nối/pooler phù hợp với mạng hosting. |
| `201` nhưng không thấy dữ liệu | Mở đúng project/schema/table trong Dashboard; xác nhận URI trỏ đến đúng project và xem bản ghi thử trước khi xóa. |
| Publishable key không lưu dữ liệu | Đây không phải `DATABASE_URL`; ProLand không dùng key này cho luồng lưu biểu mẫu. |

Không hiển thị stack trace, SQL error, connection string hoặc database password cho khách truy cập. Backend log chỉ nên dùng để chẩn đoán tổng quát và không được chứa dữ liệu nhạy cảm.

## 12. Bảo mật và vận hành

- Chỉ cấp cho `proland_runtime` quyền INSERT cần thiết; không cấp `SELECT`, `UPDATE`, `DELETE`, `BYPASSRLS` hoặc membership đặc quyền.
- Không chạy ứng dụng bằng `postgres`, table owner, `service_role` hoặc credential migration.
- Không cấp quyền ghi trực tiếp cho `anon`/publishable key để làm vòng qua backend; giữ quyền truy cập của ứng dụng qua API ProLand.
- `.env` và `.env.migrate` phải ở ngoài Git. Nếu credential bị lộ, thu hồi/đổi ngay trong Supabase và cập nhật secret ở mọi môi trường.
- Biểu mẫu thu thập thông tin liên lạc cá nhân: thông báo mục đích, giới hạn người có quyền truy cập và xóa dữ liệu khi không còn cần thiết.
- API công khai hiện giới hạn 5 yêu cầu trong 15 phút cho mỗi địa chỉ socket, giới hạn body 12 KiB và xác thực đầu vào. Bộ đếm tồn tại trong bộ nhớ của từng tiến trình; nếu đặt sau reverse proxy, nhiều tiến trình hoặc nhiều máy chủ, cần cấu hình giới hạn chia sẻ và bảo đảm hạ tầng xác định đúng địa chỉ khách. Không giả định RLS ngăn được spam gửi qua API backend.
- Lập lịch sao lưu phù hợp với mức độ quan trọng của dữ liệu và kiểm tra khả năng khôi phục. Không mặc định gói miễn phí có sao lưu đáp ứng yêu cầu kinh doanh.

## 13. Checklist trước khi nhận yêu cầu liên lạc thật

- [ ] Đã chọn đúng project và kiểm tra trạng thái project đang hoạt động.
- [ ] Đã tạo `proland_runtime` riêng; role không phải superuser, không `BYPASSRLS`.
- [ ] Đã chạy migration thành công trên đúng database.
- [ ] RLS đang bật và bị ép; runtime có INSERT nhưng không SELECT.
- [ ] `.env` cục bộ hoặc hosting secret chứa đúng `DATABASE_URL` của runtime role.
- [ ] Không có credential trong frontend, Git, Dockerfile, log hoặc tài liệu đã commit.
- [ ] Biểu mẫu thử trả `201`, bản ghi xuất hiện trong đúng project, rồi đã xóa bản ghi thử.
- [ ] Đã có thông báo quyền riêng tư, quy trình xử lý/xóa yêu cầu và cách kiểm tra spam.

Tham khảo:

- [Supabase: Connecting to Postgres](https://supabase.com/docs/guides/database/connecting-to-postgres)
- [Supabase: Row Level Security](https://supabase.com/docs/guides/database/postgres/row-level-security)
- [SQLx CLI](https://github.com/launchbadge/sqlx/tree/main/sqlx-cli)
