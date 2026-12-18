use std::{
    collections::{HashMap, VecDeque},
    env,
    error::Error,
    fs, io,
    net::{IpAddr, SocketAddr},
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{
    extract::{rejection::JsonRejection, ConnectInfo, DefaultBodyLimit, Path as AxumPath, State},
    http::{header::HeaderValue, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{postgres::PgPoolOptions, PgPool};
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

#[derive(Clone)]
struct AppState {
    properties: Arc<Vec<Property>>,
    has_data_issues: bool,
    contact_pool: Option<PgPool>,
    contact_rate_limiter: Arc<ContactRateLimiter>,
}

const CONTACT_RATE_LIMIT: usize = 5;
const CONTACT_RATE_WINDOW: Duration = Duration::from_secs(15 * 60);
const CONTACT_RATE_MAX_CLIENTS: usize = 4096;

#[derive(Default)]
struct ContactRateLimiter {
    attempts: Mutex<HashMap<IpAddr, VecDeque<Instant>>>,
}

impl ContactRateLimiter {
    fn check_at(&self, ip: IpAddr, now: Instant) -> Result<bool, ()> {
        let mut attempts = self.attempts.lock().map_err(|_| ())?;
        attempts.retain(|_, timestamps| {
            timestamps.retain(|timestamp| {
                now.saturating_duration_since(*timestamp) < CONTACT_RATE_WINDOW
            });
            !timestamps.is_empty()
        });

        if !attempts.contains_key(&ip) {
            if attempts.len() >= CONTACT_RATE_MAX_CLIENTS {
                return Ok(false);
            }
            attempts.insert(ip, VecDeque::new());
        }

        let client_attempts = attempts.get_mut(&ip).expect("client bucket was inserted");
        if client_attempts.len() >= CONTACT_RATE_LIMIT {
            return Ok(false);
        }
        client_attempts.push_back(now);
        Ok(true)
    }
}

#[derive(Clone, Deserialize, Serialize)]
struct Property {
    id: String,
    title: String,
    #[serde(rename = "type")]
    property_type: String,
    status: String,
    is_sample: bool,
    price_vnd: Option<u64>,
    land_area_m2: Option<f64>,
    location: PropertyLocation,
    description: String,
    highlights: Vec<String>,
    land_details: Option<LandDetails>,
    house_details: Option<Value>,
    seller_contact: Option<SellerContact>,
    legal_summary: Option<String>,
    images: Vec<PropertyImage>,
}

#[derive(Clone, Deserialize, Serialize)]
struct SellerContact {
    phone: Option<String>,
    zalo: Option<String>,
    viber: Option<String>,
    whatsapp: Option<String>,
    facebook_messenger: Option<String>,
}

impl SellerContact {
    fn is_valid(&self) -> bool {
        let is_valid_value = |value: &str| !value.trim().is_empty() && value.len() <= 200;
        let is_valid_phone = |value: &str| {
            is_valid_value(value) && value.chars().any(|character| character.is_ascii_digit())
        };

        self.phone.as_deref().is_none_or(is_valid_phone)
            && self.zalo.as_deref().is_none_or(is_valid_phone)
            && self.viber.as_deref().is_none_or(is_valid_phone)
            && self.whatsapp.as_deref().is_none_or(is_valid_phone)
            && self
                .facebook_messenger
                .as_deref()
                .is_none_or(is_valid_value)
    }
}

#[derive(Clone, Deserialize, Serialize)]
struct PropertyLocation {
    public_label: String,
    map_url: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
struct PropertyImage {
    src: String,
    alt: String,
    #[serde(default)]
    cover: bool,
}

#[derive(Clone, Deserialize, Serialize)]
struct LandDetails {
    frontage_m: Option<f64>,
    depth_m: Option<f64>,
    road_width_m: Option<f64>,
    residential_area_m2: Option<f64>,
    orientation: Option<String>,
    #[serde(default)]
    nearby_places: Vec<NearbyPlace>,
}

#[derive(Clone, Deserialize, Serialize)]
struct NearbyPlace {
    name: String,
    distance_km: Option<f64>,
}

impl LandDetails {
    fn is_valid(&self, total_area_m2: f64) -> bool {
        let is_positive =
            |value: Option<f64>| value.is_none_or(|number| number.is_finite() && number > 0.0);
        let residential_area_is_valid = self
            .residential_area_m2
            .is_none_or(|area| area.is_finite() && area > 0.0 && area <= total_area_m2);

        is_positive(self.frontage_m)
            && is_positive(self.depth_m)
            && is_positive(self.road_width_m)
            && residential_area_is_valid
            && self
                .orientation
                .as_deref()
                .is_none_or(|orientation| !orientation.trim().is_empty())
            && self.nearby_places.iter().all(|place| {
                !place.name.trim().is_empty()
                    && place
                        .distance_km
                        .is_none_or(|distance| distance.is_finite() && distance >= 0.0)
            })
    }
}

impl Property {
    fn is_public(&self) -> bool {
        !self.is_sample && matches!(self.status.as_str(), "available" | "reserved" | "sold")
    }

    fn is_valid(&self, images_directory: &Path) -> bool {
        let valid_id = is_valid_property_id(&self.id);
        let valid_images = self.images.iter().all(|image| {
            let prefix = format!("/images/{}/", self.id);
            let relative_path = image.src.strip_prefix(&prefix).unwrap_or_default();
            !image.alt.trim().is_empty()
                && !relative_path.is_empty()
                && !image.src.contains('\\')
                && !image.src.contains('?')
                && !image.src.contains('#')
                && relative_path
                    .split('/')
                    .all(|part| !part.is_empty() && part != "." && part != "..")
                && images_directory
                    .join(&self.id)
                    .join(relative_path)
                    .is_file()
        });

        valid_id
            && !self.title.trim().is_empty()
            && matches!(self.property_type.as_str(), "land" | "house")
            && matches!(
                self.status.as_str(),
                "draft" | "available" | "reserved" | "sold"
            )
            && self.price_vnd.is_none_or(|price| price > 0)
            && self
                .land_area_m2
                .is_some_and(|area| area.is_finite() && area > 0.0)
            && !self.location.public_label.trim().is_empty()
            && !self.description.trim().is_empty()
            && self
                .land_details
                .as_ref()
                .is_none_or(|details| details.is_valid(self.land_area_m2.unwrap_or_default()))
            && self
                .seller_contact
                .as_ref()
                .is_none_or(SellerContact::is_valid)
            && valid_images
            && self.images.iter().filter(|image| image.cover).count() <= 1
    }
}

fn is_valid_property_id(id: &str) -> bool {
    !id.is_empty()
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
        })
}

fn character_count(value: &str) -> usize {
    value.chars().count()
}

fn valid_phone(value: &str) -> bool {
    let mut characters = value.chars().peekable();
    if characters.peek() == Some(&'+') {
        characters.next();
    }

    let mut digit_count = 0;
    for character in characters {
        if character.is_ascii_digit() {
            digit_count += 1;
        } else if !matches!(character, ' ' | '-' | '(' | ')' | '.') {
            return false;
        }
    }

    (7..=15).contains(&digit_count)
}

fn valid_email(value: &str) -> bool {
    let mut parts = value.split('@');
    let Some(local) = parts.next() else {
        return false;
    };
    let Some(domain) = parts.next() else {
        return false;
    };

    if parts.next().is_some()
        || local.is_empty()
        || local.len() > 64
        || local.chars().any(char::is_control)
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || !domain.contains('.')
    {
        return false;
    }

    domain.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-')
    })
}

