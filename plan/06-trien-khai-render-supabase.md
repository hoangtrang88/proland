# Hướng dẫn đưa website lên Internet miễn phí

Hướng dẫn này dùng **Render Free Web Service** để chạy website Rust và **Supabase Free** làm PostgreSQL. Phù hợp để học, thử nghiệm và giới thiệu MVP; không đảm bảo website luôn sẵn sàng cho hoạt động kinh doanh. Các gói miễn phí và giới hạn có thể thay đổi, hãy kiểm tra trang chính thức trước khi đăng ký.

**Kiểm tra thông tin nhà cung cấp:** 14-12-2026.

## 1. Sơ đồ hoạt động

```text
Khách truy cập trình duyệt
        |
        | HTTPS
        v
Render Web Service (một ứng dụng Rust/Axum)
  - phục vụ trang web, JSON bất động sản và ảnh
  - nhận biểu mẫu qua API
  - giữ DATABASE_URL trong cấu hình bí mật của dịch vụ
        |
        | PostgreSQL qua kết nối bảo mật
        v
Supabase PostgreSQL
  - chỉ lưu yêu cầu liên lạc của khách
```

Render là nơi chạy ứng dụng; Supabase là nơi lưu dữ liệu. Trình duyệt không kết nối trực tiếp với PostgreSQL. Các JSON và ảnh bất động sản được đóng gói cùng ứng dụng, không ghi vào ổ đĩa của Render khi khách gửi biểu mẫu.

## 2. Hiểu giới hạn trước khi bắt đầu

- **Render Free:** dịch vụ web tự ngủ sau 15 phút không có truy cập. Lượt truy cập kế tiếp có thể phải chờ khoảng một phút để dịch vụ khởi động lại. Render ghi rõ Free instance không dành cho production. Không có persistent disk; filesystem là tạm thời và dữ liệu ghi vào đó có thể mất khi khởi động lại, ngủ hoặc triển khai lại.
- **Giờ chạy và băng thông:** tại thời điểm kiểm tra, Render cấp 750 giờ chạy Free cho mỗi workspace trong một tháng; băng thông ra và thời lượng build cũng bị giới hạn. Vượt hạn mức có thể làm dịch vụ bị tạm dừng hoặc phát sinh chi phí tùy cấu hình thanh toán; xem mức sử dụng/cảnh báo trong Billing vì hạn mức có thể thay đổi.
- **Supabase Free:** tại thời điểm kiểm tra, gồm 500 MB database, 5 GB egress và tối đa 2 project đang hoạt động; project Free có thể bị tạm dừng sau một tuần không hoạt động. Gói Free không có sao lưu hằng ngày như gói Pro.
- **Tên miền và HTTPS:** bắt đầu với địa chỉ `*.onrender.com` và HTTPS do Render quản lý. Tên miền riêng phải mua riêng.
- **Không có cam kết vận hành:** gói miễn phí có thể thay đổi hoặc ngừng cung cấp. Nếu khách hàng cần truy cập ổn định, cần dự trù chi phí cho gói phù hợp hoặc máy chủ tự thuê.

