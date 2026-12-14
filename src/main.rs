use std::{collections::HashMap, env, error::Error, fs, net::SocketAddr, path::Path, sync::Arc};

use axum::{
    extract::{DefaultBodyLimit, Path as AxumPath, State},
    http::{header::HeaderValue, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

#[derive(Clone)]
struct AppState {
    properties: Arc<Vec<Property>>,
    has_data_issues: bool,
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
    land_details: Option<Value>,
    house_details: Option<Value>,
    legal_summary: Option<String>,
    images: Vec<PropertyImage>,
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

impl Property {
    fn is_public(&self) -> bool {
        !self.is_sample && matches!(self.status.as_str(), "available" | "reserved" | "sold")
    }

    fn is_valid(&self, images_directory: &Path) -> bool {
        let valid_id = !self.id.is_empty()
            && self.id.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
            });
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
            && self
                .land_area_m2
                .is_some_and(|area| area.is_finite() && area > 0.0)
            && !self.location.public_label.trim().is_empty()
            && !self.description.trim().is_empty()
            && valid_images
            && self.images.iter().filter(|image| image.cover).count() <= 1
    }
}

#[derive(Deserialize)]
struct ContactRequest {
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

async fn submit_contact(Json(request): Json<ContactRequest>) -> impl IntoResponse {
    let has_required_fields = !request.contact_method.trim().is_empty()
        && !request.contact_value.trim().is_empty()
        && !request.message.trim().is_empty();
    let fields_within_limits = request.contact_method.len() <= 40
        && request.contact_value.len() <= 200
        && request.message.len() <= 2000
        && request.name.as_ref().map_or(true, |name| name.len() <= 100);

    if !has_required_fields || !fields_within_limits || !request.consent {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                message: "Vui lòng kiểm tra các trường bắt buộc và xác nhận đồng ý để ProLand liên lạc với bạn.",
            }),
        );
    }

    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(ApiMessage {
            message: "Biểu mẫu chưa được kết nối với cơ sở dữ liệu. Thông tin chưa được lưu; vui lòng không gửi dữ liệu thật.",
        }),
    )
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let port = env::var("PORT")
        .unwrap_or_else(|_| "3000".to_owned())
        .parse::<u16>()?;
    let _database_url = env::var("DATABASE_URL").ok();
    let loaded = load_properties(Path::new("data/properties"), Path::new("public/images"))?;

    let state = AppState {
        properties: Arc::new(loaded.properties),
        has_data_issues: loaded.has_issues,
    };
    let app = Router::new()
        .route("/api/properties", get(list_properties))
        .route("/api/properties/{id}", get(get_property))
        .route("/api/contact", post(submit_contact))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .fallback_service(ServeDir::new("public").append_index_html_on_directories(true))
        .with_state(state);

    let address = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = TcpListener::bind(address).await?;
    println!("ProLand is listening on http://{address}");
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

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
            legal_summary: None,
            images: Vec::new(),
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
    fn loads_both_sample_json_files_without_publishing_them() {
        let loaded =
            load_properties(Path::new("data/properties"), Path::new("public/images")).unwrap();

        assert_eq!(loaded.properties.len(), 2);
        assert!(!loaded.has_issues);
        assert!(loaded.properties.iter().all(|property| {
            property.is_sample && property.status == "draft" && !property.is_public()
        }));
    }

    #[test]
    fn skips_invalid_json_and_duplicate_ids() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = env::temp_dir().join(format!("proland-test-{unique}"));
        fs::create_dir_all(&directory).unwrap();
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

        let loaded = load_properties(&directory, Path::new("public/images")).unwrap();
        fs::remove_dir_all(&directory).unwrap();

        assert!(loaded.has_issues);
        assert!(loaded.properties.is_empty());
    }
}