fn validate_contact(
    request: ContactRequest,
    properties: &[Property],
) -> Result<ValidatedContact, &'static str> {
    let contact_method = request.contact_method.trim();
    if !matches!(contact_method, "phone" | "zalo" | "email") {
        return Err("Vui lòng chọn một phương thức liên lạc hợp lệ.");
    }

    let contact_value = request.contact_value.trim();
    if contact_value.is_empty()
        || character_count(contact_value) > 200
        || contact_value.chars().any(char::is_control)
    {
        return Err("Vui lòng nhập thông tin liên lạc, tối đa 200 ký tự.");
    }

    match contact_method {
        "phone" if !valid_phone(contact_value) => {
            return Err("Vui lòng nhập số điện thoại hợp lệ.")
        }
        "email" if !valid_email(contact_value) => {
            return Err("Vui lòng nhập địa chỉ email hợp lệ.")
        }
        _ => {}
    }

    let message = request.message.trim();
    if message.is_empty()
        || character_count(message) > 2000
        || message
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
    {
        return Err("Vui lòng nhập nội dung, tối đa 2.000 ký tự.");
    }

    let name = request
        .name
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty());
    if name
        .as_deref()
        .is_some_and(|name| character_count(name) > 100 || name.chars().any(char::is_control))
    {
        return Err("Tên không được vượt quá 100 ký tự.");
    }

    if !request.consent {
        return Err("Vui lòng đồng ý để ProLand liên lạc về yêu cầu này.");
    }

    let property_id = request
        .property_id
        .map(|property_id| property_id.trim().to_owned())
        .filter(|property_id| !property_id.is_empty());
    if let Some(property_id) = &property_id {
        if !is_valid_property_id(property_id)
            || !properties
                .iter()
                .any(|property| property.id == *property_id && property.is_public())
        {
            return Err("Tin bất động sản cần liên lạc không hợp lệ.");
        }
    }

    Ok(ValidatedContact {
        property_id,
        name,
        contact_method: contact_method.to_owned(),
        contact_value: contact_value.to_owned(),
        message: message.to_owned(),
        consent: request.consent,
    })
}