Nguồn giới hạn: [Render Free](https://render.com/docs/free), [Supabase Pricing](https://supabase.com/pricing).

## 3. Chuẩn bị ứng dụng và kho mã nguồn

Hoàn tất các giai đoạn xây dựng và chạy thử trên máy cá nhân trước. Không tạo dịch vụ hosting khi ứng dụng chưa khởi động được.

Kiểm tra ứng dụng có các đặc điểm sau:

- Có `Dockerfile` ở thư mục gốc và build được Docker image.
- Web server lắng nghe trên `0.0.0.0` và đọc cổng từ biến môi trường `PORT` (Render cung cấp cổng này; không cố định cổng chỉ dùng trên máy cá nhân).
- Ứng dụng phục vụ cả frontend và API từ cùng một origin để không cần cấu hình CORS giữa các dịch vụ.
- JSON và ảnh bất động sản được đưa vào image lúc build. Không lưu nội dung do khách gửi, ảnh upload, SQLite hoặc dữ liệu cần tồn tại lâu dài vào filesystem của container.
- `DATABASE_URL` chỉ được đọc ở backend. Có `.env.example` chứa giá trị giả; `.env` thật được Git bỏ qua.
- Migration đã được tạo, rà soát và thử trên project phát triển trước khi áp dụng vào project dùng thật.

Render có thể build trực tiếp từ Dockerfile trong GitHub. Nếu chưa có Dockerfile, yêu cầu AI tạo và kiểm tra nó cùng ứng dụng trước khi tiếp tục; không đưa secret vào Dockerfile, lệnh build hoặc Git. Xem [Render: Docker](https://render.com/docs/docker).

Đẩy mã nguồn lên GitHub. Có thể giữ kho mã nguồn riêng tư; không cần công khai code chỉ để website hoạt động. Trước khi đẩy, kiểm tra trạng thái Git và xác nhận không có `.env`, mật khẩu, key hoặc dữ liệu khách hàng trong các tệp được commit.

## 4. Tạo PostgreSQL trên Supabase

1. Tạo tài khoản Supabase và project mới. Bật xác thực nhiều lớp cho tài khoản.
2. Chọn region phù hợp gần khách truy cập và dịch vụ web nếu có thể; region database khó thay đổi sau này.
3. Lưu mật khẩu database trong password manager. Không đưa mật khẩu vào prompt, GitHub, mã frontend, ảnh chụp màn hình hoặc log. Khi tạo URI, lấy giá trị từ Supabase **Connect**; percent-encode ký tự dành riêng trong password theo hướng dẫn Supabase, không tự sửa host/port/username.
4. Tạo vai trò runtime không phải chủ sở hữu bảng, sau đó chạy migration đã kiểm tra để tạo bảng yêu cầu liên lạc. Xem SQL và thứ tự trong mục 4.1.
5. Trong Supabase, mở **Connect** và lấy URI PostgreSQL phù hợp cho ứng dụng backend. Backend bền vững có thể dùng direct connection nếu môi trường hỗ trợ IPv6; nếu chỉ có IPv4, tài liệu Supabase chỉ định shared pooler ở **Session mode**. Chọn kiểu kết nối trong Dashboard và dùng nguyên URI/user mà Dashboard cấp; không tự đoán hoặc sửa URI.
6. Chỉ dùng credential runtime trong `DATABASE_URL` của ứng dụng. Dùng credential migration riêng, quyền cao hơn, chỉ khi áp dụng migration; không đặt credential đó trong Render hoặc chạy web server bằng nó.

Tham khảo hướng dẫn kết nối chính thức: [Supabase — Connecting to Postgres](https://supabase.com/docs/guides/database/connecting-to-postgres).

### 4.1 Tạo vai trò runtime và bật quyền tối thiểu

Thực hiện lần đầu trên project phát triển trước. Các lệnh sau là thao tác quản trị; **không chạy chúng trên production nếu chưa rà soát và được chủ sở hữu project cho phép**. Migration trong `migrations/` tạo bảng, bật `ENABLE` và `FORCE ROW LEVEL SECURITY`, thu hồi quyền trực tiếp của `PUBLIC`, `anon`, `authenticated`, `service_role`, rồi chỉ cấp `INSERT` cho `proland_runtime`. Policy chỉ cho phép hàng có `consent = true`. API không có endpoint đọc/xóa yêu cầu và runtime không được cấp quyền `SELECT`.

1. Tạo `proland_runtime` bằng Supabase Database Roles hoặc SQL Editor với vai trò quản trị. Nếu dùng SQL, tạo role không có quyền đặc biệt:

   ```sql
   CREATE ROLE proland_runtime
     LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOBYPASSRLS;
   GRANT CONNECT ON DATABASE postgres TO proland_runtime;
   ALTER ROLE proland_runtime PASSWORD '<random-generated-password>';
   ```

   Thay placeholder bằng mật khẩu ngẫu nhiên dài ngay trong công cụ quản trị. Câu lệnh có thể nằm trong query history/audit log; không đưa câu lệnh chứa mật khẩu vào Git, ảnh chụp hoặc chat, và xoay mật khẩu nếu bị lộ. Lưu credential trong password manager. Nếu role đã tồn tại, kiểm tra thuộc tính trước khi chỉnh; không tạo role trùng hay cấp membership vào role đặc quyền.
2. Áp dụng migration `migrations/20261214000000_create_contact_requests.sql` bằng SQLx CLI và credential migration trên project phát triển; không dán migration trực tiếp vào SQL Editor nếu sau này muốn SQLx CLI quản lý lịch sử migration. Policy yêu cầu `proland_runtime` đã tồn tại trước đó. Cài CLI theo [hướng dẫn SQLx CLI](https://github.com/launchbadge/sqlx/tree/main/sqlx-cli); ví dụ chỉ bật PostgreSQL và Rustls:

   ```powershell
   cargo install sqlx-cli --no-default-features --features postgres,rustls
   ```

   Giữ `DATABASE_URL` runtime trong `.env`. Tạo tệp cục bộ `.env.migrate` (được `.gitignore` loại trừ nhờ mẫu `.env.*`) với đúng một dòng `DATABASE_URL=<URI migration>`; thay toàn bộ placeholder bằng URI migration thật, không giữ dấu `< >`. Chỉ nạp URI này vào môi trường của tiến trình migration:

   ```powershell
   $line = Get-Content .env.migrate | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
   $env:DATABASE_URL = $line.Substring('DATABASE_URL='.Length)
   try {
       sqlx migrate run
   } finally {
       Remove-Item Env:DATABASE_URL -ErrorAction SilentlyContinue
       Remove-Variable line -ErrorAction SilentlyContinue
   }
   ```

   Dùng direct connection được cấp trong Supabase **Connect** cho migration nếu môi trường của bạn truy cập được; không đưa migration URI vào Render. Tạo `.env.migrate` thủ công và không commit/chia sẻ file này.

   Nếu máy chưa cài Rust/Cargo, có thể chạy CLI trong container Rust tạm thời (lệnh build CLI trong container, nạp secret từ `.env.migrate` lúc chạy và tự xóa container sau đó):

   ```powershell
   docker run --rm --env-file .env.migrate -v "$($PWD.Path):/work" -w /work rust:1-bookworm sh -c "cargo install sqlx-cli --no-default-features --features postgres,rustls && sqlx migrate run"
   ```
3. Migration có thể cần quyền `CREATE` trong schema, tạo bảng/sequence/policy và thu hồi quyền mặc định. Đây là quyền cao hơn quyền website; không cấp các quyền đó cho runtime. Bảng phải thuộc migration/owner role, không thuộc `proland_runtime`.
4. Kiểm tra bằng kết nối thực tế dùng credential runtime (không chạy truy vấn chỉ dưới vai trò `postgres` rồi suy luận RLS):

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

   Kết quả mong muốn: `current_user` là runtime role; `rolsuper` và `rolbypassrls` là false; hai cột RLS là true; `table_owner` khác runtime role; `can_insert` true và `can_select` false. Xác nhận policy `contact_requests_api_insert` có trong `pg_policies`. Nếu kết quả khác, dừng triển khai và sửa grant/policy trước.

`FORCE ROW LEVEL SECURITY` không ép superuser hoặc role có `BYPASSRLS` tuân theo RLS; bảng do chính vai trò runtime sở hữu cũng không đáp ứng mô hình tách quyền. Vì vậy không dùng `postgres`, owner, `service_role` hay credential migration khi chạy web. Supabase `service_role` key không cần cho kết nối Rust PostgreSQL và không được đưa vào ứng dụng.

## 5. Tạo dịch vụ web trên Render

Tên nút trên dashboard có thể thay đổi. Thực hiện trên trình duyệt, không gửi credential cho AI:

1. Đăng ký Render và liên kết tài khoản GitHub.
2. Chọn **New → Web Service**, sau đó chọn kho mã nguồn website.
3. Chọn cấu hình build **Docker** và Dockerfile ở thư mục gốc. Chọn region gần Supabase nếu dịch vụ cho phép.
4. Chọn instance **Free** để thử nghiệm. Đặt tên dịch vụ dễ nhận diện.
5. Trong phần **Environment**, thêm `DATABASE_URL` bằng URI runtime role vừa kiểm tra. Dán giá trị trực tiếp vào ô secret của Render; không đưa vào chat hoặc commit. Không khai báo `DATABASE_URL` thành biến frontend như `VITE_*` hay `NEXT_PUBLIC_*`. Không thêm URI migration hoặc password chủ sở hữu.
6. Ứng dụng hiện chưa có health endpoint; để trống **Health Check Path**. Không nhập `/healthz` vì route đó chưa được triển khai. Nếu bổ sung endpoint sau này, chỉ cấu hình đúng route đã kiểm thử và không trả credential, thông tin database hoặc dữ liệu khách.
7. Bắt đầu deploy. Theo dõi build/deploy logs để phát hiện lỗi; kiểm tra log trước khi chia sẻ để đảm bảo không có secret hoặc dữ liệu khách hàng.
8. Khi deploy thành công, mở URL `onrender.com` mà Render cấp. Render cung cấp HTTPS cho địa chỉ này.

Nếu ứng dụng không khởi động hoặc không lưu được yêu cầu, kiểm tra theo thứ tự: lỗi build/Dockerfile; ứng dụng có bind `0.0.0.0:$PORT`; `DATABASE_URL` có đúng tên và được đặt trong Environment của service; migration đã được áp dụng; role runtime, SSL, kiểu pooler và kết nối. Không in giá trị `DATABASE_URL` ra terminal hay log để dò lỗi. Khi Render không hỗ trợ IPv6, chọn Session mode trong Supabase **Connect** và sao chép chính URI được cấp; nếu vẫn không kết nối, kiểm tra yêu cầu mạng/credential trong tài liệu Supabase thay vì đoán sửa URI.

Hướng dẫn tạo dịch vụ: [Render — Your First Deploy](https://render.com/docs/your-first-deploy) và [Docker on Render](https://render.com/docs/docker).

## 6. Kiểm tra sau khi triển khai

- Mở website bằng cửa sổ riêng tư và điện thoại; xác nhận trang, JSON và ảnh tải đúng.
- Kiểm tra nút điện thoại/nhắn tin trỏ đến tài khoản thật đã được xác nhận.
- Gửi một biểu mẫu thử có đánh dấu là dữ liệu thử nghiệm. Xác nhận bản ghi xuất hiện trong bảng Supabase, sau đó xóa bản ghi thử.
- Thử dữ liệu thiếu/sai và bấm gửi nhiều lần; API phải báo lỗi phù hợp, không hiển thị stack trace, SQL hay thông tin kết nối. Không gửi dữ liệu khách thật khi kiểm thử.
- Nếu không cấu hình `DATABASE_URL`, listing vẫn chạy nhưng API biểu mẫu trả `503` và không báo lưu thành công. Nếu DB/migration/credential hợp lệ, API trả `201` sau khi lưu.
- Kiểm tra sau khi dịch vụ đã ngủ: lần tải đầu có thể chậm. Đây là giới hạn gói Free, không nhất thiết là lỗi ứng dụng.
- Kiểm tra Supabase và Render dashboards định kỳ để biết project/service có bị tạm dừng hoặc chạm hạn mức không.
- Trước khi nhận yêu cầu thật, xác định và công khai thời hạn lưu dữ liệu; xác nhận có ít nhất một kênh liên lạc trực tiếp đang được theo dõi để nhận yêu cầu truy cập/chỉnh sửa/xóa.

Không dùng thông tin khách hàng thật để kiểm thử. Nếu cần đánh giá hoạt động thật, thông báo cho người dùng về việc thu thập/lưu dữ liệu và kiểm tra nghĩa vụ pháp lý áp dụng.

### 6.1 Sao lưu và xử lý yêu cầu xóa dữ liệu

- **Sao lưu:** Supabase Free không có sao lưu hằng ngày được quản lý. Trong Dashboard, kiểm tra gói hiện tại và mục **Database → Backups**; đừng giả định có bản sao lưu nếu mục đó không khả dụng. Nếu cần khôi phục định kỳ, chọn gói có sao lưu tự động qua Billing hoặc lập quy trình xuất dữ liệu ngoài Dashboard theo hướng dẫn Supabase. Bản xuất phải được mã hóa, giới hạn người truy cập, lưu ngoài repository và có thời hạn lưu; thử khôi phục vào project kiểm thử riêng trước khi phụ thuộc vào bản sao đó.
- **Xóa theo yêu cầu:** người vận hành có quyền quản trị mở Supabase Dashboard → **Table Editor** → schema `public` → `contact_requests`, xác minh yêu cầu bằng thông tin tối thiểu đã có rồi xóa đúng hàng bằng công cụ Dashboard. Không cấp `SELECT`/`DELETE` cho role runtime và không tạo API công khai để đọc/xóa dữ liệu. Trả lời người yêu cầu qua kênh đã xác minh, không đưa dữ liệu cá nhân vào log hoặc ghi chú xử lý.
- **Bản sao lưu sau khi xóa:** quy định trước thời hạn lưu backup và cách ngăn bản sao cũ làm dữ liệu bị khôi phục trở lại. Nếu phải khôi phục, xử lý lại các yêu cầu xóa còn hiệu lực trước khi mở database cho website.
- **Tự xác nhận trên Dashboard:** trước khi go-live, kiểm tra người phụ trách có quyền truy cập Table Editor, biết cách tìm/xóa một bản ghi thử, biết nơi kiểm tra backup/giới hạn gói, và có kênh để nhận yêu cầu quyền riêng tư. Không thực hiện các thao tác này trên project production trong quá trình rà soát này.

## 7. Chuyển sang máy chủ tự thuê

Thiết kế ứng dụng để không phụ thuộc API riêng của Render:

1. Giữ `Dockerfile`, migration PostgreSQL và cấu hình qua biến môi trường chuẩn (`PORT`, `DATABASE_URL`).
2. Chuyển cùng Docker image hoặc build cùng mã nguồn trên máy chủ có Docker.
3. Trên máy chủ, đặt reverse proxy (ví dụ Caddy/Nginx) phía trước ứng dụng để kết thúc HTTPS; cấu hình proxy chuyển tiếp request tới cổng ứng dụng.
4. Trỏ `DATABASE_URL` sang Supabase PostgreSQL hoặc PostgreSQL do mình vận hành. Nếu chuyển database, tạo database mới, chạy migration, rồi di chuyển dữ liệu theo quy trình sao lưu/khôi phục đã thử.
5. Giữ JSON/ảnh bất động sản trong image hoặc chuyển sang kho lưu trữ bền vững riêng. Không coi ổ đĩa tạm của container là nơi lưu dữ liệu lâu dài.
6. Trên máy chủ tự thuê, tự chịu trách nhiệm cập nhật hệ điều hành, firewall, TLS, giám sát, sao lưu và phục hồi.

Docker và PostgreSQL là các giao diện tiêu chuẩn; Render chỉ là nơi chạy thử đầu tiên. Thay hosting không đòi hỏi viết lại frontend hoặc dùng một API database riêng của Render.

## 8. Tài liệu nhà cung cấp

- [Render Free instance limits](https://render.com/docs/free)
- [Render deploy from Dockerfile](https://render.com/docs/docker)
- [Render custom domains and TLS](https://render.com/docs/custom-domains)
- [Supabase pricing and quotas](https://supabase.com/pricing)
- [Supabase PostgreSQL connection methods](https://supabase.com/docs/guides/database/connecting-to-postgres)
- [Supabase database backups](https://supabase.com/docs/guides/platform/backups)