async fn store_contact(pool: &PgPool, contact: &ValidatedContact) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO public.contact_requests \
         (property_id, name, contact_method, contact_value, message, consent) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&contact.property_id)
    .bind(&contact.name)
    .bind(&contact.contact_method)
    .bind(&contact.contact_value)
    .bind(&contact.message)
    .bind(contact.consent)
    .execute(pool)
    .await?;

    Ok(())
}

#[derive(Deserialize)]
struct ContactRequest {
    property_id: Option<String>,
    name: Option<String>,
    contact_method: String,
    contact_value: String,
    message: String,
    consent: bool,
}

struct ValidatedContact {
    property_id: Option<String>,
    name: Option<String>,
    contact_method: String,
    contact_value: String,
    message: String,
    consent: bool,
}

#[derive(Serialize)]
struct ApiMessage {
    message: &'static str,
}

struct LoadedProperties {
    properties: Vec<Property>,
    has_issues: bool,
}

fn load_properties(
    directory: &Path,
    images_directory: &Path,
) -> Result<LoadedProperties, Box<dyn Error>> {
    let mut properties = Vec::new();
    let mut has_issues = false;

    for entry in fs::read_dir(directory)? {
        let path = match entry {
            Ok(entry) => entry.path(),
            Err(_) => {
                has_issues = true;
                continue;
            }
        };
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }

        let parsed = fs::read_to_string(&path)
            .map_err(|_| ())
            .and_then(|contents| serde_json::from_str::<Property>(&contents).map_err(|_| ()));
        match parsed {
            Ok(property) if property.is_valid(images_directory) => properties.push(property),
            _ => has_issues = true,
        }
    }

    let mut id_counts = HashMap::new();
    for property in &properties {
        *id_counts.entry(property.id.clone()).or_insert(0usize) += 1;
    }
    let before_deduplication = properties.len();
    properties.retain(|property| id_counts.get(&property.id) == Some(&1));
    if properties.len() != before_deduplication {
        has_issues = true;
    }

    properties.sort_by(|left: &Property, right| left.id.cmp(&right.id));
    if has_issues {
        eprintln!("Some property data was invalid or duplicated and has been skipped.");
    }
    Ok(LoadedProperties {
        properties,
        has_issues,
    })
}

async fn list_properties(State(state): State<AppState>) -> (HeaderMap, Json<Vec<Property>>) {
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-property-data-warning",
        HeaderValue::from_static(if state.has_data_issues {
            "true"
        } else {
            "false"
        }),
    );
    (
        headers,
        Json(
            state
                .properties
                .iter()
                .filter(|property| property.is_public())
                .cloned()
                .collect(),
        ),
    )
}

async fn get_property(
    AxumPath(id): AxumPath<String>,
    State(state): State<AppState>,
) -> Result<Json<Property>, StatusCode> {
    state
        .properties
        .iter()
        .find(|property| property.id == id && property.is_public())
        .cloned()
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn submit_contact(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    payload: Result<Json<ContactRequest>, JsonRejection>,
) -> impl IntoResponse {
    match state
        .contact_rate_limiter
        .check_at(peer.ip(), Instant::now())
    {
        Ok(true) => {}
        Ok(false) => {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                Json(ApiMessage {
                    message: "Bạn đã gửi quá nhiều yêu cầu liên lạc. Vui lòng thử lại sau.",
                }),
            )
        }
        Err(()) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiMessage {
                    message: "Máy chủ chưa thể xử lý yêu cầu. Vui lòng thử lại sau.",
                }),
            )
        }
    }

    let Json(request) = match payload {
        Ok(payload) => payload,
        Err(rejection) => {
            let status = rejection.status();
            let message = if status == StatusCode::PAYLOAD_TOO_LARGE {
                "Yêu cầu vượt quá dung lượng cho phép."
            } else {
                "Dữ liệu gửi lên không hợp lệ. Vui lòng kiểm tra và thử lại."
            };
            return (status, Json(ApiMessage { message }));
        }
    };

    let contact = match validate_contact(request, &state.properties) {
        Ok(contact) => contact,
        Err(message) => return (StatusCode::BAD_REQUEST, Json(ApiMessage { message })),
    };

    let Some(pool) = state.contact_pool.as_ref() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ApiMessage {
                message:
                    "Máy chủ chưa được cấu hình lưu yêu cầu liên lạc. Thông tin chưa được lưu.",
            }),
        );
    };

    match store_contact(pool, &contact).await {
        Ok(()) => (
            StatusCode::CREATED,
            Json(ApiMessage {
                message: "Đã lưu yêu cầu liên lạc. Cảm ơn bạn.",
            }),
        ),
        Err(error) => {
            let category = match error {
                sqlx::Error::Database(_) => "database rejection",
                sqlx::Error::PoolTimedOut => "pool timeout",
                sqlx::Error::PoolClosed => "pool closed",
                sqlx::Error::Io(_) => "connection failure",
                _ => "query failure",
            };
            eprintln!("Contact request storage failed ({category}).");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ApiMessage {
                    message: "Chưa lưu được yêu cầu do máy chủ lưu trữ tạm thời không sẵn sàng. Vui lòng thử lại sau.",
                }),
            )
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    if Path::new(".env").is_file() {
        dotenvy::dotenv().map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Could not load the local .env file.",
            )
        })?;
    }

    let port = env::var("PORT")
        .unwrap_or_else(|_| "3000".to_owned())
        .parse::<u16>()?;
    let contact_pool = match env::var("DATABASE_URL") {
        Ok(database_url) if !database_url.trim().is_empty() => Some(
            PgPoolOptions::new()
                .max_connections(5)
                .acquire_timeout(Duration::from_secs(5))
                .connect_lazy(database_url.trim())
                .map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidInput, "DATABASE_URL is invalid.")
                })?,
        ),
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "DATABASE_URL must not be empty.",
            )
            .into())
        }
        Err(env::VarError::NotPresent) => {
            eprintln!("DATABASE_URL is not set; contact submissions will be unavailable.");
            None
        }
        Err(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "DATABASE_URL is not valid Unicode.",
            )
            .into())
        }
    };
    let loaded = load_properties(Path::new("data/properties"), Path::new("public/images"))?;

    let state = AppState {
        properties: Arc::new(loaded.properties),
        has_data_issues: loaded.has_issues,
        contact_pool,
        contact_rate_limiter: Arc::new(ContactRateLimiter::default()),
    };
    let app = Router::new()
        .route("/api/properties", get(list_properties))
        .route("/api/properties/{id}", get(get_property))
        .route("/api/contact", post(submit_contact))
        .layer(DefaultBodyLimit::max(12 * 1024))
        .fallback_service(ServeDir::new("public").append_index_html_on_directories(true))
        .with_state(state);

    let address = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = TcpListener::bind(address).await?;
    println!("ProLand is listening on http://{address}");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temporary_property_directory() -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = env::temp_dir().join(format!("proland-test-{unique}"));
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn property(status: &str, is_sample: bool) -> Property {
        Property {
            id: "test-property".to_owned(),
            title: "Test property".to_owned(),
            property_type: "land".to_owned(),
            status: status.to_owned(),
            is_sample,
            price_vnd: None,
            land_area_m2: Some(100.0),
            location: PropertyLocation {
                public_label: "Khu vực công khai".to_owned(),
                map_url: None,
            },
            description: "Mô tả đã xác minh".to_owned(),
            highlights: Vec::new(),
            land_details: None,
            house_details: None,
            seller_contact: None,
            legal_summary: None,
            images: Vec::new(),
        }
    }

    fn valid_contact_request() -> ContactRequest {
        ContactRequest {
            property_id: Some("test-property".to_owned()),
            name: Some("  Người mua  ".to_owned()),
            contact_method: "phone".to_owned(),
            contact_value: "+84 (90) 123-4567".to_owned(),
            message: " Tôi muốn hỏi thêm thông tin. ".to_owned(),
            consent: true,
        }
    }

    #[test]
    fn hides_draft_properties() {
        assert!(!property("draft", false).is_public());
    }

    #[test]
    fn hides_sample_properties_even_when_available() {
        assert!(!property("available", true).is_public());
    }

    #[test]
    fn exposes_only_published_non_sample_properties() {
        assert!(property("available", false).is_public());
        assert!(property("reserved", false).is_public());
        assert!(property("sold", false).is_public());
        assert!(!property("unknown", false).is_public());
    }

    #[test]
    fn seller_contact_channels_may_be_omitted_but_cannot_be_blank_or_too_long() {
        assert!(SellerContact {
            phone: Some("0900000000".to_owned()),
            zalo: None,
            viber: None,
            whatsapp: None,
            facebook_messenger: None,
        }
        .is_valid());
        assert!(!SellerContact {
            phone: None,
            zalo: Some("  ".to_owned()),
            viber: None,
            whatsapp: None,
            facebook_messenger: None,
        }
        .is_valid());
        assert!(!SellerContact {
            phone: None,
            zalo: None,
            viber: None,
            whatsapp: Some("x".repeat(201)),
            facebook_messenger: None,
        }
        .is_valid());
        assert!(!SellerContact {
            phone: None,
            zalo: Some("seller-name".to_owned()),
            viber: None,
            whatsapp: None,
            facebook_messenger: None,
        }
        .is_valid());
    }

    #[test]
    fn validates_and_normalizes_contact_requests() {
        let properties = [property("available", false)];
        let contact = validate_contact(valid_contact_request(), &properties).unwrap();

        assert_eq!(contact.property_id.as_deref(), Some("test-property"));
        assert_eq!(contact.name.as_deref(), Some("Người mua"));
        assert_eq!(contact.contact_value, "+84 (90) 123-4567");
        assert_eq!(contact.message, "Tôi muốn hỏi thêm thông tin.");
        assert!(contact.consent);

        let mut email_request = valid_contact_request();
        email_request.contact_method = "email".to_owned();
        email_request.contact_value = "buyer@example.com".to_owned();
        assert!(validate_contact(email_request, &properties).is_ok());
    }

    #[test]
    fn rejects_invalid_contact_methods_values_and_property_ids() {
        let properties = [property("available", false)];

        let mut invalid_method = valid_contact_request();
        invalid_method.contact_method = "sms".to_owned();
        assert!(validate_contact(invalid_method, &properties).is_err());

        let mut invalid_phone = valid_contact_request();
        invalid_phone.contact_value = "not a phone".to_owned();
        assert!(validate_contact(invalid_phone, &properties).is_err());

        let mut invalid_email = valid_contact_request();
        invalid_email.contact_method = "email".to_owned();
        invalid_email.contact_value = "not-an-email".to_owned();
        assert!(validate_contact(invalid_email, &properties).is_err());

        let mut invalid_property = valid_contact_request();
        invalid_property.property_id = Some("unpublished-property".to_owned());
        assert!(validate_contact(invalid_property, &properties).is_err());

        let mut missing_consent = valid_contact_request();
        missing_consent.consent = false;
        assert!(validate_contact(missing_consent, &properties).is_err());
    }

    #[test]
    fn limits_contact_requests_per_client_and_expires_old_attempts() {
        let limiter = ContactRateLimiter::default();
        let now = Instant::now();
        let client = "192.0.2.10".parse().unwrap();
        let other_client = "192.0.2.11".parse().unwrap();

        for offset in 0..CONTACT_RATE_LIMIT {
            assert!(limiter
                .check_at(client, now + Duration::from_secs(offset as u64))
                .unwrap());
        }
        assert!(!limiter
            .check_at(client, now + Duration::from_secs(10))
            .unwrap());
        assert!(limiter.check_at(other_client, now).unwrap());
        assert!(limiter
            .check_at(
                client,
                now + CONTACT_RATE_WINDOW + Duration::from_secs(CONTACT_RATE_LIMIT as u64)
            )
            .unwrap());
    }

    #[tokio::test]
    async fn closed_database_pool_simulates_storage_failure() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://unused:unused@localhost/proland")
            .unwrap();
        pool.close().await;
        let contact =
            validate_contact(valid_contact_request(), &[property("available", false)]).unwrap();

        assert!(matches!(
            store_contact(&pool, &contact).await,
            Err(sqlx::Error::PoolClosed)
        ));
    }

    #[test]
    fn loads_sample_fixtures_without_publishing_them() {
        let directory = temporary_property_directory();
        fs::write(
            directory.join("sample-land.json"),
            r#"{
                "id":"sample-land","title":"Mẫu lô đất","type":"land",
                "status":"draft","is_sample":true,"price_vnd":null,
                "land_area_m2":100,"location":{"public_label":"Khu vực mẫu","map_url":null},
                "description":"Dữ liệu hư cấu.","highlights":[],
                "land_details":{
                    "frontage_m":5,"depth_m":20,"road_width_m":6,
                    "residential_area_m2":80,"orientation":"Đông Bắc",
                    "nearby_places":[{"name":"Trường học mẫu","distance_km":1.2}]
                },
                "images":[]
            }"#,
        )
        .unwrap();
        fs::write(
            directory.join("sample-house.json"),
            r#"{
                "id":"sample-house","title":"Mẫu nhà","type":"house",
                "status":"draft","is_sample":true,"price_vnd":null,
                "land_area_m2":80,"location":{"public_label":"Khu vực mẫu","map_url":null},
                "description":"Dữ liệu hư cấu.","highlights":[],"house_details":null,
                "images":[]
            }"#,
        )
        .unwrap();

        let loaded = load_properties(&directory, Path::new("public/images")).unwrap();
        fs::remove_dir_all(&directory).unwrap();

        assert_eq!(loaded.properties.len(), 2);
        assert!(!loaded.has_issues);
        assert!(loaded.properties.iter().all(|property| {
            property.is_sample && property.status == "draft" && !property.is_public()
        }));
        let land_details = loaded
            .properties
            .iter()
            .find(|property| property.id == "sample-land")
            .unwrap()
            .land_details
            .as_ref()
            .unwrap();
        assert_eq!(land_details.road_width_m, Some(6.0));
        assert_eq!(land_details.residential_area_m2, Some(80.0));
        assert_eq!(land_details.nearby_places.len(), 1);
    }

    #[test]
    fn skips_invalid_json_and_duplicate_ids() {
        let directory = temporary_property_directory();
        let valid_json = r#"{
            "id":"valid-home","title":"Nhà đã xác minh","type":"house",
            "status":"available","is_sample":false,"price_vnd":null,
            "land_area_m2":80,"location":{"public_label":"Khu vực","map_url":null},
            "description":"Mô tả","highlights":[],"house_details":null,
            "images":[]
        }"#;
        fs::write(directory.join("valid.json"), valid_json).unwrap();
        fs::write(directory.join("invalid.json"), "{").unwrap();
        fs::write(directory.join("duplicate.json"), valid_json).unwrap();
        fs::write(
            directory.join("invalid-area.json"),
            r#"{
                "id":"invalid-area","title":"Lô đất sai diện tích","type":"land",
                "status":"available","is_sample":false,"price_vnd":null,
                "land_area_m2":80,"location":{"public_label":"Khu vực","map_url":null},
                "description":"Mô tả","highlights":[],
                "land_details":{"residential_area_m2":81},"images":[]
            }"#,
        )
        .unwrap();

        let loaded = load_properties(&directory, Path::new("public/images")).unwrap();
        fs::remove_dir_all(&directory).unwrap();

        assert!(loaded.has_issues);
        assert!(loaded.properties.is_empty());
    }
}
